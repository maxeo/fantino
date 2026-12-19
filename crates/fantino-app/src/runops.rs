//! App avviate da Fantino (REQ-342 - REQ-364): configurazioni, al massimo un'app per progetto (REQ-315), avviata come
//! la compilazione, legata a Fantino e fermata con tutti i suoi processi (REQ-320, REQ-358). L'output resta per progetto
//! (REQ-330) e va alla finestra a pacchetti (REQ-414). Un progetto si riconosce dal percorso con cui è aperto.
use crate::{App, agentrun::Tail, debugops};
use fantino_core::{
    build::output::{ERROR, Lines, NORMAL, Output},
    process::{self, Cancel},
    run::{self, Config, Configs, projects, start, store},
};
use serde::Serialize;
use serde_json::json;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

/// Ogni quanto arrivano alla finestra le righe nuove.
const BATCH: Duration = Duration::from_millis(100);
/// Dimensione massima di un pacchetto per la finestra, chiavi comprese.
const BATCH_BYTES: usize = 256 * 1024;
/// Dopo «Ferma» si aspetta al massimo tanto la fine dell'app (REQ-359).
const STOP_WAIT: Duration = Duration::from_secs(5);

/// Avvio registrato da «Avvia» prima della compilazione (`run_begin`), poi preso in carico da `run_start` (`taken`) e
/// avviato quando `pid` non è zero. Da subito «Ferma» lo raggiunge. Con il debugger `pid` è quello dell'app, `session`
/// il canale con il debugger e `halt` il motivo per cui l'app è ferma nel debugger (REQ-367, REQ-369).
pub(crate) struct Running {
    id: u64,
    pub(crate) config: String,
    pub(crate) pid: u32,
    cancel: Arc<Cancel>,
    taken: bool,
    pub(crate) debug: bool,
    pub(crate) session: Option<Arc<debugops::Session>>,
    pub(crate) halt: Option<debugops::Halt>,
}

#[derive(Default)]
pub(crate) struct Project {
    pub(crate) output: Output,
    /// Numero dell'avvio, unico in tutta la sessione: la finestra scarta i pacchetti e le fini di quelli precedenti,
    /// anche dopo la chiusura e la riapertura del progetto.
    pub(crate) run: u64,
    /// Righe già mandate alla finestra.
    sent: usize,
    /// È iniziato un nuovo avvio: la finestra svuota il pannello (REQ-354).
    reset: bool,
    pub(crate) app: Option<Running>,
    /// Numero dell'ultimo cambio della pausa nel debugger, che cresce sempre: la finestra scarta gli eventi più vecchi
    /// dello stato che ha letto (REQ-367).
    pub(crate) halt_seq: u64,
    /// Come è finito l'ultimo avvio, per `output` degli agenti (REQ-403).
    pub(crate) ended: Option<Ended>,
}

/// Fine di un avvio: fermato, terminato con un codice o non partito con il motivo.
#[derive(Clone, Default)]
pub(crate) struct Ended {
    pub(crate) code: Option<i32>,
    pub(crate) stopped: bool,
    pub(crate) failed: Option<String>,
}

pub struct Runs {
    /// Cartella dei dati di Fantino (REQ-350, REQ-356).
    data: PathBuf,
    projects: Mutex<HashMap<PathBuf, Arc<Mutex<Project>>>>,
    /// Ultimo numero di avvio dato.
    last: AtomicU64,
}

impl Runs {
    pub fn new(data: PathBuf) -> Runs {
        Runs { data, projects: Mutex::default(), last: AtomicU64::new(0) }
    }

    pub(crate) fn project(&self, path: &Path) -> Arc<Mutex<Project>> {
        self.projects.lock().unwrap().entry(path.to_path_buf()).or_default().clone()
    }
}

#[derive(Clone, Serialize)]
pub(crate) struct Batch {
    project: PathBuf,
    pub(crate) run: u64,
    lines: Lines,
    reset: bool,
}

