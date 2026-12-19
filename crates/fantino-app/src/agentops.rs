//! Comandi degli agenti arrivati dal canale locale: l'interfaccia li esegue uno alla volta, nell'ordine di arrivo
//! (REQ-380), e usa qui le parti che stanno nel core: progetto di un percorso, lettura, ricerca, percorso, confronto.
use crate::App;
use fantino_core::{
    agents::{
        args::{Search, Tour},
        diff::{self, Plan},
        find::{self, Found},
        confine,
        place::{self, owner},
        queue::Queue,
        read::{self, Lines},
        tour::{self, Planned},
        wire::{Reply, Request},
    },
    recent::Recent,
};
use serde::Serialize;
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc::Sender},
    time::Instant,
};
use tauri::{AppHandle, State};

#[derive(Clone, Serialize)]
pub struct Pending {
    id: u64,
    comando: String,
    argomenti: Value,
    /// Millisecondi prima della scadenza: dopo, l'interfaccia non esegue più il comando.
    scade_tra: u64,
}

/// Comandi in attesa dell'interfaccia, limitati e con scadenza.
#[derive(Default)]
pub struct Agents(Mutex<Queue<(Sender<Reply>, Arc<AtomicBool>)>>);

impl Agents {
    /// Falso se la coda è piena: chi aspetta riceve subito l'errore. `alive` diventa falso se chi aspetta chiude.
    pub fn push(&self, r: Request, reply: Sender<Reply>, until: Instant, alive: Arc<AtomicBool>) -> bool {
        let now = Instant::now();
        let mut q = self.0.lock().unwrap();
        if q.push(r, (reply.clone(), alive), now, until.saturating_duration_since(now)).is_some() {
            return true;
        }
        let _ = reply.send(Reply::failed("Troppi comandi in attesa: riprova tra poco"));
        false
    }
}

/// Comandi arrivati e non ancora presi dall'interfaccia, senza quelli scaduti.
#[tauri::command]
pub fn agent_take(agents: State<Agents>) -> Vec<Pending> {
    let now = Instant::now();
    let taken = agents.0.lock().unwrap().take_alive(now, |(_, alive)| alive.load(Ordering::SeqCst));
    taken
        .into_iter()
        .map(|i| Pending { id: i.id, comando: i.request.comando, argomenti: i.request.argomenti, scade_tra: i.deadline.saturating_duration_since(now).as_millis() as u64 })
        .collect()
}

#[tauri::command]
pub fn agent_answer(agents: State<Agents>, id: u64, reply: Reply) {
    if let Some((tx, _)) = agents.0.lock().unwrap().answer(id) {
        let _ = tx.send(reply);
    }
}

/// I comandi che mostrano qualcosa portano la finestra in primo piano (REQ-387).
#[tauri::command]
pub fn agent_front(handle: AppHandle) {
    crate::instance::raise(&handle);
}

/// Percorso completo di Fantino, per «Collega un agente...» (REQ-386).
#[tauri::command]
pub fn agent_exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "fantino".into())
}

/// Progetti aperti nelle schede e recenti (REQ-377).
fn projects(app: &App, open: &[PathBuf]) -> Vec<Recent> {
    let mut all: Vec<Recent> = open.iter().map(|p| Recent::new(p.clone())).collect();
    all.extend(app.recent.lock().unwrap().iter().cloned());
    all
}

#[derive(Serialize)]
pub struct Located {
    project: Recent,
    /// Percorso nel progetto, con `/`.
    path: String,
    /// Destinazione effettiva, dopo collegamenti e junction.
    real: PathBuf,
}

/// Progetto che contiene il percorso, con il percorso dentro il progetto.
#[tauri::command(async)]
pub fn agent_locate(app: State<App>, path: PathBuf, open: Vec<PathBuf>) -> Result<Located, String> {
    confine::plain(&path)?;
    let all = projects(&app, &open);
    let (project, rel) = owner(&all, &path).map(|(p, rel)| (p.clone(), rel)).ok_or_else(|| place::outside(&path))?;
    // La destinazione effettiva, dopo collegamenti e junction, deve stare nel progetto.
    let real = confine::target(&project.root, &path)?;
    Ok(Located { project, path: rel, real })
}

/// Il file, già trovato nel suo progetto, sta nel progetto, è un file normale e si apre come testo (REQ-387).
#[tauri::command(async)]
pub fn agent_check(app: State<App>, root: PathBuf, path: PathBuf) -> Result<(), String> {
    read::check_text(&app.known(&root)?, &path)
}

/// Righe di un testo di una scheda, o del file su disco del progetto se `text` manca (REQ-393).
#[tauri::command(async)]
pub fn agent_read(app: State<App>, root: PathBuf, path: PathBuf, da: Option<u32>, a: Option<u32>, text: Option<String>) -> Result<Lines, String> {
    match text {
        Some(t) => read::slice(&t, da, a),
        None => read::from_disk(&app.known(&root)?, &path, da, a),
    }
}

#[derive(Serialize)]
pub struct Searched {
    project: Recent,
    found: Found,
    text: String,
}

/// Ricerca nel progetto della cartella indicata (REQ-391).
#[tauri::command(async)]
pub fn agent_search(app: State<App>, args: Search, open: Vec<PathBuf>) -> Result<Searched, String> {
    let dir = PathBuf::from(&args.cartella);
    confine::plain(&dir)?;
    let all = projects(&app, &open);
    let project = owner(&all, &dir).map(|(p, _)| p.clone()).ok_or_else(|| place::outside(&dir))?;
    confine::target(&project.root, &dir)?;
    let found = find::find(&project.root, &args)?;
    Ok(Searched { text: find::text(&found), project, found })
}

/// Tappe controllate di un percorso (REQ-394).
#[tauri::command(async)]
pub fn agent_tour(app: State<App>, args: Tour, open: Vec<PathBuf>) -> Result<Planned, String> {
    tour::plan(&projects(&app, &open), &args)
}

/// Testi del confronto chiesto da un agente (REQ-389, REQ-390).
#[tauri::command(async)]
pub fn agent_diff(app: State<App>, root: PathBuf, path: String, rif: Option<String>, proposal: bool) -> Result<Plan, String> {
    let root = app.known(&root)?;
    confine::target(&root, &fantino_core::files::resolve(&root, &path).map_err(|e| fantino_core::document::message(&e))?)?;
    match (rif, proposal) {
        (_, true) => diff::proposal(&root, &path),
        (Some(r), _) => diff::version(&root, &path, &r),
        (None, _) => diff::head(&root, &path),
    }
}
