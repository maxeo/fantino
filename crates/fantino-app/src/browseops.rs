//! Comandi della finestra «Apri» (REQ-16, REQ-17).
use fantino_core::browse::{self, Around, Item, Place, Target};
use std::path::PathBuf;

/// Posti dell'utente e dischi, per l'albero a sinistra.
#[tauri::command(async)]
pub fn browse_places() -> Vec<Place> {
    let home = dirs::home_dir();
    let name = home.as_ref().and_then(|h| h.file_name()).map_or_else(|| "Cartella personale".into(), |n| n.to_string_lossy().into_owned());
    let mut out = browse::places([
        ("Scrivania".into(), dirs::desktop_dir()),
        ("Documenti".into(), dirs::document_dir()),
        ("Download".into(), dirs::download_dir()),
        ("Immagini".into(), dirs::picture_dir()),
        (name, home),
    ]);
    out.extend(browse::disks());
    out
}

#[tauri::command(async)]
pub fn browse_list(dir: PathBuf) -> Result<Vec<Item>, String> {
    browse::list(&dir)
}

#[tauri::command(async)]
pub fn browse_solutions(dir: PathBuf, names: Vec<String>) -> Vec<String> {
    browse::with_solution(&dir, names)
}

/// Senza testo vale la cartella personale.
#[tauri::command(async)]
pub fn browse_target(text: &str) -> Result<Target, String> {
    if text.is_empty() && let Some(dir) = dirs::home_dir() {
        return Ok(Target { dir, name: None });
    }
    browse::target(text)
}

#[tauri::command(async)]
pub fn browse_around(dir: PathBuf) -> Around {
    browse::around(&dir, browse::LIMIT)
}
