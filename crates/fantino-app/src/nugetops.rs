//! Operazioni NuGet di Fantino (REQ-433 - REQ-435): al massimo una per progetto e mai insieme a una compilazione dello
//! stesso progetto (REQ-434), fuori dal thread dell'interfaccia (REQ-496), con l'avanzamento mandato alla finestra man
//! mano. Un progetto si riconosce dal percorso con cui è aperto, come per la compilazione.
use crate::App;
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
    /// Lettura dei feed in corso (REQ-459): numero della richiesta e interruzione.
    feeds: Option<(u64, Arc<Cancel>)>,
    /// «Annulla» arrivato prima della richiesta con questo numero.
    cancel_asked: Option<u64>,
}

/// Lavoro che scrive nella cartella `obj` di un progetto (REQ-434).
#[derive(Clone, Copy, PartialEq)]
pub enum Work {
    Build,
    Nuget,
}

#[derive(Default)]
pub struct Nugets {
    projects: Mutex<HashMap<PathBuf, Running>>,
    /// Progetti con una compilazione o un'operazione NuGet in corso: una sola per progetto.
    reserved: Mutex<HashMap<PathBuf, Work>>,
}

/// Prenotazione di un progetto, che finisce quando si lascia.
pub struct Reserved<'a> {
    owner: &'a Nugets,
    project: PathBuf,
}

impl Drop for Reserved<'_> {
    fn drop(&mut self) {
        self.owner.reserved.lock().unwrap().remove(&self.project);
    }
}

impl Nugets {
    /// Prenota il progetto aperto con `project` per `work`, se non c'è già una compilazione o un'operazione NuGet
    /// (REQ-433, REQ-434): controllo e prenotazione avvengono insieme, così due richieste non partono entrambe.
    pub fn reserve(&self, project: &Path, work: Work) -> Result<Reserved<'_>, &'static str> {
        let mut all = self.reserved.lock().unwrap();
        match all.get(project) {
            Some(Work::Build) => Err("È in corso una compilazione"),
            Some(Work::Nuget) => Err("È in corso un'operazione NuGet"),
            None => {
                all.insert(project.to_path_buf(), work);
                Ok(Reserved { owner: self, project: project.to_path_buf() })
            }
        }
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
pub fn nuget_run(app: State<App>, nugets: State<Nugets>, project: PathBuf, root: PathBuf, kind: Kind, prerelease: bool, id: u64, steps: Channel<Step>) -> Result<Done, NugetError> {
    let root = app.known(&root).map_err(|reason| NugetError::Failed { reason, details: String::new() })?;
    let _reserved = nugets.reserve(&project, Work::Nuget).map_err(|reason| NugetError::Failed { reason: reason.into(), details: String::new() })?;
    let cancel = Arc::new(Cancel::default());
    {
        let mut all = nugets.projects.lock().unwrap();
        let r = all.entry(project.clone()).or_default();
        r.op = Some((id, cancel.clone()));
        // «Annulla» è arrivato mentre la richiesta era in viaggio.
        if r.cancel_asked == Some(id) {
            r.cancel_asked = None;
            cancel.cancel();
        }
    }
    let started = Instant::now();
    let mut send = |s: Step| { let _ = steps.send(s); };
    let result = nuget::prepare(&root, &project, &cancel).and_then(|ctx| match kind {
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

/// «Annulla» (REQ-435): interrompe l'operazione o la lettura dei feed della richiesta `id` e i processi partiti per
/// essa, anche se la richiesta non è ancora arrivata.
#[tauri::command]
pub fn nuget_cancel(nugets: State<Nugets>, project: PathBuf, id: u64) {
    let mut all = nugets.projects.lock().unwrap();
    let r = all.entry(project).or_default();
    match [&r.op, &r.feeds].into_iter().flatten().find(|(running, _)| *running == id) {
        Some((_, cancel)) => cancel.cancel(),
        None => r.cancel_asked = Some(id),
    }
}

/// Feed della configurazione NuGet del progetto (REQ-459). Non è un'operazione: legge solo la configurazione, e la
/// finestra la interrompe con `nuget_cancel` e il numero `id` quando non le serve più.
#[tauri::command(async)]
pub fn nuget_feeds(app: State<App>, nugets: State<Nugets>, project: PathBuf, root: PathBuf, id: u64) -> Result<Feeds, NugetError> {
    let root = app.known(&root).map_err(|reason| NugetError::Failed { reason, details: String::new() })?;
    let cancel = Arc::new(Cancel::default());
    {
        let mut all = nugets.projects.lock().unwrap();
        let r = all.entry(project.clone()).or_default();
        // Una lettura nuova sostituisce quella di prima, che non serve più.
        if let Some((_, old)) = r.feeds.replace((id, cancel.clone())) {
            old.cancel();
        }
        if r.cancel_asked == Some(id) {
            r.cancel_asked = None;
            cancel.cancel();
        }
    }
    let result = nuget::prepare(&root, &project, &cancel).and_then(|ctx| nuget::describe_feeds(&ctx, &cancel));
    if let Some(r) = nugets.projects.lock().unwrap().get_mut(&project) && r.feeds.as_ref().is_some_and(|(i, _)| *i == id) {
        r.feeds = None;
    }
    if cancel.cancelled() { Err(NugetError::Cancelled) } else { result }
}

/// REQ-434: compilazione e operazione NuGet dello stesso progetto si escludono; da prenotazioni prese insieme da più
/// thread ne riesce una sola.
#[test]
fn one_reservation_per_project() {
    let nugets = Nugets::default();
    let (a, b) = (Path::new("a.slnx"), Path::new("b.slnx"));
    let build = nugets.reserve(a, Work::Build).unwrap();
    assert_eq!(nugets.reserve(a, Work::Nuget).err(), Some("È in corso una compilazione"));
    let other = nugets.reserve(b, Work::Nuget).unwrap();
    assert_eq!(nugets.reserve(b, Work::Build).err(), Some("È in corso un'operazione NuGet"));
    drop((build, other));
    // Tutti provano insieme e chi riesce tiene la prenotazione finché tutti hanno provato.
    let taken = std::sync::atomic::AtomicUsize::new(0);
    let (start, end) = (std::sync::Barrier::new(8), std::sync::Barrier::new(8));
    std::thread::scope(|s| {
        for i in 0..8 {
            let (nugets, taken, start, end) = (&nugets, &taken, &start, &end);
            s.spawn(move || {
                start.wait();
                let r = nugets.reserve(a, if i % 2 == 0 { Work::Build } else { Work::Nuget });
                if r.is_ok() {
                    taken.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                end.wait();
            });
        }
    });
    assert_eq!(taken.into_inner(), 1);
}
