//! Pacchetti NuGet dei progetti .NET (fase 4, REQ-430 - REQ-462, REQ-481): pacchetti diretti letti dai file, restore,
//! elenco dei pacchetti e controllo dei feed con i comandi del .NET SDK, come processi legati a Fantino e interrompibili
//! con tutti i loro figli come la compilazione (REQ-435). Fantino non scrive nessun file in questo blocco.
pub mod feeds;
pub mod listing;
pub mod messages;
mod ops;
pub mod refs;

pub use ops::{Context, check, restore};

use crate::{build::{self, BuildError}, process::Cancel};
use feeds::Feeds;
use listing::Listing;
use refs::ProjectPackages;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Estensioni dei file di progetto .NET.
const PROJECTS: [&str; 3] = ["csproj", "fsproj", "vbproj"];
/// SDK minimo per le funzioni NuGet (REQ-431).
const MIN_SDK: (u64, u64, u64) = (8, 0, 200);

/// Perché un'operazione NuGet non è riuscita.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NugetError {
    /// REQ-312.
    NoSdk,
    /// REQ-313: `details` è il testo completo di `dotnet`.
    GlobalJson { version: String, details: String },
    /// SDK più vecchio di 8.0.200 (REQ-431).
    OldSdk { version: String },
    /// Il restore non è riuscito (REQ-458): il motivo e il testo completo di `dotnet` (REQ-441).
    Restore { reason: String, details: String },
    Failed { reason: String, details: String },
    /// «Annulla» (REQ-435).
    Cancelled,
}

impl NugetError {
    fn failed(reason: impl Into<String>) -> Self {
        Self::Failed { reason: reason.into(), details: String::new() }
    }
}

/// Avanzamento di un'operazione, mandato alla finestra man mano.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Step {
    /// Parte dell'operazione in corso, per la barra di stato: «Restore» o «Controllo dei feed» (REQ-433).
    Phase { name: &'static str },
    /// Versioni risolte, transitivi e segni trovati finora (REQ-449); `complete` alla fine del controllo.
    Listing { listing: Listing, complete: bool },
    /// Un feed non risponde o rifiuta l'accesso (REQ-460).
    Problem { problem: messages::Problem },
    /// Messaggio di un gestore delle credenziali, e fine della richiesta (REQ-461).
    Prompt { text: String },
    PromptEnd,
}

/// File dei progetti .NET di un progetto aperto con il percorso `path` nella cartella `root`, relativi a `root` con
/// `/`: quelli della soluzione o, in una cartella, quelli non fuori indice.
pub fn projects(root: &Path, path: &Path) -> Vec<String> {
    let dotnet = |f: &str| PROJECTS.iter().any(|x| f.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case(x)));
    let mut files: Vec<String> = if crate::solution::is_solution(path) {
        crate::solution::load(path).map(|s| s.projects.into_iter().map(|p| p.file).collect()).unwrap_or_default()
    } else {
        crate::files::scan(root).0
    };
    files.retain(|f| dotnet(f) && root.join(f).is_file());
    files.sort_by_key(|f| f.to_lowercase());
    files
}

/// Pacchetti diretti di tutti i progetti .NET, letti dai file (REQ-449).
pub fn installed(root: &Path, path: &Path) -> Vec<ProjectPackages> {
    projects(root, path).iter().map(|f| refs::read(root, f)).collect()
}

/// Numeri di una versione come `8.0.200` o `10.0.100-preview.1`.
fn numbers(version: &str) -> (u64, u64, u64) {
    let mut n = version.split(['.', '-', '+']).map(|p| p.parse().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0))
}

/// `dotnet` e la versione dell'SDK che vale nella cartella `dir`, almeno 8.0.200 (REQ-431).
fn sdk(dir: &Path, cancel: &Cancel) -> Result<(PathBuf, (u64, u64, u64)), NugetError> {
    let exe = build::find_dotnet().ok_or(NugetError::NoSdk)?;
    let version = build::sdk_version_until(&exe, dir, cancel).map_err(|e| match e {
        _ if cancel.cancelled() => NugetError::Cancelled,
        BuildError::NoSdk => NugetError::NoSdk,
        BuildError::GlobalJson { version, details } => NugetError::GlobalJson { version, details },
        BuildError::Failed { message } => NugetError::failed(message),
    })?;
    if numbers(&version) < MIN_SDK {
        return Err(NugetError::OldSdk { version });
    }
    Ok((exe, numbers(&version)))
}

/// Prepara un'operazione nel progetto aperto con `path` nella cartella `root`; `cancel` interrompe la richiesta della
/// versione dell'SDK.
pub fn prepare(root: &Path, path: &Path, cancel: &Cancel) -> Result<Context, NugetError> {
    let files = projects(root, path);
    if files.is_empty() {
        return Err(NugetError::failed("Il progetto non contiene progetti .NET"));
    }
    let solution = crate::solution::is_solution(path) && path.is_file();
    let dir = if solution { path.parent().unwrap_or(root).to_path_buf() } else { root.to_path_buf() };
    let (exe, version) = sdk(&dir, cancel)?;
    // In una cartella senza soluzione si lavora su un progetto .NET alla volta.
    let targets = if solution { vec![path.to_path_buf()] } else { files.iter().map(|f| root.join(f)).collect() };
    Ok(Context { exe, root: root.to_path_buf(), dir, targets, files, no_restore: version >= (10, 0, 100) })
}

/// Restituisce i feed già descritti, per la vista «Feed» (REQ-459); `cancel` interrompe la lettura.
pub fn describe_feeds(ctx: &Context, cancel: &Cancel) -> Result<Feeds, NugetError> {
    ops::list_feeds(ctx, cancel)
}

#[cfg(test)]
#[path = "nuget_tests.rs"]
mod tests;
