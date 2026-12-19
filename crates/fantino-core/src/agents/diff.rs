//! Testi del confronto chiesto da un agente (REQ-389, REQ-390): ultimo commit, una versione o una proposta.
use crate::blame::{self, State};
use crate::git::{self, Change, Kind};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Plan {
    /// Confronto con l'ultimo commit, come dalla vista Modifiche (REQ-164).
    Head { change: Change },
    /// Testo del file nella versione chiesta; `None` se lì il file non c'è.
    Version { text: Option<String> },
    /// Testo su disco, a sinistra della proposta; `None` per un file nuovo.
    Proposal { text: Option<String> },
}

/// Confronto con l'ultimo commit: per un file non in Git il motivo di REQ-269.
pub fn head(root: &Path, rel: &str) -> Result<Plan, String> {
    match blame::state(root, rel) {
        State::Ready => {}
        State::Untracked => return Err(format!("{rel}: file non in Git")),
        State::NotRepo => return Err(format!("{rel}: il progetto non è in Git")),
        State::Missing => return Err("Git non è installato".into()),
    }
    let found = git::status(root).map_err(String::from)?.changes.into_iter().find(|c| c.path == rel);
    let change = found.unwrap_or_else(|| {
        let text = super::read::check_text(&root.join(rel)).is_ok();
        Change { path: rel.into(), old_path: None, kind: Kind::Modified, added: text.then_some(0), removed: text.then_some(0), prepared: false, stamp: git::stamp(&root.join(rel)) }
    });
    Ok(Plan::Head { change })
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
    if listed.is_empty() {
        return Ok(Plan::Version { text: None });
    }
    git::text_at(root, &hash, rel).map(|t| Plan::Version { text: Some(t) }).map_err(|e| format!("{rel}: {e}"))
}

/// Testo su disco da mettere a sinistra della proposta (REQ-390).
pub fn proposal(root: &Path, rel: &str) -> Result<Plan, String> {
    match crate::files::read_text(root, rel) {
        Ok(t) => Ok(Plan::Proposal { text: Some(t) }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Plan::Proposal { text: None }),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => Err(format!("{rel} non si può aprire come testo: file binario")),
        Err(e) => Err(format!("{rel}: {}", crate::document::message(&e))),
    }
}
