//! `fantino <comando>` e `fantino mcp` (REQ-372, REQ-382 - REQ-385): il comando va al Fantino aperto con la stessa
//! cartella dei dati, che lo esegue e risponde; questo processo non apre finestre.
use crate::instance::{self, Asked, Cancel};
use fantino_core::agents::{
    args::{check, shows},
    cli::{self, Parsed},
    mcp::{self, Step},
    wire::{Reply, Request, version},
};
use std::{
    collections::HashMap,
    io::{BufRead, Read, Write},
    path::Path,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

/// Quanto si aspetta un Fantino aperto da un comando (REQ-376).
const STARTING: Duration = Duration::from_secs(30);

/// Se il primo argomento è un comando lo esegue e restituisce il codice di uscita; altrimenti `None`.
pub fn run() -> Option<i32> {
    let argv: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if !cli::is_command(argv.first()?) {
        return None;
    }
    #[cfg(windows)]
    console();
    let cwd = std::env::current_dir().unwrap_or_default();
    let data = instance::data_folder(&cwd);
    let mut input = |source: &str| -> std::io::Result<String> {
        let mut bytes = Vec::new();
        if source == "-" {
            std::io::stdin().lock().take(fantino_core::agents::args::MAX_TEXT as u64 + 1).read_to_end(&mut bytes)?;
        } else {
            std::fs::File::open(source)?.take(fantino_core::agents::args::MAX_TEXT as u64 + 1).read_to_end(&mut bytes)?;
        }
        if bytes.len() > fantino_core::agents::args::MAX_TEXT {
            return Err(std::io::Error::other("supera 10 MB"));
        }
        String::from_utf8(bytes).map_err(|_| std::io::Error::other("il testo non è UTF-8"))
    };
    // Con --json anche gli errori della riga di comando sono un oggetto JSON.
    let json = argv.iter().any(|a| a == "--json");
    Some(match cli::parse(&argv, &cwd, &mut input) {
        Err(e) => {
            let reply = Reply::unreachable(e);
            print(&reply, json);
            reply.code()
        }
        Ok(Parsed::Help(text)) => {
            println!("{text}");
            0
        }
        Ok(Parsed::Version) => {
            println!("Fantino {}", version());
            0
        }
        Ok(Parsed::Mcp) => {
            serve(&data, cwd);
            0
        }
        Ok(Parsed::Run { request, json }) => {
            // I parametri si controllano qui: un comando non valido non apre Fantino.
            let reply = match check(&request) {
                Ok(()) => deliver(&data, &request, &Cancel::default()),
                Err(e) => e,
            };
            print(&reply, json);
            reply.code()
        }
    })
}

fn print(reply: &Reply, json: bool) {
    if json {
        println!("{}", serde_json::to_string_pretty(reply).unwrap_or_default());
        return;
    }
    if let Some(a) = &reply.avviso {
        eprintln!("{a}");
    }
    if reply.ok {
        println!("{}", reply.testo);
    } else {
        eprintln!("{}", reply.testo);
    }
}

/// Manda il comando al Fantino aperto; per i comandi che mostrano qualcosa lo apre se è chiuso (REQ-376).
pub fn deliver(data: &Path, request: &Request, cancel: &Cancel) -> Reply {
    let mut asked = instance::ask(data, request, cancel);
    if matches!(asked, Asked::Closed) && shows(request) && start() {
        let end = Instant::now() + STARTING;
        while matches!(asked, Asked::Closed) && Instant::now() < end {
            thread::sleep(Duration::from_millis(100));
            asked = instance::ask(data, request, cancel);
        }
    }
    match asked {
        Asked::Reply(r) => r,
        Asked::Closed => Reply::unreachable("Fantino non è aperto"),
        Asked::OtherUser => Reply::unreachable("Il canale di Fantino è occupato da un programma di un altro utente"),
        Asked::Old => Reply::incompatible("precedente", version()),
        Asked::Late => Reply::unreachable("Fantino non ha risposto in tempo"),
        Asked::Malformed => Reply::unreachable("Il Fantino aperto ha mandato una risposta non valida"),
        Asked::Cancelled => Reply::failed("Comando annullato"),
    }
}

/// Apre Fantino staccato da questo processo, così resta aperto quando l'agente o il terminale si chiudono.
fn start() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let spawn = |flags: u32| {
        let mut c = std::process::Command::new(&exe);
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, flags);
        #[cfg(unix)]
        {
            let _ = flags;
            std::os::unix::process::CommandExt::process_group(&mut c, 0);
        }
        c.spawn().is_ok()
    };
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP, e fuori dal job di chi ha lanciato l'agente se si può.
    spawn(0x0000_0008 | 0x0000_0200 | 0x0100_0000) || spawn(0x0000_0008 | 0x0000_0200)
}

