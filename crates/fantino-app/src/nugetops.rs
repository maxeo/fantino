//! Operazioni NuGet di Fantino (REQ-433 - REQ-435): al massimo una per progetto e mai insieme a una compilazione dello
//! stesso progetto (REQ-434), fuori dal thread dell'interfaccia (REQ-496), con l'avanzamento mandato alla finestra man
//! mano. Un progetto si riconosce dal percorso con cui è aperto, come per la compilazione.
use crate::{App, buildops::Builds};
use fantino_core::{
    nuget::{self, NugetError, Step, feeds::Feeds, refs::ProjectPackages},
    process::Cancel,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};
use tauri::{State, ipc::Channel};

#[derive(Default)]
struct Running {
    /// Operazione in corso: numero della richiesta della finestra e interruzione.
    op: Option<(u64, Arc<Cancel>)>,
    /// «Annulla» arrivato prima della richiesta con questo numero.
    cancel_asked: Option<u64>,
}

#[derive(Default)]
pub struct Nugets {
    projects: Mutex<HashMap<PathBuf, Running>>,
}

impl Nugets {
    /// Nel progetto aperto con `project` è in corso un'operazione NuGet (REQ-434).
    pub fn busy(&self, project: &Path) -> bool {
        self.projects.lock().unwrap().get(project).is_some_and(|r| r.op.is_some())
    }
}

/// Operazione chiesta dalla finestra.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// «Restore» (REQ-481).
    Restore,
    /// Controllo dei pacchetti, con il restore prima se serve (REQ-449, REQ-454).
    Check,
}

/// Fine di un'operazione: durata e se è stata annullata.
#[derive(Serialize)]
pub struct Done {
    millis: u64,
    cancelled: bool,
}

/// Pacchetti diretti dei progetti .NET, letti dai file senza rete né processi (REQ-449, REQ-495).
#[tauri::command(async)]
pub fn nuget_read(app: State<App>, project: PathBuf, root: PathBuf) -> Result<Vec<ProjectPackages>, String> {
    let root = app.known(&root)?;
    Ok(nuget::installed(&root, &project))
}

/// Esegue l'operazione `kind` nel progetto aperto con `project` nella cartella `root`; `steps` riceve l'avanzamento.
/// `id`: numero della richiesta, per «Annulla».
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn nuget_run(app: State<App>, nugets: State<Nugets>, builds: State<Builds>, project: PathBuf, root: PathBuf, kind: Kind, prerelease: bool, id: u64, steps: Channel<Step>) -> Result<Done, NugetError> {
    let root = app.known(&root).map_err(|reason| NugetError::Failed { reason, details: String::new() })?;
    let busy = |reason: &str| Err(NugetError::Failed { reason: reason.into(), details: String::new() });
    if builds.busy(&project) {
        return busy("È in corso una compilazione");
    }
    let cancel = Arc::new(Cancel::default());
    {
        let mut all = nugets.projects.lock().unwrap();
        let r = all.entry(project.clone()).or_default();
        if r.op.is_some() {
            return busy("È in corso un'operazione NuGet");
        }
        r.op = Some((id, cancel.clone()));
        // «Annulla» è arrivato mentre la richiesta era in viaggio.
        if r.cancel_asked.take() == Some(id) {
            cancel.cancel();
        }
    }
    let started = Instant::now();
    let mut send = |s: Step| { let _ = steps.send(s); };
    let result = nuget::prepare(&root, &project).and_then(|ctx| match kind {
        Kind::Restore => nuget::restore(&ctx, &cancel, &mut send),
        Kind::Check => nuget::check(&ctx, prerelease, &cancel, &mut send),
    });
    if let Some(r) = nugets.projects.lock().unwrap().get_mut(&project) {
        r.op = None;
    }
    let millis = started.elapsed().as_millis() as u64;
    match result {
        Ok(()) => Ok(Done { millis, cancelled: false }),
        Err(NugetError::Cancelled) => Ok(Done { millis, cancelled: true }),
        Err(_) if cancel.cancelled() => Ok(Done { millis, cancelled: true }),
        Err(e) => Err(e),
    }
}

/// «Annulla» (REQ-435): interrompe l'operazione della richiesta `id` e i processi partiti per essa, anche se la
/// richiesta non è ancora arrivata.
#[tauri::command]
pub fn nuget_cancel(nugets: State<Nugets>, project: PathBuf, id: u64) {
    let mut all = nugets.projects.lock().unwrap();
    let r = all.entry(project).or_default();
    match &r.op {
        Some((running, cancel)) if *running == id => cancel.cancel(),
        _ => r.cancel_asked = Some(id),
    }
}

/// Feed della configurazione NuGet del progetto (REQ-459). Non è un'operazione: legge solo la configurazione.
#[tauri::command(async)]
pub fn nuget_feeds(app: State<App>, project: PathBuf, root: PathBuf) -> Result<Feeds, NugetError> {
    let root = app.known(&root).map_err(|reason| NugetError::Failed { reason, details: String::new() })?;
    nuget::describe_feeds(&nuget::prepare(&root, &project)?)
}