/// Fine dell'app: `failed` se non è riuscita a partire (REQ-362), con il motivo; `debugger` se il debugger si è chiuso
/// mentre l'app era avviata (REQ-371).
#[derive(Clone, Serialize)]
pub(crate) struct Exit {
    pub(crate) project: PathBuf,
    pub(crate) run: u64,
    pub(crate) config: String,
    pub(crate) code: Option<i32>,
    pub(crate) stopped: bool,
    pub(crate) failed: Option<String>,
    pub(crate) debugger: Option<String>,
}

#[derive(Clone, Serialize)]
pub(crate) struct Browser {
    pub(crate) project: PathBuf,
    pub(crate) url: String,
}

/// App del progetto, per la scheda e la barra di esecuzione.
#[derive(Clone, Serialize)]
pub struct AppInfo {
    config: String,
    pid: u32,
    debug: bool,
}

/// Stato di un progetto per il pannello «Avvio», a pagine: `more` dice che ci sono altre righe.
#[derive(Serialize)]
pub struct Snapshot {
    app: Option<AppInfo>,
    halt: Option<debugops::Halt>,
    halt_seq: u64,
    pub(crate) run: u64,
    lines: Lines,
    more: bool,
}

/// Esito di «Avvia»: senza `pid` l'avvio è stato fermato prima di partire, o con `debugger` il debugger non è partito
/// (REQ-371); `run` è il numero dell'avvio.
#[derive(Serialize)]
pub struct Started {
    pid: Option<u32>,
    pub(crate) run: u64,
    debugger: Option<String>,
}

fn page(p: &Project, from: usize, project: Option<&Path>) -> Lines {
    let path_bytes = project.map_or(0, |path| serde_json::to_vec(path).unwrap().len());
    p.output.page(from, (BATCH_BYTES - 256).saturating_sub(path_bytes))
}

/// Manda alla finestra le righe che non ha ancora ricevuto, sotto il lucchetto, così i pacchetti arrivano in ordine.
pub(crate) fn flush(handle: &AppHandle, path: &Path, p: &mut Project) {
    while p.sent < p.output.end() || p.reset {
        let lines = page(p, p.sent, Some(path));
        if !p.reset && lines.start == p.sent && lines.lines.is_empty() {
            break;
        }
        p.sent = lines.start + lines.lines.len();
        let _ = handle.emit("run-output", Batch { project: path.to_path_buf(), run: p.run, lines, reset: std::mem::take(&mut p.reset) });
    }
}

/// Configurazioni con, in `debugger`, se c'è il debugger incluso (REQ-371).
#[derive(Serialize)]
pub struct Found {
    #[serde(flatten)]
    configs: Configs,
    debugger: bool,
}

/// Configurazioni del progetto aperto con il percorso `project` nella cartella `root`, con i file di progetto .NET
/// `files` (REQ-342 - REQ-350).
#[tauri::command(async)]
pub fn run_configs(app: State<App>, runs: State<Runs>, project: PathBuf, root: PathBuf, files: Vec<String>) -> Result<Found, String> {
    let root = app.known(&root)?;
    Ok(Found { configs: run::load(&root, &files, &store::read(&runs.data, &project)), debugger: debugops::find().is_some() })
}

/// Salva le mie configurazioni e la scelta (REQ-322, REQ-350).
#[tauri::command(async)]
pub fn run_save(runs: State<Runs>, project: PathBuf, mine: Vec<Config>, selected: Option<String>) -> Result<(), String> {
    store::write(&runs.data, &project, &store::Saved { project: project.clone(), selected, mine })
}

/// «Avvia», prima della compilazione (REQ-353): registra l'avvio della configurazione `config`, che da questo momento
/// «Ferma» può annullare, e ne dà il numero. Rifiuta se nel progetto c'è già un'app (REQ-315).
#[tauri::command]
pub fn run_begin(runs: State<Runs>, project: PathBuf, config: String) -> Result<u64, String> {
    let state = runs.project(&project);
    let mut p = state.lock().unwrap();
    if let Some(r) = &p.app {
        return Err(format!("{} è già avviata", r.config));
    }
    let id = runs.last.fetch_add(1, Ordering::SeqCst) + 1;
    p.app = Some(Running { id, config, pid: 0, cancel: Arc::new(Cancel::default()), taken: false, debug: false, session: None, halt: None });
    Ok(id)
}

