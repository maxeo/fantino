//! Scarto delle modifiche di un file (REQ-223 - REQ-227): torna com'era nell'ultimo commit, per contenuto, nome e
//! presenza; un file nuovo va nel Cestino. Se qualcosa non riesce il file resta com'era.
use crate::{
    commit::first_line,
    git::{Kind, stamp},
    process::Env,
    pull::{Git, PullError},
    repo,
    trash::{self, TrashError},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// File da scartare, com'era nell'elenco quando è comparsa la conferma.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: Kind,
    pub stamp: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DiscardError {
    /// REQ-226: il file è cambiato su disco dopo la conferma.
    Changed,
    /// REQ-285: il Cestino non c'è; il file si può solo eliminare per sempre.
    NoTrash,
    /// REQ-197.
    Locked,
    /// REQ-198.
    Operation { name: String },
    Failed { message: String, details: String },
}

fn failed(message: impl Into<String>) -> DiscardError {
    DiscardError::Failed { message: message.into(), details: String::new() }
}

fn io(e: &std::io::Error) -> DiscardError {
    failed(crate::document::message(e))
}

impl From<PullError> for DiscardError {
    fn from(e: PullError) -> Self {
        match e {
            PullError::Failed { message, details } => DiscardError::Failed { message, details },
            other => failed(format!("{other:?}")),
        }
    }
}

/// `permanent`: un file nuovo si elimina per sempre, quando il Cestino non c'è e l'utente l'ha confermato.
pub fn discard(env: &Env, root: &Path, seen: &Seen, permanent: bool) -> Result<(), DiscardError> {
    let place = repo::locate(root).ok_or_else(|| failed("Il progetto non è sotto Git"))?;
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(DiscardError::Operation { name: name.into() });
    }
    if place.git_dir.join("index.lock").exists() {
        return Err(DiscardError::Locked);
    }
    // I salvataggi automatici aspettano e poi ricontrollano la versione del file.
    let lock = crate::document::writes(&place.top);
    let _writing = lock.write().unwrap();
    let path = crate::files::resolve(root, &seen.path).map_err(|e| io(&e))?;
    if stamp(&path) != seen.stamp {
        return Err(DiscardError::Changed);
    }
    if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
        return Err(failed("è una cartella con un altro repository Git"));
    }
    let g = Git { top: &place.top, env };
    let prefix = place.prefix(root);
    let name = format!("{prefix}{}", seen.path);
    match seen.kind {
        Kind::Added => added(&g, &path, &name, permanent),
        Kind::Renamed => {
            let old = seen.old_path.as_deref().ok_or_else(|| failed("manca il vecchio nome"))?;
            let back = crate::files::resolve(root, old).map_err(|e| io(&e))?;
            let old_name = format!("{prefix}{old}");
            replace(&path, &seen.stamp, || {
                // Dopo aver spostato il file, così un nome che cambia solo per le maiuscole risulta libero.
                if fs::symlink_metadata(&back).is_ok() {
                    return Err(failed(format!("esiste già {old}")));
                }
                checkout(&g, &old_name)?;
                unstage(&g, &name).inspect_err(|_| { let _ = fs::remove_file(&back); })
            })
        }
        Kind::Deleted => checkout(&g, &name),
        Kind::Modified | Kind::Conflict => replace(&path, &seen.stamp, || checkout(&g, &name)),
    }
}

fn added(g: &Git, path: &Path, name: &str, permanent: bool) -> Result<(), DiscardError> {
    if permanent {
        fs::remove_file(path).map_err(|e| io(&e))?;
    } else {
        trash::trash(path).map_err(|e| match e {
            TrashError::Unavailable => DiscardError::NoTrash,
            TrashError::Failed(m) => failed(m),
        })?;
    }
    // Tolto da Git ma rimasto su disco: nell'ultimo commit c'è ancora, e torna quello.
    if g.ok(&["cat-file", "-e", &format!("HEAD:{name}")]) { checkout(g, name) } else { unstage(g, name) }
}

/// Mette da parte il file mentre `work` scrive la versione dell'ultimo commit; se non riesce, il file torna al suo
/// posto. Un file aperto da un altro programma che non lo lascia spostare resta dov'è.
fn replace(path: &Path, seen: &str, work: impl FnOnce() -> Result<(), DiscardError>) -> Result<(), DiscardError> {
    let aside = crate::document::temp_path(path);
    let exists = seen != "-";
    if exists {
        fs::rename(path, &aside).map_err(|e| io(&e))?;
    }
    let restore = |e: DiscardError| {
        if exists { put_back(&aside, path, e) } else { e }
    };
    // Il file potrebbe essere stato scritto un attimo prima dello spostamento.
    if exists && stamp(&aside) != seen {
        return Err(restore(DiscardError::Changed));
    }
    work().map_err(restore)?;
    if exists {
        remove(&aside);
    }
    Ok(())
}

fn put_back(aside: &Path, path: &Path, e: DiscardError) -> DiscardError {
    match fs::rename(aside, path) {
        Ok(()) => e,
        Err(_) => failed(format!("la versione di prima è in {}", aside.display())),
    }
}

fn remove(path: &Path) {
    if fs::remove_file(path).is_err() {
        // Su Windows un file in sola lettura si elimina solo dopo aver tolto quel segno.
        #[cfg(windows)]
        if let Ok(m) = fs::metadata(path) {
            let mut p = m.permissions();
            p.set_readonly(false);
            let _ = fs::set_permissions(path, p).and_then(|()| fs::remove_file(path));
        }
    }
}

/// File e indice come nell'ultimo commit, con i filtri, i fine riga e i permessi che Git prevede.
fn checkout(g: &Git, name: &str) -> Result<(), DiscardError> {
    run(g, &["--literal-pathspecs", "checkout", "-q", "HEAD", "--", name])
}

/// Toglie il file dall'indice; se non c'è non succede niente.
fn unstage(g: &Git, name: &str) -> Result<(), DiscardError> {
    run(g, &["update-index", "--force-remove", "--", name])
}

fn run(g: &Git, args: &[&str]) -> Result<(), DiscardError> {
    let o = g.run(args, None)?;
    if o.ok {
        return Ok(());
    }
    let details = o.text();
    if details.contains("index.lock") {
        return Err(DiscardError::Locked);
    }
    Err(DiscardError::Failed { message: first_line(&details), details })
}

#[cfg(test)]
#[path = "discard_tests.rs"]
mod tests;
