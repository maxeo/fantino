//! «Avvia con debugger» (REQ-365 - REQ-371): l'app parte sotto il `netcoredbg` incluso, con cui Fantino parla il
//! protocollo DAP. Il debugger sta nello stesso job, o dietro lo stesso guardiano, della compilazione: «Ferma» e la fine
//! improvvisa di Fantino fermano debugger e app insieme (REQ-320, REQ-358). Finché la sessione non dice che l'app è
//! finita da sola, la fine del debugger ferma tutti i processi (REQ-371).
use crate::runops::{Browser, Ended, Exit, Project, Runs, flush, flusher};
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
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}, mpsc},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};

/// Dopo la fine dell'app il debugger ha tanto tempo per chiudersi da solo.
const QUIT_WAIT: Duration = Duration::from_secs(3);
/// Tempo massimo fra la partenza del debugger e quella dell'app.
const START_WAIT: Duration = Duration::from_secs(30);

/// Il debugger incluso, accanto all'eseguibile di Fantino o tra i suoi file nei pacchetti per Linux (REQ-365, REQ-371).
pub fn find() -> Option<PathBuf> {
    debug::find_for(&std::env::current_exe().ok()?)
}

/// Canale verso il debugger: le richieste vanno a un thread che le scrive, così chi le manda non aspetta mai il
/// debugger. `resume` è la richiesta `continue` in attesa di risposta, con il numero della pausa che fa finire.
pub struct Session {
    tx: Mutex<Option<mpsc::Sender<Vec<u8>>>>,
    seq: AtomicU64,
    resume: Mutex<Option<(u64, u64)>>,
}

impl Session {
    fn next(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn write(&self, seq: u64, command: &str, arguments: Value) {
        if let Some(tx) = self.tx.lock().unwrap().as_ref() {
            let _ = tx.send(debug::request(seq, command, arguments));
        }
    }

    fn send(&self, command: &str, arguments: Value) -> u64 {
        let seq = self.next();
        self.write(seq, command, arguments);
        seq
    }

    /// Chiude il canale dopo le richieste già mandate: il debugger esce.
    fn close(&self) {
        self.tx.lock().unwrap().take();
    }
}

/// Come finisce la sessione, scritto da più thread: `fatal` è il motivo per cui Fantino ferma il debugger, `natural`
/// dice che l'app è finita da sola.
struct Fate {
    fatal: Mutex<Option<String>>,
    natural: AtomicBool,
    cancel: Arc<Cancel>,
}

impl Fate {
    /// Il debugger non può andare avanti: si ferma tutto, se non l'ha già fatto l'utente o non è finita l'app (REQ-371).
    fn fail(&self, why: String) {
        if self.natural.load(Ordering::SeqCst) || self.cancel.cancelled() {
            return;
        }
        self.fatal.lock().unwrap().get_or_insert(why);
        self.cancel.cancel();
    }

