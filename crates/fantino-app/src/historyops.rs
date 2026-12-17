//! Comandi del pannello Git (REQ-260 - REQ-272). La finestra dà un numero a ogni elenco e lo chiude quando non serve più.
use crate::App;
use fantino_core::{
    history::{self, Details, History, Lines, Progress, Query, Row},
    process::Env,
};
use std::{collections::HashMap, path::PathBuf, sync::Mutex};
use tauri::{State, ipc::Channel};

#[derive(Default)]
pub struct Histories(Mutex<HashMap<u32, History>>);

/// Avvia la lettura dell'elenco `id`; `progress` riceve quanti commit si possono già mostrare.
#[tauri::command(async)]
pub fn history_open(app: State<App>, lists: State<Histories>, id: u32, root: PathBuf, query: Query, progress: Channel<Progress>) -> Result<(), String> {
    let h = History::start(&Env::new(), &app.known(&root)?, query, move |p| {
        let _ = progress.send(p);
    });
    lists.0.lock().unwrap().insert(id, h);
    Ok(())
}

#[tauri::command(async)]
pub fn history_close(lists: State<Histories>, id: u32) {
    let closed = lists.0.lock().unwrap().remove(&id);
    drop(closed);
}

#[tauri::command(async)]
pub fn history_rows(lists: State<Histories>, id: u32, from: usize, to: usize) -> Vec<Row> {
    lists.0.lock().unwrap().get(&id).map(|h| h.rows(from..to)).unwrap_or_default()
}

/// Posizioni dei commit nell'elenco, se ci sono.
#[tauri::command(async)]
pub fn history_find(lists: State<Histories>, id: u32, hashes: Vec<String>) -> Vec<Option<usize>> {
    let lists = lists.0.lock().unwrap();
    hashes.iter().map(|h| lists.get(&id).filter(|_| !h.is_empty()).and_then(|l| l.find(h))).collect()
}

#[tauri::command(async)]
pub fn history_details(app: State<App>, root: PathBuf, hash: &str) -> Result<Details, String> {
    history::details(&Env::new(), &app.known(&root)?, hash)
}

#[tauri::command(async)]
pub fn history_stamp(app: State<App>, root: PathBuf) -> Result<String, String> {
    Ok(history::stamp(&Env::new(), &app.known(&root)?))
}

/// Se il file o la cartella è nell'ultimo commit (REQ-269).
#[tauri::command(async)]
pub fn history_known(app: State<App>, root: PathBuf, path: &str) -> Result<bool, String> {
    Ok(history::committed(&Env::new(), &app.known(&root)?, path))
}

/// Righe dell'ultimo commit che corrispondono alla selezione nel file `path`, là chiamato `old` (REQ-425).
#[tauri::command(async)]
pub fn history_lines(app: State<App>, root: PathBuf, old: &str, path: &str, from: usize, to: usize) -> Result<Option<Lines>, String> {
    history::lines(&Env::new(), &app.known(&root)?, old, path, from, to)
}
