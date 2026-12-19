//! Comandi degli agenti arrivati dal canale locale: l'interfaccia li esegue uno alla volta, nell'ordine di arrivo
//! (REQ-380), e usa qui le parti che stanno nel core: progetto di un percorso, lettura, ricerca, percorso, confronto.
use crate::App;
use fantino_core::{
    agents::{
        args::{Search, Tour},
        diff::{self, Plan},
        find::{self, Found},
        place::{self, owner},
        read::{self, Lines},
        tour::{self, Planned},
        wire::{Reply, Request},
    },
    recent::Recent,
};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, atomic::{AtomicU64, Ordering}, mpsc::Sender},
};
use tauri::{AppHandle, State};

#[derive(Clone, Serialize)]
pub struct Pending {
    id: u64,
    comando: String,
    argomenti: Value,
}

#[derive(Default)]
pub struct Agents {
    next: AtomicU64,
    queue: Mutex<Vec<Pending>>,
    waiting: Mutex<HashMap<u64, Sender<Reply>>>,
}

impl Agents {
    pub fn push(&self, r: Request, reply: Sender<Reply>) {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        self.waiting.lock().unwrap().insert(id, reply);
        self.queue.lock().unwrap().push(Pending { id, comando: r.comando, argomenti: r.argomenti });
    }
}

/// Comandi arrivati e non ancora presi dall'interfaccia.
#[tauri::command]
pub fn agent_take(agents: State<Agents>) -> Vec<Pending> {
    std::mem::take(&mut *agents.queue.lock().unwrap())
}

#[tauri::command]
pub fn agent_answer(agents: State<Agents>, id: u64, reply: Reply) {
    if let Some(tx) = agents.waiting.lock().unwrap().remove(&id) {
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
}

/// Progetto che contiene il percorso, con il percorso dentro il progetto.
#[tauri::command(async)]
pub fn agent_locate(app: State<App>, path: PathBuf, open: Vec<PathBuf>) -> Result<Located, String> {
    let all = projects(&app, &open);
    let (project, path) = owner(&all, &path).map(|(p, rel)| (p.clone(), rel)).ok_or_else(|| place::outside(&path))?;
    Ok(Located { project, path })
}

/// Il file esiste e si apre come testo (REQ-387).
#[tauri::command(async)]
pub fn agent_check(path: PathBuf) -> Result<(), String> {
    read::check_text(&path)
}

/// Righe di un testo di una scheda, o del file su disco se `text` manca (REQ-393).
#[tauri::command(async)]
pub fn agent_read(path: PathBuf, da: Option<u32>, a: Option<u32>, text: Option<String>) -> Result<Lines, String> {
    match text {
        Some(t) => read::slice(&t, da, a),
        None => read::from_disk(&path, da, a),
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
    let all = projects(&app, &open);
    let project = owner(&all, &dir).map(|(p, _)| p.clone()).ok_or_else(|| place::outside(&dir))?;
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
    match (rif, proposal) {
        (_, true) => diff::proposal(&root, &path),
        (Some(r), _) => diff::version(&root, &path, &r),
        (None, _) => diff::head(&root, &path),
    }
}
