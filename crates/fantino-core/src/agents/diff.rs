//! Testi del confronto chiesto da un agente (REQ-389, REQ-390): ultimo commit, una versione o una proposta. Il testo su
//! disco si legge qui, dal file aperto dentro il progetto, e il confronto è in sola lettura.
use crate::blame::{self, State};
use crate::git::{self, Kind};
use serde::Serialize;
use std::path::Path;

/// Testi da confrontare: `before` è la versione in Git, `disk` il file su disco; `None` dove il file non c'è.
#[derive(Debug, PartialEq, Serialize)]
pub struct Plan {
    pub before: Option<String>,
    pub disk: Option<String>,
}

/// Testo su disco, letto solo dentro il progetto.
fn disk(root: &Path, rel: &str) -> Result<Option<String>, String> {
    let path = crate::files::resolve(root, rel).map_err(|e| crate::document::message(&e))?;
    super::read::whole(root, &path)
}

/// Confronto con l'ultimo commit: per un file non in Git il motivo di REQ-269.
pub fn head(root: &Path, rel: &str) -> Result<Plan, String> {
    match blame::state(root, rel) {
        State::Ready => {}
        State::Untracked => return Err(format!("{rel}: file non in Git")),
        State::NotRepo => return Err(format!("{rel}: il progetto non è in Git")),
        State::Missing => return Err("Git non è installato".into()),
    }
    // Un file rinominato e non ancora committato si confronta con il nome di prima.
    let change = git::status(root).map_err(String::from)?.changes.into_iter().find(|c| c.path == rel);
    let source = match &change {
        Some(c) if c.kind == Kind::Added => None,
        Some(c) => Some(c.old_path.clone().unwrap_or_else(|| rel.into())),
        None => Some(rel.into()),
    };
    let before = source.map(|s| git::committed_text(root, &s).map_err(|e| format!("{rel}: {e}"))).transpose()?;
    Ok(Plan { before, disk: disk(root, rel)? })
}

/// Testo del file nella versione `rif`, commit o branch (REQ-389).
pub fn version(root: &Path, rel: &str, rif: &str) -> Result<Plan, String> {
    let missing = || format!("Versione {rif} non trovata");
    // Un riferimento che comincia con «-» sarebbe un'opzione di Git.
    if rif.is_empty() || rif.starts_with('-') {
        return Err(missing());
    }
    let out = git::git(root, &["rev-parse", "--verify", "--quiet", &format!("{rif}^{{commit}}")]).map_err(|_| missing())?;
    let hash = String::from_utf8_lossy(&out).trim().to_string();
    if hash.is_empty() {
        return Err(missing());
    }
    let listed = git::git(root, &["--literal-pathspecs", "ls-tree", "-z", &hash, "--", rel]).map_err(String::from)?;
    let before = if listed.is_empty() { None } else { Some(git::text_at(root, &hash, rel).map_err(|e| format!("{rel}: {e}"))?) };
    Ok(Plan { before, disk: disk(root, rel)? })
}

/// Testo su disco da mettere a sinistra della proposta (REQ-390); `None` per un file nuovo.
pub fn proposal(root: &Path, rel: &str) -> Result<Plan, String> {
    Ok(Plan { before: None, disk: disk(root, rel)? })
}
