//! Compilazioni di Fantino: al massimo una per progetto (REQ-315), fuori dal thread dell'interfaccia (REQ-316), con
//! l'output tenuto per progetto (REQ-330, REQ-338) e mandato alla finestra a pacchetti, per non intasarla (REQ-413).
use crate::App;
use fantino_core::{
    build::{self, BuildError, Outcome, diagnostic::Diagnostic, output::{Lines, Output}},
    process::Cancel,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

/// Ogni quanto arrivano alla finestra le righe nuove.
const BATCH: Duration = Duration::from_millis(100);

/// Esito mostrato nella barra di stato e nel riquadro di avviso.
#[derive(Clone, Serialize)]
pub struct Finished {
    #[serde(flatten)]
    outcome: Outcome,
    millis: u64,
    /// Progetti classici compilati con `dotnet build` (REQ-314).
    classic: bool,
}

#[derive(Default)]
struct Project {
    output: Output,
    diagnostics: Vec<Diagnostic>,
    running: Option<Arc<Cancel>>,
    /// Righe ed errori già mandati alla finestra.
    sent: usize,
    sent_diagnostics: usize,
    /// È iniziata una nuova compilazione: la finestra svuota elenco e output.
    reset: bool,
    finished: Option<Finished>,
}

#[derive(Default)]
pub struct Builds {
    projects: Mutex<HashMap<PathBuf, Arc<Mutex<Project>>>>,
}

impl Builds {
    fn project(&self, root: &PathBuf) -> Arc<Mutex<Project>> {
        self.projects.lock().unwrap().entry(root.clone()).or_default().clone()
    }
}

/// Righe ed errori nuovi di un progetto. `from`: numero del primo errore del pacchetto.
#[derive(Clone, Serialize)]
struct Batch {
    root: PathBuf,
    lines: Lines,
    diagnostics: Vec<Diagnostic>,
    from: usize,
    reset: bool,
}

/// Stato di un progetto per i pannelli, chiesto cambiando progetto (REQ-328).
#[derive(Serialize)]
pub struct Snapshot {
    running: bool,
    lines: Lines,
    diagnostics: Vec<Diagnostic>,
    finished: Option<Finished>,
}

/// Manda alla finestra ciò che non ha ancora ricevuto; sotto il lucchetto, così i pacchetti arrivano in ordine.
fn flush(handle: &AppHandle, root: &PathBuf, p: &mut Project) {
    if p.sent == p.output.end() && p.sent_diagnostics == p.diagnostics.len() && !p.reset {
        return;
    }
    let batch = Batch {
        root: root.clone(),
        lines: p.output.since(p.sent),
        diagnostics: p.diagnostics[p.sent_diagnostics..].to_vec(),
        from: p.sent_diagnostics,
        reset: std::mem::take(&mut p.reset),
    };
    p.sent = p.output.end();
    p.sent_diagnostics = p.diagnostics.len();
    let _ = handle.emit("build-output", batch);
}

/// Compila `target` (REQ-333) e risponde alla fine. `time`: ora di inizio, scritta nella prima riga (REQ-335).
#[tauri::command(async)]
pub fn build_run(handle: AppHandle, app: State<App>, builds: State<Builds>, root: PathBuf, target: PathBuf, time: String) -> Result<Finished, BuildError> {
    let root = app.known(&root).map_err(|message| BuildError::Failed { message })?;
    let project = builds.project(&root);
    let cancel = Arc::new(Cancel::default());
    {
        let mut p = project.lock().unwrap();
        if p.running.is_some() {
            return Err(BuildError::Failed { message: "È in corso una compilazione".into() });
        }
        p.running = Some(cancel.clone());
    }
    let result = run(&handle, &root, &project, &target, &time, &cancel);
    let mut p = project.lock().unwrap();
    p.running = None;
    flush(&handle, &root, &mut p);
    if let Ok(f) = &result {
        p.finished = Some(f.clone());
    }
    result
}

fn run(handle: &AppHandle, root: &PathBuf, project: &Arc<Mutex<Project>>, target: &std::path::Path, time: &str, cancel: &Cancel) -> Result<Finished, BuildError> {
    let plan = build::prepare(root, target)?;
    if cancel.cancelled() {
        return Ok(Finished { outcome: Outcome { stopped: true, ..Outcome::default() }, millis: 0, classic: plan.classic });
    }
    let started = Instant::now();
    {
        // REQ-338: la nuova compilazione svuota elenco e output.
        let mut p = project.lock().unwrap();
        let end = p.output.end();
        p.output.clear();
        p.diagnostics.clear();
        p.sent = end;
        p.sent_diagnostics = 0;
        p.reset = true;
        p.finished = None;
        p.output.push(format!("{} · {time}", plan.describe()));
        flush(handle, root, &mut p);
    }
    // Il pacchetto parte ogni `BATCH`; alla fine il thread si ferma subito, senza far aspettare la risposta.
    let (done, wake) = mpsc::channel::<()>();
    let sender = {
        let (handle, root, project) = (handle.clone(), root.clone(), project.clone());
        thread::spawn(move || {
            while wake.recv_timeout(BATCH) == Err(mpsc::RecvTimeoutError::Timeout) {
                flush(&handle, &root, &mut project.lock().unwrap());
            }
        })
    };
    let outcome = build::run(&plan, root, cancel, |line, d| {
        let mut p = project.lock().unwrap();
        p.output.push(line.to_string());
        p.diagnostics.extend(d);
    });
    let millis = started.elapsed().as_millis() as u64;
    drop(done);
    let _ = sender.join();
    Ok(Finished { outcome: outcome?, millis, classic: plan.classic })
}

/// «Ferma» (REQ-339): interrompe la compilazione e i processi partiti per essa.
#[tauri::command]
pub fn build_stop(builds: State<Builds>, root: PathBuf) {
    let p = builds.project(&root);
    let cancel = p.lock().unwrap().running.clone();
    if let Some(c) = cancel {
        c.cancel();
    }
}

/// «Pulisci» (REQ-329): svuota l'output mostrato; l'elenco degli errori resta.
#[tauri::command]
pub fn build_clear(builds: State<Builds>, root: PathBuf) {
    builds.project(&root).lock().unwrap().output.clear();
}

#[tauri::command]
pub fn build_state(builds: State<Builds>, root: PathBuf) -> Snapshot {
    let p = builds.project(&root);
    let p = p.lock().unwrap();
    Snapshot { running: p.running.is_some(), lines: p.output.since(0), diagnostics: p.diagnostics.clone(), finished: p.finished.clone() }
}
