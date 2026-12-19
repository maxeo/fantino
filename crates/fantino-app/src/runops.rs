//! App avviate da Fantino (REQ-342 - REQ-364): configurazioni, al massimo un'app per progetto (REQ-315), avviata come
//! la compilazione, legata a Fantino e fermata con tutti i suoi processi (REQ-320, REQ-358). L'output resta per progetto
//! (REQ-330) e va alla finestra a pacchetti (REQ-414). Un progetto si riconosce dal percorso con cui è aperto.
use crate::App;
use fantino_core::{
    build::output::{ERROR, Lines, NORMAL, Output},
    process::{self, Cancel},
    run::{self, Config, Configs, projects, start, store},
};
use serde::Serialize;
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
/// avviato quando `pid` non è zero. Da subito «Ferma» lo raggiunge.
struct Running {
    id: u64,
    config: String,
    pid: u32,
    cancel: Arc<Cancel>,
    taken: bool,
}

#[derive(Default)]
struct Project {
    output: Output,
    /// Numero dell'avvio, unico in tutta la sessione: la finestra scarta i pacchetti e le fini di quelli precedenti,
    /// anche dopo la chiusura e la riapertura del progetto.
    run: u64,
    /// Righe già mandate alla finestra.
    sent: usize,
    /// È iniziato un nuovo avvio: la finestra svuota il pannello (REQ-354).
    reset: bool,
    app: Option<Running>,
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

    fn project(&self, path: &Path) -> Arc<Mutex<Project>> {
        self.projects.lock().unwrap().entry(path.to_path_buf()).or_default().clone()
    }
}

#[derive(Clone, Serialize)]
struct Batch {
    project: PathBuf,
    run: u64,
    lines: Lines,
    reset: bool,
}

/// Fine dell'app: `failed` se non è riuscita a partire (REQ-362), con il motivo.
#[derive(Clone, Serialize)]
struct Exit {
    project: PathBuf,
    run: u64,
    config: String,
    code: Option<i32>,
    stopped: bool,
    failed: Option<String>,
}

#[derive(Clone, Serialize)]
struct Browser {
    project: PathBuf,
    url: String,
}

/// App del progetto, per la scheda e la barra di esecuzione.
#[derive(Clone, Serialize)]
pub struct AppInfo {
    config: String,
    pid: u32,
}

/// Stato di un progetto per il pannello «Avvio», a pagine: `more` dice che ci sono altre righe.
#[derive(Serialize)]
pub struct Snapshot {
    app: Option<AppInfo>,
    run: u64,
    lines: Lines,
    more: bool,
}

/// Esito di «Avvia»: senza `pid` l'avvio è stato fermato prima di partire; `run` è il numero dell'avvio.
#[derive(Serialize)]
pub struct Started {
    pid: Option<u32>,
    run: u64,
}

fn page(p: &Project, from: usize, project: Option<&Path>) -> Lines {
    let path_bytes = project.map_or(0, |path| serde_json::to_vec(path).unwrap().len());
    p.output.since_limited(from, (BATCH_BYTES - 256).saturating_sub(path_bytes))
}

/// Manda alla finestra le righe che non ha ancora ricevuto, sotto il lucchetto, così i pacchetti arrivano in ordine.
fn flush(handle: &AppHandle, path: &Path, p: &mut Project) {
    while p.sent < p.output.end() || p.reset {
        let lines = page(p, p.sent, Some(path));
        if !p.reset && lines.start == p.sent && lines.lines.is_empty() {
            break;
        }
        p.sent = lines.start + lines.lines.len();
        let _ = handle.emit("run-output", Batch { project: path.to_path_buf(), run: p.run, lines, reset: std::mem::take(&mut p.reset) });
    }
}

