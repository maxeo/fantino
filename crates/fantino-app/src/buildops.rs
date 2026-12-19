//! Compilazioni di Fantino: al massimo una per progetto (REQ-315), fuori dal thread dell'interfaccia (REQ-316), con
//! l'output tenuto per progetto (REQ-330, REQ-338) e mandato alla finestra a pacchetti, per non intasarla (REQ-413).
//! Un progetto si riconosce dal percorso con cui è aperto, la soluzione o la cartella: due soluzioni nella stessa
//! cartella sono due progetti. La cartella serve solo a trovare i file.
use crate::{App, agentrun::Tail, nugetops::{Nugets, Work}};
use fantino_core::{
    agents::outcome::{Problems, problems},
    build::{self, BuildError, Outcome, diagnostic::Diagnostic, links::{self, Span}, output::{Lines, Output}},
    process::Cancel,
    run::{projects, start},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

/// Ogni quanto arrivano alla finestra le righe nuove.
const BATCH: Duration = Duration::from_millis(100);
/// Dimensione massima di un pacchetto per la finestra.
const BATCH_BYTES: usize = 256 * 1024;

/// Esito mostrato nella barra di stato e nel riquadro di avviso.
#[derive(Clone, Serialize)]
pub struct Finished {
    #[serde(flatten)]
    outcome: Outcome,
    millis: u64,
    /// Progetti classici compilati con `dotnet build` (REQ-314).
    classic: bool,
    /// Framework compilato prima dell'avvio, lo stesso con cui l'app parte (REQ-353); vuoto per «Compila».
    framework: String,
}

#[derive(Default)]
struct Project {
    output: Output,
    diagnostics: Vec<Diagnostic>,
    /// Compilazione in corso: numero della richiesta della finestra e interruzione.
    running: Option<(u64, Arc<Cancel>)>,
    /// «Ferma» arrivato prima della richiesta con questo numero: vale appena la richiesta arriva.
    stop_asked: Option<u64>,
    /// Numero progressivo della compilazione: la finestra scarta i pacchetti di quelle precedenti.
    build: u64,
    /// Righe ed errori già mandati alla finestra.
    sent: usize,
    sent_diagnostics: usize,
    /// È iniziata una nuova compilazione: la finestra svuota elenco e output.
    reset: bool,
    finished: bool,
    /// Esito dell'ultima compilazione finita, per `output` degli agenti (REQ-403).
    last: Option<Finished>,
}

#[derive(Default)]
pub struct Builds {
    projects: Mutex<HashMap<PathBuf, Arc<Mutex<Project>>>>,
}

impl Builds {
    fn project(&self, path: &Path) -> Arc<Mutex<Project>> {
        self.projects.lock().unwrap().entry(path.to_path_buf()).or_default().clone()
    }
}

/// Righe ed errori nuovi di un progetto. `from`: numero del primo errore del pacchetto.
#[derive(Clone, Serialize)]
struct Batch {
    project: PathBuf,
    build: u64,
    lines: Lines,
    diagnostics: Vec<Diagnostic>,
    from: usize,
    reset: bool,
}

/// Stato di un progetto per i pannelli, chiesto cambiando progetto (REQ-328), a pagine come i pacchetti. `from`: numero
/// del primo errore della pagina; `more`: ci sono altre righe o altri errori.
#[derive(Serialize)]
pub struct Snapshot {
    running: bool,
    build: u64,
    lines: Lines,
    diagnostics: Vec<Diagnostic>,
    from: usize,
    more: bool,
    finished: bool,
}

/// Righe ed errori entro il limite della pagina, riservando spazio alle chiavi e ai contatori della risposta.
fn page(p: &Project, line: usize, from: usize, project: Option<&Path>) -> (Lines, Vec<Diagnostic>) {
    // Solo i pacchetti inviati come eventi ripetono il percorso, comprese le sequenze di escape del JSON.
    let path_bytes = project.map_or(0, |path| serde_json::to_vec(path).unwrap().len());
    let mut left = (BATCH_BYTES - 256).saturating_sub(path_bytes);
    let diagnostics = p.diagnostics.iter().skip(from).take_while(|d| {
        let size = serde_json::to_vec(d).unwrap().len() + 1;
        if size > left { return false; }
        left -= size;
        true
    }).cloned().collect();
    (p.output.since_limited(line, left), diagnostics)
}

/// Manda alla finestra ciò che non ha ancora ricevuto, in pacchetti non troppo grandi; sotto il lucchetto, così i
/// pacchetti arrivano in ordine.
fn flush(handle: &AppHandle, path: &Path, p: &mut Project) {
    while p.sent < p.output.end() || p.sent_diagnostics < p.diagnostics.len() || p.reset {
        let from = p.sent_diagnostics;
        let (lines, diagnostics) = page(p, p.sent, from, Some(path));
        // Una pagina che non fa avanzare nulla non si ripete. Il pacchetto che svuota il pannello parte comunque.
        if !p.reset && lines.start == p.sent && lines.lines.is_empty() && diagnostics.is_empty() {
            break;
        }
        p.sent = lines.start + lines.lines.len();
        p.sent_diagnostics = from + diagnostics.len();
        let batch = Batch { project: path.to_path_buf(), build: p.build, lines, diagnostics, from, reset: std::mem::take(&mut p.reset) };
        let _ = handle.emit("build-output", batch);
    }
}

/// Compila `target` (REQ-333) del progetto aperto con il percorso `project`, nella cartella `root`, e risponde alla
/// fine. `id`: numero della richiesta, per «Ferma»; `time`: ora di inizio, scritta nella prima riga (REQ-335);
/// `framework`: solo prima dell'avvio, quello della configurazione, vuoto per scegliere il primo del progetto .NET dopo il
/// salvataggio dei file (REQ-353).
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn build_run(handle: AppHandle, app: State<App>, builds: State<Builds>, nugets: State<Nugets>, project: PathBuf, root: PathBuf, target: PathBuf, time: String, id: u64, framework: Option<String>) -> Result<Finished, BuildError> {
    let root = app.known(&root).map_err(|message| BuildError::Failed { message })?;
    if let Some(framework) = framework.as_deref().filter(|f| !f.is_empty() && !build::valid_framework(f)) {
        return Err(BuildError::Failed { message: format!("Framework non valido: {framework}") });
    }
    // REQ-434: un'operazione NuGet e una compilazione, anche quella di «Avvia», scrivono entrambe nella cartella `obj`.
    // La prenotazione vale fino alla fine della compilazione.
    let _reserved = nugets.reserve(&project, Work::Build).map_err(|message| BuildError::Failed { message: message.into() })?;
    let state = builds.project(&project);
    let cancel = Arc::new(Cancel::default());
    {
        let mut p = state.lock().unwrap();
        if p.running.is_some() {
            return Err(BuildError::Failed { message: "È in corso una compilazione".into() });
        }
        p.running = Some((id, cancel.clone()));
        // «Ferma» è arrivato mentre la richiesta era in viaggio.
        if p.stop_asked.take() == Some(id) {
            cancel.cancel();
        }
    }
    let result = run(&handle, &project, &root, &state, &target, framework.as_deref(), &time, &cancel);
    let mut p = state.lock().unwrap();
    p.running = None;
    flush(&handle, &project, &mut p);
    if let Ok(f) = &result {
        p.finished = true;
        p.last = Some(f.clone());
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn run(handle: &AppHandle, path: &Path, root: &Path, state: &Arc<Mutex<Project>>, target: &Path, framework: Option<&str>, time: &str, cancel: &Cancel) -> Result<Finished, BuildError> {
    let stopped = |classic| Ok(Finished { outcome: Outcome { stopped: true, ..Outcome::default() }, millis: 0, classic, framework: String::new() });
    if cancel.cancelled() {
        return stopped(false);
    }
    let mut plan = match build::prepare(root, target, cancel) {
        // «Ferma» durante la richiesta della versione del .NET SDK.
        Err(_) if cancel.cancelled() => return stopped(false),
        plan => plan?,
    };
    // I file sono già salvati: il framework si sceglie ora, una volta sola, e «Avvia» usa lo stesso.
    if let Some(framework) = framework {
        let project = projects::read(root, &target.to_string_lossy());
        plan.framework = start::framework(framework, project.as_ref());
    }
    if cancel.cancelled() {
        return stopped(plan.classic);
    }
    let started = Instant::now();
    {
        // REQ-338: la nuova compilazione svuota elenco e output.
        let mut p = state.lock().unwrap();
        let end = p.output.end();
        p.output.clear();
        p.diagnostics.clear();
        p.build += 1;
        p.sent = end;
        p.sent_diagnostics = 0;
        p.reset = true;
        p.finished = false;
        p.output.push(format!("{} · {time}", plan.describe()));
        flush(handle, path, &mut p);
    }
    // Il pacchetto parte ogni `BATCH`; alla fine il thread si ferma subito, senza far aspettare la risposta.
    let (done, wake) = mpsc::channel::<()>();
    let sender = {
        let (handle, path, state) = (handle.clone(), path.to_path_buf(), state.clone());
        thread::spawn(move || {
            while wake.recv_timeout(BATCH) == Err(mpsc::RecvTimeoutError::Timeout) {
                flush(&handle, &path, &mut state.lock().unwrap());
            }
        })
    };
    let outcome = build::run(&plan, root, cancel, |line, d| {
        let mut p = state.lock().unwrap();
        p.output.push(line.to_string());
        p.diagnostics.extend(d);
    });
    let millis = started.elapsed().as_millis() as u64;
    drop(done);
    let _ = sender.join();
    Ok(Finished { outcome: outcome?, millis, classic: plan.classic, framework: plan.framework })
}

/// «Ferma» (REQ-339): interrompe la compilazione della richiesta `id` e i processi partiti per essa, anche se la
/// richiesta non è ancora arrivata.
#[tauri::command]
pub fn build_stop(builds: State<Builds>, project: PathBuf, id: u64) {
    let state = builds.project(&project);
    let mut p = state.lock().unwrap();
    match &p.running {
        Some((running, cancel)) if *running == id => cancel.cancel(),
        _ => p.stop_asked = Some(id),
    }
}

/// «Pulisci» (REQ-329): svuota l'output mostrato; l'elenco degli errori resta.
#[tauri::command]
pub fn build_clear(builds: State<Builds>, project: PathBuf) {
    builds.project(&project).lock().unwrap().output.clear();
}

/// Una pagina dello stato, dalla riga `line` e dall'errore `from`: la finestra chiede le pagine finché `more`.
#[tauri::command]
pub fn build_state(builds: State<Builds>, project: PathBuf, line: usize, from: usize) -> Snapshot {
    let state = builds.project(&project);
    let p = state.lock().unwrap();
    let (lines, diagnostics) = page(&p, line, from, None);
    let more = lines.start + lines.lines.len() < p.output.end() || from + diagnostics.len() < p.diagnostics.len();
    Snapshot { running: p.running.is_some(), build: p.build, lines, diagnostics, from, more, finished: p.finished }
}

/// Errori e avvisi dell'ultima compilazione del progetto, per la risposta di `compila` e `avvia` (REQ-399).
#[tauri::command]
pub fn build_problems(builds: State<Builds>, project: PathBuf) -> Problems {
    let state = builds.projects.lock().unwrap().get(&project).cloned();
    state.map_or_else(|| problems(&[]), |s| problems(&s.lock().unwrap().diagnostics))
}

/// Ultime `n` righe del pannello «Compilazione» e stato, per `output` (REQ-403), senza cambiare nulla.
pub(crate) fn tail(builds: &Builds, project: &Path, n: usize) -> Tail {
    let Some(state) = builds.projects.lock().unwrap().get(project).cloned() else { return Tail::new("nessuna", "Nessuna compilazione") };
    let p = state.lock().unwrap();
    let mut tail = match &p.last {
        _ if p.running.is_some() => Tail::new("in_corso", "Compilazione in corso"),
        None => Tail::new("nessuna", "Nessuna compilazione"),
        Some(f) if f.outcome.stopped => Tail::new("fermata", "Compilazione fermata"),
        Some(f) => {
            let (e, w) = (f.outcome.errors, f.outcome.warnings);
            let counts = format!("{e} {}, {w} {}", if e == 1 { "errore" } else { "errori" }, if w == 1 { "avviso" } else { "avvisi" });
            if f.outcome.ok { Tail::new("riuscita", &format!("Compilazione riuscita: {counts}")) } else { Tail::new("non_riuscita", &format!("Compilazione non riuscita: {counts}")) }
        }
    };
    tail.lines(&p.output, n);
    tail
}

/// Il progetto è stato chiuso: il suo output non serve più.
#[tauri::command]
pub fn build_forget(builds: State<Builds>, project: PathBuf) {
    let mut all = builds.projects.lock().unwrap();
    if all.get(&project).is_some_and(|p| p.lock().unwrap().running.is_none()) {
        all.remove(&project);
    }
}

/// Collegamenti delle righe `lines` dell'output (REQ-332): indirizzi e file del progetto `root` che esistono.
#[tauri::command(async)]
pub fn build_links(app: State<App>, root: PathBuf, lines: Vec<String>) -> Result<Vec<Vec<Span>>, String> {
    let root = app.known(&root)?;
    Ok(links::resolve(&root, &lines))
}

#[test]
fn batch_budget_includes_the_escaped_project_path() {
    let project = PathBuf::from(r"C:\Progetti\".to_string() + &r"App\".repeat(850) + "App.slnx");
    let mut p = Project::default();
    for _ in 0..300 {
        p.output.push("x".repeat(997));
    }
    let (lines, diagnostics) = page(&p, 0, 0, Some(&project));
    assert!(!lines.lines.is_empty());
    let batch = Batch { project, build: 1, lines, diagnostics, from: 0, reset: true };
    assert!(serde_json::to_vec(&batch).unwrap().len() <= BATCH_BYTES);
}