/// L'avvio `id` non parte più, per esempio perché la compilazione non è riuscita; se è già partito non cambia nulla.
#[tauri::command]
pub fn run_release(runs: State<Runs>, project: PathBuf, id: u64) {
    let state = runs.project(&project);
    let mut p = state.lock().unwrap();
    if p.app.as_ref().is_some_and(|r| r.id == id && !r.taken) {
        p.app = None;
    }
}

/// «Avvia» e «Avvia con debugger» (`debug`) dopo la compilazione (REQ-353, REQ-354, REQ-365): avvia l'avvio `id`
/// registrato da `run_begin` e risponde quando l'app è partita, o senza `pid` se nel frattempo è stato fermato.
/// `values`: i valori chiesti all'utente, solo per questo avvio (REQ-352); `time`: ora di avvio, scritta nella prima riga.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn run_start(handle: AppHandle, app: State<App>, runs: State<Runs>, project: PathBuf, id: u64, root: PathBuf, config: Config, values: HashMap<String, String>, time: String, debug: bool) -> Result<Started, String> {
    let root = app.known(&root)?;
    let state = runs.project(&project);
    let (cancel, run) = {
        let mut p = state.lock().unwrap();
        let Some(r) = p.app.as_mut().filter(|r| r.id == id && !r.taken) else {
            return Ok(Started { pid: None, run: id, debugger: None });
        };
        if r.cancel.cancelled() {
            p.app = None;
            return Ok(Started { pid: None, run: id, debugger: None });
        }
        r.taken = true;
        r.debug = debug;
        let cancel = r.cancel.clone();
        // Un nuovo avvio svuota il pannello (REQ-354).
        let end = p.output.end();
        p.output.clear();
        p.run = id;
        p.sent = end;
        p.reset = true;
        p.ended = None;
        flush(&handle, &project, &mut p);
        (cancel, id)
    };
    let failed = |message: String| {
        let mut p = state.lock().unwrap();
        p.app = None;
        p.ended = Some(Ended { stopped: cancel.cancelled(), failed: (!cancel.cancelled()).then(|| message.clone()), ..Ended::default() });
        if cancel.cancelled() {
            p.output.push("Processo fermato".into());
        } else {
            p.output.push_styled(message.clone(), ERROR);
        }
        flush(&handle, &project, &mut p);
        if cancel.cancelled() { Ok(Started { pid: None, run, debugger: None }) } else { Err(message) }
    };
    let exe = match projects::read(&root, &config.project) {
        Some(exe) => exe,
        None => {
            let name = Path::new(&config.project).file_stem().unwrap_or_default().to_string_lossy().into_owned();
            return failed(format!("il progetto {name} non è più nella soluzione"));
        }
    };
    if cancel.cancelled() {
        return failed(String::new());
    }
    // Il debugger si cerca a ogni avvio, accanto all'eseguibile di Fantino (REQ-365, REQ-371).
    let debugger = match debug.then(debugops::find) {
        Some(None) => return failed("Debugger non trovato: reinstalla Fantino".into()),
        found => found.flatten(),
    };
    let program = match start::resolve(&root, &runs.data, &config, &exe, &values, &cancel, debug) {
        Ok(program) => program,
        Err(message) => return failed(message),
    };
    if cancel.cancelled() {
        return failed(String::new());
    }
    let (tx, rx) = mpsc::channel::<Result<Option<u32>, String>>();
    let thread_state = state.clone();
    match debugger {
        Some(debugger) => thread::spawn(move || debugops::watch(handle, project, thread_state, config, program, debugger, cancel, time, tx)),
        None => thread::spawn(move || watch(handle, project, thread_state, config, program, cancel, time, tx)),
    };
    match rx.recv() {
        Ok(Ok(pid)) => Ok(Started { pid, run, debugger: None }),
        Ok(Err(message)) if debug => Ok(Started { pid: None, run, debugger: Some(message) }),
        Ok(Err(message)) => Err(message),
        Err(_) => Err("l'avvio si è interrotto".into()),
    }
}