/// Configurazioni del progetto aperto con il percorso `project` nella cartella `root`, con i file di progetto .NET
/// `files` (REQ-342 - REQ-350).
#[tauri::command(async)]
pub fn run_configs(app: State<App>, runs: State<Runs>, project: PathBuf, root: PathBuf, files: Vec<String>) -> Result<Configs, String> {
    let root = app.known(&root)?;
    Ok(run::load(&root, &files, &store::read(&runs.data, &project)))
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
    p.app = Some(Running { id, config, pid: 0, cancel: Arc::new(Cancel::default()), taken: false });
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

/// «Avvia» dopo la compilazione (REQ-353, REQ-354): avvia l'avvio `id` registrato da `run_begin` e risponde quando
/// l'app è partita, o senza `pid` se nel frattempo è stato fermato. `values`: i valori chiesti all'utente, solo per
/// questo avvio (REQ-352); `time`: ora di avvio, scritta nella prima riga.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn run_start(handle: AppHandle, app: State<App>, runs: State<Runs>, project: PathBuf, id: u64, root: PathBuf, config: Config, values: HashMap<String, String>, time: String) -> Result<Started, String> {
    let root = app.known(&root)?;
    let state = runs.project(&project);
    let (cancel, run) = {
        let mut p = state.lock().unwrap();
        let Some(r) = p.app.as_mut().filter(|r| r.id == id && !r.taken) else {
            return Ok(Started { pid: None, run: id });
        };
        if r.cancel.cancelled() {
            p.app = None;
            return Ok(Started { pid: None, run: id });
        }
        r.taken = true;
        let cancel = r.cancel.clone();
        // Un nuovo avvio svuota il pannello (REQ-354).
        let end = p.output.end();
        p.output.clear();
        p.run = id;
        p.sent = end;
        p.reset = true;
        flush(&handle, &project, &mut p);
        (cancel, id)
    };
    let failed = |message: String| {
        let mut p = state.lock().unwrap();
        p.app = None;
        if cancel.cancelled() {
            p.output.push("Processo fermato".into());
        } else {
            p.output.push_styled(message.clone(), ERROR);
        }
        flush(&handle, &project, &mut p);
        if cancel.cancelled() { Ok(Started { pid: None, run }) } else { Err(message) }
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
    let program = match start::resolve(&root, &runs.data, &config, &exe, &values, &cancel) {
        Ok(program) => program,
        Err(message) => return failed(message),
    };
    if cancel.cancelled() {
        return failed(String::new());
    }
    let (tx, rx) = mpsc::channel::<Result<Option<u32>, String>>();
    let thread_state = state.clone();
    thread::spawn(move || watch(handle, project, thread_state, config, program, cancel, time, tx));
    match rx.recv() {
        Ok(Ok(pid)) => Ok(Started { pid, run }),
        Ok(Err(message)) => Err(message),
        Err(_) => Err("l'avvio si è interrotto".into()),
    }
}

/// Fa partire l'app, raccoglie le righe e alla fine lo dice alla finestra (REQ-354, REQ-355, REQ-360, REQ-362).
#[allow(clippy::too_many_arguments)]
fn watch(handle: AppHandle, path: PathBuf, state: Arc<Mutex<Project>>, config: Config, program: start::Program, cancel: Arc<Cancel>, time: String, started: mpsc::Sender<Result<Option<u32>, String>>) {
    let (done, wake) = mpsc::channel::<()>();
    let sender = {
        let (handle, path, state) = (handle.clone(), path.clone(), state.clone());
        thread::spawn(move || {
            while wake.recv_timeout(BATCH) == Err(mpsc::RecvTimeoutError::Timeout) {
                flush(&handle, &path, &mut state.lock().unwrap());
            }
        })
    };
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
    p.app = None;
    flush(&handle, &path, &mut p);
    // Se il programma non è partito, «Avvia» ha già avuto la risposta.
    if pid.is_some() {
        let run = p.run;
        let _ = handle.emit("run-exit", Exit { project: path, run, config: config.name, code, stopped, failed });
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
    let app = p.app.as_ref().filter(|r| r.taken).map(|r| AppInfo { config: r.config.clone(), pid: r.pid });
    Snapshot { app, run: p.run, lines, more }
}

/// Il progetto è stato chiuso: il suo output non serve più.
#[tauri::command]
pub fn run_forget(runs: State<Runs>, project: PathBuf) {
    let mut all = runs.projects.lock().unwrap();
    if all.get(&project).is_some_and(|p| p.lock().unwrap().app.is_none()) {
        all.remove(&project);
    }
}
