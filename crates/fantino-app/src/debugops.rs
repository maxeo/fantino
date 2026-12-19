//! «Avvia con debugger» (REQ-365 - REQ-371): l'app parte sotto il `netcoredbg` incluso, con cui Fantino parla il
//! protocollo DAP. Il debugger sta nello stesso job, o dietro lo stesso guardiano, della compilazione: «Ferma» e la fine
//! improvvisa di Fantino fermano debugger e app insieme (REQ-320, REQ-358).
use crate::runops::{Browser, Exit, Project, Runs, flush, flusher};
use fantino_core::{
    build::output::{DEBUG, ERROR, NORMAL},
    process::{self, Cancel, Splitter, Watched},
    run::{Config, debug::{self, Message, Stream}, start},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}, mpsc},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};

/// Dopo la fine dell'app il debugger ha tanto tempo per chiudersi da solo.
const QUIT_WAIT: Duration = Duration::from_secs(3);

/// Il debugger incluso, accanto all'eseguibile di Fantino (REQ-365, REQ-371).
pub fn find() -> Option<PathBuf> {
    debug::find(std::env::current_exe().ok()?.parent()?)
}

/// Canale verso il debugger.
pub struct Session {
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    seq: AtomicU64,
}

impl Session {
    fn send(&self, command: &str, arguments: Value) -> u64 {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(w) = self.writer.lock().unwrap().as_mut() {
            let _ = w.write_all(&debug::request(seq, command, arguments)).and_then(|_| w.flush());
        }
        seq
    }

    /// Chiude il canale: il debugger esce.
    fn close(&self) {
        self.writer.lock().unwrap().take();
    }
}

/// L'app è ferma nel debugger (REQ-367, REQ-369): `title` è il testo della barra, `stack` l'elenco delle chiamate di
/// un'eccezione non gestita.
#[derive(Clone, Serialize)]
pub struct Halt {
    exception: bool,
    title: String,
    stack: Vec<String>,
    #[serde(skip)]
    thread: i64,
}

#[derive(Clone, Serialize)]
struct HaltEvent {
    project: PathBuf,
    run: u64,
    config: String,
    halt: Option<Halt>,
}

fn announce(handle: &AppHandle, path: &Path, p: &Project, config: &str, halt: Option<Halt>) {
    let _ = handle.emit("run-halt", HaltEvent { project: path.to_path_buf(), run: p.run, config: config.to_string(), halt });
}

/// «Continua» (REQ-368, REQ-369): l'app riparte.
#[tauri::command]
pub fn run_continue(handle: AppHandle, runs: State<Runs>, project: PathBuf) {
    let state = runs.project(&project);
    let mut p = state.lock().unwrap();
    let Some(r) = p.app.as_mut() else { return };
    let (Some(halt), Some(session)) = (r.halt.take(), r.session.clone()) else { return };
    session.send("continue", json!({ "threadId": halt.thread }));
    let config = r.config.clone();
    announce(&handle, &project, &p, &config, None);
}