/// Manda le righe nuove alla finestra ogni `BATCH` finché non si chiude il canale restituito.
pub(crate) fn flusher(handle: &AppHandle, path: &Path, state: &Arc<Mutex<Project>>) -> (mpsc::Sender<()>, thread::JoinHandle<()>) {
    let (done, wake) = mpsc::channel::<()>();
    let (handle, path, state) = (handle.clone(), path.to_path_buf(), state.clone());
    let sender = thread::spawn(move || {
        while wake.recv_timeout(BATCH) == Err(mpsc::RecvTimeoutError::Timeout) {
            flush(&handle, &path, &mut state.lock().unwrap());
        }
    });
    (done, sender)
}

/// Fa partire l'app, raccoglie le righe e alla fine lo dice alla finestra (REQ-354, REQ-355, REQ-360, REQ-362).
#[allow(clippy::too_many_arguments)]
fn watch(handle: AppHandle, path: PathBuf, state: Arc<Mutex<Project>>, config: Config, program: start::Program, cancel: Arc<Cancel>, time: String, started: mpsc::Sender<Result<Option<u32>, String>>) {
    let (done, sender) = flusher(&handle, &path, &state);
    let mut browser = config.browser;
    let mut first_error: Option<String> = None;
    let mut pid = None;
    let status = process::stream(start::command(&program), &cancel, |id| {
        pid = Some(id);
        let mut p = state.lock().unwrap();
        if let Some(r) = p.app.as_mut() {
            r.pid = id;
        }
        p.output.push(format!("{} · {time} · PID {id}", config.name));
        let _ = started.send(Ok(Some(id)));
    }, |line, err| {
        state.lock().unwrap().output.push_styled(line.to_string(), if err { ERROR } else { NORMAL });
        if err && first_error.is_none() && !line.trim().is_empty() {
            first_error = Some(line.trim().to_string());
        }
        if browser && let Some(address) = start::listening(line) {
            browser = false;
            let _ = handle.emit("run-browser", Browser { project: path.clone(), url: start::browser_url(&config, address) });
        }
    });
    drop(done);
    let _ = sender.join();
    let stopped = cancel.cancelled();
    let (code, failed) = match (&status, pid) {
        (Err(_), None) if stopped => {
            let _ = started.send(Ok(None));
            (None, None)
        }
        (Err(e), None) => {
            let message = format!("il programma non è partito: {}", fantino_core::document::message(e));
            let _ = started.send(Err(message.clone()));
            (None, Some(message))
        }
        (Ok(status), _) => (status.code(), None),
        (Err(_), Some(_)) => (None, None),
    };
    // Su Linux il guardiano dice così che il programma non è partito.
    let guard = code == Some(127) && first_error.as_deref().is_some_and(|e| e.starts_with("Impossibile avviare il comando:"));
    let failed = failed.or_else(|| code.filter(|c| !stopped && (start::host_failure(*c) || guard)).map(|_| first_error.unwrap_or_else(|| "l'host di .NET non è partito".into())));
    let mut p = state.lock().unwrap();
    if pid.is_some() || stopped {
        match code {
            _ if stopped => p.output.push("Processo fermato".into()),
            Some(code) => p.output.push_styled(format!("Processo terminato con codice {code}"), if code == 0 { NORMAL } else { ERROR }),
            None => p.output.push_styled("Processo terminato".into(), ERROR),
        }
    } else if let Some(message) = &failed {
        p.output.push_styled(message.clone(), ERROR);
    }
    p.ended = Some(Ended { code, stopped, failed: failed.clone() });
    p.app = None;
    flush(&handle, &path, &mut p);
    // Se il programma non è partito, «Avvia» ha già avuto la risposta.
    if pid.is_some() {
        let run = p.run;
        let _ = handle.emit("run-exit", Exit { project: path, run, config: config.name, code, stopped, failed, debugger: None });
    }
}

