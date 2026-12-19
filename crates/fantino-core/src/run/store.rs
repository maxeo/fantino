//! Configurazioni dell'utente e configurazione scelta, per ogni progetto nella cartella dei dati di Fantino, fuori dal
//! repository (REQ-322, REQ-350).
use super::Config;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Percorso con cui è aperto il progetto, per chi legge il file.
    pub project: PathBuf,
    pub selected: Option<String>,
    pub mine: Vec<Config>,
}

/// Numero che non cambia tra un avvio e l'altro, per i nomi dei file e delle cartelle.
pub fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// File delle configurazioni del progetto aperto con il percorso `project`.
pub fn file(data: &Path, project: &Path) -> PathBuf {
    data.join("avvio").join(format!("{:016x}.json", hash(&project.to_string_lossy())))
}

/// Un file che manca o non si legge vale come vuoto.
pub fn read(data: &Path, project: &Path) -> Saved {
    let text = std::fs::read_to_string(file(data, project)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Scrive in un file a parte e poi lo mette al posto di quello di prima, così non resta mai a metà.
pub fn write(data: &Path, project: &Path, saved: &Saved) -> Result<(), String> {
    let path = file(data, project);
    let fail = |e: std::io::Error| format!("Impossibile salvare le configurazioni: {}", crate::document::message(&e));
    std::fs::create_dir_all(path.parent().unwrap_or(data)).map_err(fail)?;
    let saved = Saved { project: project.to_path_buf(), ..saved.clone() };
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, serde_json::to_vec_pretty(&saved).unwrap_or_default()).map_err(fail)?;
    std::fs::rename(&temp, &path).map_err(fail)
}
