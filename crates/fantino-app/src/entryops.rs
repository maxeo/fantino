//! Comandi per creare, rinominare, spostare ed eliminare file e cartelle dall'albero (REQ-273 - REQ-296).
use crate::App;
use fantino_core::{
    document::message,
    entries::{self, Done, EntryError, Move},
    process::Env,
};
use std::path::{Path, PathBuf};
use tauri::State;

fn known(app: &App, root: &Path) -> Result<PathBuf, EntryError> {
    app.known(root).map_err(|message| EntryError::Failed { message, left: vec![] })
}

/// `locked`: file delle schede con testo non salvato.
#[tauri::command(async)]
pub fn entry_create(app: State<App>, root: PathBuf, path: &str, folder: bool, locked: Vec<String>) -> Result<Done, EntryError> {
    entries::create(&known(&app, &root)?, path, folder, &locked)
}

/// `open`: file delle schede aperte, che seguono il loro file.
#[tauri::command(async)]
pub fn entry_relocate(app: State<App>, root: PathBuf, moves: Vec<Move>, open: Vec<String>, locked: Vec<String>) -> Result<Done, EntryError> {
    entries::relocate(&Env::new(), &known(&app, &root)?, &moves, &open, &locked)
}

/// Numero di file dentro una cartella, a qualsiasi livello.
#[tauri::command(async)]
pub fn entry_count(app: State<App>, root: PathBuf, path: &str) -> Result<usize, String> {
    entries::inside(&app.known(&root)?, path).map(|f| f.len()).map_err(|e| message(&e))
}

#[tauri::command(async)]
pub fn entry_remove(app: State<App>, root: PathBuf, paths: Vec<String>, permanent: bool, locked: Vec<String>, folder_count: Option<usize>) -> Result<Done, EntryError> {
    entries::remove(&known(&app, &root)?, &paths, permanent, &locked, folder_count)
}