/// Server MCP: un messaggio JSON-RPC per riga sullo standard input, le risposte sullo standard output (REQ-384).
fn serve(data: &Path, cwd: std::path::PathBuf) {
    let mut server = mcp::Server::new(cwd);
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let write = |out: &Mutex<std::io::Stdout>, line: &str| {
        let mut o = out.lock().unwrap();
        writeln!(o, "{line}").and_then(|_| o.flush()).is_ok()
    };
    // Chiamate in corso, per id JSON-RPC: un annullamento chiude il loro collegamento.
    let running: Arc<Mutex<HashMap<String, Cancel>>> = Arc::default();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(id) = cancelled(&line) {
            if let Some(c) = running.lock().unwrap().remove(&id) {
                c.cancel();
            }
            continue;
        }
        let answer = match server.prepare(&line) {
            Step::Done(answer) => answer,
            Step::Batch => server.handle(&line, &mut |r| deliver(data, &r, &Cancel::default())),
            Step::Call { id, request } => {
                // La chiamata va in un altro thread: intanto si risponde a `ping` e agli annullamenti.
                let cancel = Cancel::default();
                running.lock().unwrap().insert(id.to_string(), cancel.clone());
                let (out, running, data) = (out.clone(), running.clone(), data.to_path_buf());
                thread::spawn(move || {
                    let reply = deliver(&data, &request, &cancel);
                    running.lock().unwrap().remove(&id.to_string());
                    // Dopo un annullamento non si risponde, come chiede la specifica.
                    if !cancel.cancelled() {
                        write(&out, &mcp::finish(id, &reply));
                    }
                });
                None
            }
        };
        if let Some(answer) = answer {
            if !write(&out, &answer) {
                break;
            }
        }
    }
}

/// Id della richiesta annullata da `notifications/cancelled`, come testo JSON.
fn cancelled(line: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    (v.get("method")?.as_str()? == "notifications/cancelled" && v.get("id").is_none()).then(|| v.get("params")?.get("requestId").map(|i| i.to_string()))?
}

/// Un programma per le finestre lanciato da un terminale non ha l'uscita: si usa la console di chi l'ha lanciato.
#[cfg(windows)]
fn console() {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle},
    };
    // SAFETY: si leggono solo le maniglie standard del processo.
    let missing = |h: STD_HANDLE| {
        let x = unsafe { GetStdHandle(h) };
        x.is_null() || x == INVALID_HANDLE_VALUE
    };
    if ![STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].into_iter().any(missing) {
        return;
    }
    // SAFETY: senza parametri da controllare; fallisce se non c'è una console da cui si è lanciati.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }
    for (h, name, write) in [(STD_INPUT_HANDLE, "CONIN$", false), (STD_OUTPUT_HANDLE, "CONOUT$", true), (STD_ERROR_HANDLE, "CONOUT$", true)] {
        if missing(h) {
            if let Ok(f) = std::fs::OpenOptions::new().read(true).write(write).open(name) {
                // SAFETY: la maniglia resta aperta per tutta la vita del processo.
                unsafe { SetStdHandle(h, f.into_raw_handle()) };
            }
        }
    }
}
