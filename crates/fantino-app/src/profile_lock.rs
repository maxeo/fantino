//! Riaprendo Fantino appena chiuso, il browser WebView2 della chiusura può essere ancora in uscita, e con il PC carico
//! lo resta per secondi. Una WebView nuova sulla stessa cartella dei dati si aggancia a quel browser: l'avvio tarda di
//! decine di secondi o la pagina non arriva mai. Prima di crearla si aspetta che esca, al massimo `PATIENCE`.
use std::{
    fs::OpenOptions,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(10);
const SHARING_VIOLATION: i32 = 32;

/// `default`: la cartella dei dati di WebView2 che Tauri usa se WEBVIEW2_USER_DATA_FOLDER non ne indica un'altra.
pub fn wait_released(default: &Path) {
    let folder = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").map(PathBuf::from).unwrap_or_else(|| default.to_path_buf());
    let lock = folder.join("EBWebView").join("lockfile");
    let end = Instant::now() + PATIENCE;
    while in_use(&lock) && Instant::now() < end {
        thread::sleep(Duration::from_millis(50));
    }
}

/// Il browser WebView2 tiene il file aperto senza condividerlo in scrittura e lo cancella uscendo.
fn in_use(lock: &Path) -> bool {
    matches!(OpenOptions::new().write(true).open(lock), Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION))
}
