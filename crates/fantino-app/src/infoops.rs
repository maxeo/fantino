//! Comandi delle schede dei file che non si mostrano come testo (REQ-103, REQ-165, REQ-189).
use crate::App;
use fantino_core::{document, files, info::{self, Info}};
use std::path::PathBuf;
use tauri::State;

/// Informazioni sul file su disco o, con `rev`, sulla sua versione in un commit.
#[tauri::command(async)]
pub fn file_info(app: State<App>, root: PathBuf, path: &str, rev: Option<String>) -> Result<Info, String> {
    info::of(&app.known(&root)?, path, rev.as_deref())
}

/// Immagine del file, o icona del programma, come byte; vuota se non ce n'è.
#[tauri::command(async)]
pub fn file_picture(app: State<App>, root: PathBuf, path: &str, rev: Option<String>) -> Result<tauri::ipc::Response, String> {
    Ok(tauri::ipc::Response::new(info::picture_of(&app.known(&root)?, path, rev.as_deref())?.unwrap_or_default()))
}

/// Al posto della versione del testo, per accorgersi che un file binario è cambiato su disco.
#[tauri::command(async)]
pub fn file_stamp(app: State<App>, root: PathBuf, path: &str) -> Result<Option<String>, String> {
    info::stamp(&app.known(&root)?, path)
}

#[tauri::command(async)]
pub fn open_with_default(app: State<App>, root: PathBuf, path: &str) -> Result<(), String> {
    let target = files::resolve(&app.known(&root)?, path).map_err(|e| document::message(&e))?;
    crate::browser::open_file(&target)
}