/// «Ferma» (REQ-358, REQ-359): termina l'app e i suoi processi; se dopo 5 secondi non è terminata, il motivo.
#[tauri::command(async)]
pub fn run_stop(runs: State<Runs>, project: PathBuf) -> Result<(), String> {
    let state = runs.project(&project);
    let (cancel, name) = {
        let mut p = state.lock().unwrap();
        match &p.app {
            Some(r) if r.taken => (r.cancel.clone(), r.config.clone()),
            // Registrato ma non ancora preso in carico: non partirà più.
            Some(r) => {
                r.cancel.cancel();
                p.app = None;
                return Ok(());
            }
            None => return Ok(()),
        }
    };
    cancel.cancel();
    let until = Instant::now() + STOP_WAIT;
    while Instant::now() < until {
        if state.lock().unwrap().app.is_none() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let pid = state.lock().unwrap().app.as_ref().map_or(0, |r| r.pid);
    Err(format!("Impossibile fermare {name} (PID {pid}): il processo non è terminato dopo 5 secondi"))
}

/// «Pulisci» (REQ-329).
#[tauri::command]
pub fn run_clear(runs: State<Runs>, project: PathBuf) {
    runs.project(&project).lock().unwrap().output.clear();
}

/// Una pagina dello stato dalla riga `line`: la finestra chiede le pagine finché `more` (REQ-328).
#[tauri::command]
pub fn run_state(runs: State<Runs>, project: PathBuf, line: usize) -> Snapshot {
    let state = runs.project(&project);
    let p = state.lock().unwrap();
    let lines = page(&p, line, None);
    let more = lines.start + lines.lines.len() < p.output.end();
    let app = p.app.as_ref().filter(|r| r.taken).map(|r| AppInfo { config: r.config.clone(), pid: r.pid, debug: r.debug });
    let halt = p.app.as_ref().and_then(|r| r.halt.clone());
    Snapshot { app, halt, halt_seq: p.halt_seq, run: p.run, lines, more }
}

/// Ultime `n` righe del pannello «Avvio» e stato dell'app, per `output` (REQ-403), senza cambiare nulla.
pub(crate) fn tail(runs: &Runs, project: &Path, n: usize) -> Tail {
    let Some(state) = runs.projects.lock().unwrap().get(project).cloned() else { return Tail::new("nessuna", "Nessun avvio") };
    let p = state.lock().unwrap();
    let mut tail = match (&p.app, &p.ended) {
        (Some(r), _) if r.taken && r.pid > 0 => match &r.halt {
            Some(h) if h.exception => Tail::new("eccezione", &format!("{}: ferma per un'eccezione non gestita (PID {})\n{}", r.config, r.pid, h.title)).with(json!({ "pid": r.pid, "eccezione": h.title, "chiamate": h.stack })),
            Some(h) => Tail::new("ferma", &format!("{} è ferma nel debugger (PID {}): {}", r.config, r.pid, h.title)).with(json!({ "pid": r.pid })),
            None => Tail::new("in_corso", &format!("{} in corso (PID {})", r.config, r.pid)).with(json!({ "pid": r.pid })),
        },
        (Some(r), _) => Tail::new("in_avvio", &format!("Avvio di {} in corso", r.config)),
        (None, Some(e)) if e.stopped => Tail::new("fermata", "App fermata"),
        (None, Some(Ended { failed: Some(why), .. })) => Tail::new("non_avviata", &format!("App non avviata: {why}")).with(json!({ "motivo": why })),
        (None, Some(Ended { code: Some(c), .. })) => Tail::new("terminata", &format!("App terminata con codice {c}")).with(json!({ "codice": c })),
        (None, Some(_)) => Tail::new("terminata", "App terminata"),
        (None, None) => Tail::new("nessuna", "Nessun avvio"),
    };
    tail.lines(&p.output, n);
    tail
}

/// Il progetto è stato chiuso: il suo output non serve più.
#[tauri::command]
pub fn run_forget(runs: State<Runs>, project: PathBuf) {
    let mut all = runs.projects.lock().unwrap();
    if all.get(&project).is_some_and(|p| p.lock().unwrap().app.is_none()) {
        all.remove(&project);
    }
}