    /// L'app è finita da sola: i processi rimasti continuano (scelta 28).
    fn ended(&self) -> bool {
        self.cancel.release();
        !self.natural.swap(true, Ordering::SeqCst)
    }
}

/// L'app è ferma nel debugger (REQ-367, REQ-369): `title` è il testo della barra, `stack` l'elenco delle chiamate di
/// un'eccezione non gestita.
#[derive(Clone, Serialize)]
pub struct Halt {
    pub(crate) exception: bool,
    pub(crate) title: String,
    pub(crate) stack: Vec<String>,
    #[serde(skip)]
    thread: i64,
}

/// La pausa dell'app è cambiata: `seq` cresce a ogni cambio nel progetto, così la finestra riconosce gli eventi vecchi.
#[derive(Clone, Serialize)]
struct HaltEvent {
    project: PathBuf,
    run: u64,
    seq: u64,
    config: String,
    halt: Option<Halt>,
}

/// Cambia la pausa dell'app e lo dice alla finestra, dopo le righe già raccolte; dà il numero del cambio.
fn set_halt(handle: &AppHandle, path: &Path, p: &mut Project, config: &str, halt: Option<Halt>) -> u64 {
    let Some(r) = p.app.as_mut() else { return 0 };
    r.halt = halt.clone();
    p.halt_seq += 1;
    flush(handle, path, p);
    let _ = handle.emit("run-halt", HaltEvent { project: path.to_path_buf(), run: p.run, seq: p.halt_seq, config: config.to_string(), halt });
    p.halt_seq
}

/// «Continua» (REQ-368, REQ-369): chiede al debugger di far ripartire l'app. La barra resta finché il debugger non
/// conferma; una seconda richiesta prima della risposta non vale.
#[tauri::command]
pub fn run_continue(runs: State<Runs>, project: PathBuf) {
    let state = runs.project(&project);
    let (session, seq, thread) = {
        let p = state.lock().unwrap();
        let Some(r) = p.app.as_ref() else { return };
        let (Some(halt), Some(session)) = (&r.halt, r.session.clone()) else { return };
        let mut resume = session.resume.lock().unwrap();
        if resume.is_some() {
            return;
        }
        let seq = session.next();
        *resume = Some((seq, p.halt_seq));
        drop(resume);
        (session, seq, halt.thread)
    };
    session.write(seq, "continue", json!({ "threadId": thread }));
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
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let session = Arc::new(Session { tx: Mutex::new(Some(tx)), seq: AtomicU64::new(0), resume: Mutex::new(None) });
    let fate = Arc::new(Fate { fatal: Mutex::new(None), natural: AtomicBool::new(false), cancel: cancel.clone() });
    // Fino all'evento `process` l'app non è partita: se non arriva in tempo si ferma tutto.
    let (alive, deadline) = mpsc::channel::<()>();
    let waiting = fate.clone();
    thread::spawn(move || {
        if deadline.recv_timeout(START_WAIT) == Err(mpsc::RecvTimeoutError::Timeout) {
            waiting.fail(format!("l'app non è partita entro {} secondi", START_WAIT.as_secs()));
        }
    });
    let mut alive = Some(alive);
    let mut framer = debug::Framer::default();
    let mut parts: HashMap<u8, Splitter> = HashMap::new();
    let mut browser = config.browser;
    let mut app: Option<(u32, Option<Watched>)> = None;
    let mut first_error: Option<String> = None;
    let mut debugger_error: Option<String> = None;
    // Richieste dell'avvio, che il debugger deve accettare, e richieste di `exceptionInfo`, con thread e pausa.
    let mut needed: HashMap<u64, &str> = HashMap::new();
    let mut pending: HashMap<u64, (i64, u64)> = HashMap::new();
    let mut code = None;
    // Fino alla fine naturale dell'app la fine del debugger ferma tutti i processi (REQ-371).
    cancel.hold();
    for (command, arguments) in [
        ("initialize", json!({ "adapterID": "coreclr", "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path" })),
        ("launch", debug::launch(&program)),
    ] {
        needed.insert(session.send(command, arguments), command);
    }
    let writing = fate.clone();
    let status = process::session(debug::command(&debugger, &program), &cancel, move |mut w| {
        thread::spawn(move || {
            for bytes in rx {
                if let Err(e) = w.write_all(&bytes).and_then(|_| w.flush()) {
                    writing.fail(format!("impossibile scrivere al debugger: {}", fantino_core::document::message(&e)));
                    return;
                }
            }
        });
    }, |_| {}, |err, bytes| {
        if err {
            // I messaggi del debugger stesso non si mostrano (REQ-366): servono solo come motivo se si chiude.
            if let Some(line) = String::from_utf8_lossy(bytes).lines().map(str::trim).rfind(|l| !l.is_empty()) {
                debugger_error = Some(debug::short(line));
            }
            return;
        }
        let found = framer.push(bytes);
        if let Some(why) = framer.broken.take() {
            fate.fail(why);
        }
        for m in found {
            match debug::parse(&m) {
                Message::Initialized => {
                    // Nessun filtro: il debugger ferma l'app solo per le eccezioni che nessuno gestisce (REQ-369).
                    needed.insert(session.send("setExceptionBreakpoints", json!({ "filters": [] })), "setExceptionBreakpoints");
                    needed.insert(session.send("configurationDone", json!({})), "configurationDone");
                }
                Message::Process(pid) => {
                    alive.take();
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
                Message::Stopped { thread, exception, reason } => {
                    // La barra compare subito, usabile anche se i dettagli dell'eccezione non arrivano (REQ-367).
                    let title = if exception { "Eccezione non gestita".to_string() } else { format!("L'app è ferma nel debugger: {}", debug::pause_reason(&reason)) };
                    let seq = set_halt(&handle, &path, &mut state.lock().unwrap(), &config.name, Some(Halt { exception, title, stack: Vec::new(), thread }));
                    if exception && seq > 0 {
                        pending.insert(session.send("exceptionInfo", json!({ "threadId": thread })), (thread, seq));
                    }
                    raise(&handle);
                }
                Message::Response { request, success, message, .. } if needed.contains_key(&request) => {
                    let command = needed.remove(&request).unwrap_or_default();
                    if !success {
                        // Il debugger rifiuta l'avvio dell'app (REQ-371): lo si ferma, se non l'ha già fatto l'utente.
                        fate.fail(if !message.is_empty() { message } else if command == "launch" { "l'app non è partita".into() } else { format!("il debugger ha rifiutato «{command}»") });
                    }
                }
                Message::Response { request, success, body, .. } if pending.contains_key(&request) => {
                    let (thread, seq) = pending.remove(&request).unwrap_or_default();
                    let e = success.then(|| debug::exception(&body));
                    let mut p = state.lock().unwrap();
                    let lines = e.as_ref().map_or_else(|| vec!["Eccezione non gestita".to_string()], |e| e.text.clone());
                    for line in lines {
                        p.output.push_styled(line, ERROR);
                    }
                    // I dettagli valgono solo se l'app è ancora ferma per la stessa eccezione.
                    if let Some(e) = e && p.halt_seq == seq {
                        let halt = Halt { exception: true, title: format!("Eccezione non gestita: {}", e.title), stack: e.stack, thread };
                        set_halt(&handle, &path, &mut p, &config.name, Some(halt));
                    } else {
                        flush(&handle, &path, &mut p);
                    }
                }
                Message::Response { request, success, message, .. } if session.resume.lock().unwrap().is_some_and(|(seq, _)| seq == request) => {
                    let (_, halted) = session.resume.lock().unwrap().take().unwrap_or_default();
                    let mut p = state.lock().unwrap();
                    if !success {
                        // La pausa resta: «Continua» si può riprovare e «Ferma» vale sempre.
                        let why = if message.is_empty() { "il debugger non ha risposto".into() } else { debug::short(&message) };
                        p.output.push_styled(format!("Impossibile far ripartire l'app: {why}"), ERROR);
                        flush(&handle, &path, &mut p);
                    } else if p.halt_seq == halted {
                        set_halt(&handle, &path, &mut p, &config.name, None);
                    }
                }
                Message::Exited(c) => {
                    code = Some(c);
                    if fate.ended() {
                        quit_later(&cancel);
                    }
                }
                Message::Terminated => {
                    if fate.ended() {
                        quit_later(&cancel);
                    }
                    // Finita l'app il debugger resta in attesa: lo si chiude, e se non esce lo si ferma.
                    session.send("disconnect", json!({ "terminateDebuggee": true }));
                    session.close();
                }
                _ => {}
            }
        }
    });
    session.close();
    drop(alive);
    for (style, part) in parts.iter_mut() {
        part.finish(|line| state.lock().unwrap().output.push_styled(line.to_string(), *style));
    }
    drop(done);
    let _ = sender.join();
    let natural = fate.natural.load(Ordering::SeqCst);
    let fatal = fate.fatal.lock().unwrap().clone();
    // Arresto chiesto dall'utente, non da Fantino dopo la fine dell'app o dopo un errore del debugger.
    let stopped = cancel.cancelled() && fatal.is_none() && !natural;
    let pid = app.as_ref().map(|(pid, _)| *pid);
    let watched = app.and_then(|(_, w)| w);
    // Il debugger si è chiuso mentre l'app era avviata, o non l'ha avviata (REQ-371).
    let lost = !stopped && !natural;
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
            // I processi sono già fermati con il job o il guardiano; l'app si ferma anche da sola, se fosse fuori.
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
    if p.app.as_ref().is_some_and(|r| r.halt.is_some()) {
        set_halt(&handle, &path, &mut p, &config.name, None);
    }
    // Per `output` degli agenti (REQ-403): anche il debugger che si chiude conta come app non riuscita.
    let closed = exit.debugger.as_ref().map(|d| format!("il debugger si è chiuso: {d}"));
    let unstarted = (pid.is_none() && !stopped).then(|| format!("il debugger si è chiuso: {}", reason()));
    p.ended = Some(Ended { code: exit.code, stopped, failed: exit.failed.clone().or(closed).or(unstarted) });
    p.app = None;
    flush(&handle, &path, &mut p);
    if pid.is_some() {
        let _ = handle.emit("run-exit", exit);
    }
}

/// Finita l'app, se il debugger non esce entro `QUIT_WAIT` lo si ferma.
fn quit_later(cancel: &Arc<Cancel>) {
    let cancel = Arc::downgrade(cancel);
    thread::spawn(move || {
        thread::sleep(QUIT_WAIT);
        if let Some(cancel) = cancel.upgrade() {
            cancel.cancel();
        }
    });
}