/// Porta in primo piano la finestra di Fantino (REQ-367, scelta 21).
fn raise(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Fa partire il debugger con l'app, ne segue i messaggi e alla fine lo dice alla finestra (REQ-354, REQ-360, REQ-362,
/// REQ-365 - REQ-371). `started` riceve il numero del processo dell'app appena parte, o il motivo per cui non parte.
#[allow(clippy::too_many_arguments)]
pub fn watch(handle: AppHandle, path: PathBuf, state: Arc<Mutex<Project>>, config: Config, program: start::Program, debugger: PathBuf, cancel: Arc<Cancel>, time: String, started: mpsc::Sender<Result<Option<u32>, String>>) {
    let (done, sender) = flusher(&handle, &path, &state);
    let session = Arc::new(Session { writer: Mutex::new(None), seq: AtomicU64::new(0) });
    let mut framer = debug::Framer::default();
    let mut parts: HashMap<u8, Splitter> = HashMap::new();
    let mut browser = config.browser;
    let mut app: Option<(u32, Option<Watched>)> = None;
    let mut first_error: Option<String> = None;
    let mut debugger_error: Option<String> = None;
    // Richieste di `exceptionInfo` in attesa, con il thread fermo.
    let mut pending: HashMap<u64, i64> = HashMap::new();
    let launch = std::cell::Cell::new(0);
    let (mut code, mut terminated, mut fatal, mut quitting) = (None, false, None::<String>, false);
    let user_stop = |cancel: &Cancel, fatal: &Option<String>| cancel.cancelled() && fatal.is_none();
    let status = process::session(debug::command(&debugger, &program), &cancel, |w| {
        *session.writer.lock().unwrap() = Some(w);
        session.send("initialize", json!({ "adapterID": "coreclr", "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path" }));
        launch.set(session.send("launch", debug::launch(&program)));
    }, |_| {}, |err, bytes| {
        if err {
            // I messaggi del debugger stesso non si mostrano (REQ-366): servono solo come motivo se si chiude.
            if let Some(line) = String::from_utf8_lossy(bytes).lines().map(str::trim).rfind(|l| !l.is_empty()) {
                debugger_error = Some(line.to_string());
            }
            return;
        }
        for m in framer.push(bytes) {
            match debug::parse(&m) {
                Message::Initialized => {
                    // Nessun filtro: il debugger ferma l'app solo per le eccezioni che nessuno gestisce (REQ-369).
                    session.send("setExceptionBreakpoints", json!({ "filters": [] }));
                    session.send("configurationDone", json!({}));
                }
                Message::Process(pid) => {
                    app = Some((pid, Watched::open(pid)));
                    let mut p = state.lock().unwrap();
                    if let Some(r) = p.app.as_mut() {
                        r.pid = pid;
                        r.session = Some(session.clone());
                    }
                    p.output.push(format!("{} · {time} · PID {pid} · con debugger", config.name));
                    let _ = started.send(Ok(Some(pid)));
                }
                Message::Output(stream, text) => {
                    let style = match stream { Stream::Out => NORMAL, Stream::Err => ERROR, Stream::Debug => DEBUG };
                    parts.entry(style).or_default().push(text.as_bytes(), |line| {
                        state.lock().unwrap().output.push_styled(line.to_string(), style);
                        if style == ERROR && first_error.is_none() && !line.trim().is_empty() {
                            first_error = Some(line.trim().to_string());
                        }
                        if browser && style == NORMAL && let Some(address) = start::listening(line) {
                            browser = false;
                            let _ = handle.emit("run-browser", Browser { project: path.clone(), url: start::browser_url(&config, address) });
                        }
                    });
                }
                Message::Stopped { thread, exception: true, .. } => {
                    pending.insert(session.send("exceptionInfo", json!({ "threadId": thread })), thread);
                }
                Message::Stopped { thread, reason, .. } => {
                    let title = format!("L'app è ferma nel debugger: {}", debug::pause_reason(&reason));
                    halt(&handle, &path, &state, &config, Halt { exception: false, title, stack: Vec::new(), thread });
                }
                Message::Response { request, success: false, message, .. } if request == launch.get() => {
                    // Il debugger non riesce ad avviare l'app (REQ-371): lo si ferma, se non l'ha già fatto l'utente.
                    if !cancel.cancelled() {
                        fatal = Some(if message.is_empty() { "l'app non è partita".into() } else { message });
                        cancel.cancel();
                    }
                }
                Message::Response { request, success, body, .. } if pending.contains_key(&request) => {
                    let thread = pending.remove(&request).unwrap_or_default();
                    let e = if success { Some(debug::exception(&body)) } else { None };
                    let title = e.as_ref().map_or_else(|| "Eccezione non gestita".to_string(), |e| format!("Eccezione non gestita: {}", e.title));
                    let stack = e.as_ref().map(|e| e.stack.clone()).unwrap_or_default();
                    {
                        let mut p = state.lock().unwrap();
                        for line in e.map(|e| e.text).unwrap_or_else(|| vec![title.clone()]) {
                            p.output.push_styled(line, ERROR);
                        }
                    }
                    halt(&handle, &path, &state, &config, Halt { exception: true, title, stack, thread });
                }
                Message::Exited(c) => code = Some(c),
                Message::Terminated if !quitting => {
                    terminated = true;
                    quitting = true;
                    // Finita l'app il debugger resta in attesa: lo si chiude, e se non esce lo si ferma.
                    session.send("disconnect", json!({ "terminateDebuggee": true }));
                    session.close();
                    let cancel = cancel.clone();
                    thread::spawn(move || {
                        thread::sleep(QUIT_WAIT);
                        cancel.cancel();
                    });
                }
                _ => {}
            }
        }
    });
    session.close();
    for (style, part) in parts.iter_mut() {
        part.finish(|line| state.lock().unwrap().output.push_styled(line.to_string(), *style));
    }
    drop(done);
    let _ = sender.join();
    // Arresto chiesto dall'utente, non da Fantino dopo la fine dell'app o dopo un errore del debugger.
    let stopped = user_stop(&cancel, &fatal) && !terminated;
    let pid = app.as_ref().map(|(pid, _)| *pid);
    let watched = app.and_then(|(_, w)| w);
    // Il debugger si è chiuso mentre l'app era avviata, o non l'ha avviata (REQ-371).
    let lost = !stopped && !terminated;
    let reason = || fatal.clone().or(debugger_error.clone()).unwrap_or_else(|| match &status {
        Ok(s) => format!("codice {}", s.code().map_or_else(|| "sconosciuto".into(), |c| c.to_string())),
        Err(e) => fantino_core::document::message(e),
    });
    let mut p = state.lock().unwrap();
    let mut exit = Exit { project: path.clone(), run: p.run, config: config.name.clone(), code: None, stopped, failed: None, debugger: None };
    match pid {
        None if stopped => {
            p.output.push("Processo fermato".into());
            let _ = started.send(Ok(None));
        }
        None => {
            let why = reason();
            p.output.push_styled(format!("Il debugger si è chiuso: {why}"), ERROR);
            let _ = started.send(Err(why));
        }
        Some(_) if stopped => p.output.push("Processo fermato".into()),
        Some(_) if lost => {
            if let Some(w) = &watched {
                w.kill();
            }
            let why = reason();
            p.output.push_styled(format!("Il debugger si è chiuso: {why}"), ERROR);
            exit.debugger = Some(why);
        }
        Some(_) => match code {
            Some(c) if start::host_failure(c) => {
                let why = first_error.clone().unwrap_or_else(|| "l'host di .NET non è partito".into());
                p.output.push_styled(why.clone(), ERROR);
                exit.failed = Some(why);
            }
            Some(c) => {
                p.output.push_styled(format!("Processo terminato con codice {c}"), if c == 0 { NORMAL } else { ERROR });
                exit.code = Some(c);
            }
            None => p.output.push_styled("Processo terminato".into(), ERROR),
        },
    }
    p.app = None;
    flush(&handle, &path, &mut p);
    if pid.is_some() {
        let _ = handle.emit("run-exit", exit);
    }
}

/// L'app si è fermata nel debugger: barra nel pannello e finestra in primo piano (REQ-367, REQ-369).
fn halt(handle: &AppHandle, path: &Path, state: &Arc<Mutex<Project>>, config: &Config, halt: Halt) {
    let mut p = state.lock().unwrap();
    let Some(r) = p.app.as_mut() else { return };
    r.halt = Some(halt.clone());
    flush(handle, path, &mut p);
    announce(handle, path, &p, &config.name, Some(halt));
    drop(p);
    raise(handle);
}
