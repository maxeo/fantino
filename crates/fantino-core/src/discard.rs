//! Scarto delle modifiche di un file (REQ-223 - REQ-227): torna com'era nell'ultimo commit, per contenuto, nome e
//! presenza; un file nuovo va nel Cestino. Se qualcosa non riesce il file resta com'era.
use crate::{
    commit::first_line,
    document::move_new,
    git::{Change, Kind, stamp},
    process::Env,
    pull::{Git, PullError},
    repo,
    trash::{self, TrashError},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

/// File da scartare, com'era nell'elenco quando è comparsa la conferma.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Seen {
    #[serde(flatten)]
    pub change: Change,
    head: String,
    entries: String,
    content: String,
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

/// Controlla anche le cartelle: Git può mostrare come eliminato un file sotto una cartella
/// sostituita da un collegamento. Non si deve mai scrivere nella sua destinazione.
fn checked(root: &Path, rel: &str) -> Result<std::path::PathBuf, DiscardError> {
    let path = crate::files::resolve(root, rel).map_err(|e| io(&e))?;
    for p in path.ancestors().take_while(|p| *p != root) {
        match fs::symlink_metadata(p) {
            Ok(m) => {
                #[cfg(windows)]
                let link = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0;
                #[cfg(not(windows))]
                let link = m.is_symlink();
                if link && (p != path || !m.is_symlink()) {
                    return Err(failed("il percorso attraversa un collegamento"));
                }
                if p == path && !m.is_file() && !m.is_symlink() {
                    return Err(failed("non è un file"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(io(&e)),
        }
    }
    Ok(path)
}

fn content(path: &Path) -> Result<String, DiscardError> {
    use std::{hash::{DefaultHasher, Hash, Hasher}, io::Read};
    let mut h = DefaultHasher::new();
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok("-".into()),
        Err(e) => return Err(io(&e)),
        Ok(m) if m.is_symlink() => fs::read_link(path).map_err(|e| io(&e))?.hash(&mut h),
        Ok(m) if m.is_file() => {
            #[cfg(unix)]
            std::os::unix::fs::MetadataExt::mode(&m).hash(&mut h);
            let mut f = fs::File::open(path).map_err(|e| io(&e))?;
            let mut buf = [0; 32768];
            loop {
                let n = f.read(&mut buf).map_err(|e| io(&e))?;
                if n == 0 { break; }
                h.write(&buf[..n]);
            }
        }
        Ok(_) => return Err(failed("non è un file")),
    }
    Ok(h.finish().to_string())
}

fn head(g: &Git) -> Result<String, DiscardError> {
    let out = run(g, &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-uno", "-z", "--", ".git"])?;
    Ok(out.split('\0').filter(|l| l.starts_with("# branch.oid ") || l.starts_with("# branch.head ")).collect::<Vec<_>>().join("\n"))
}

fn entries(g: &Git, name: &str, old: &str) -> Result<String, DiscardError> {
    let rows = run(g, &["--literal-pathspecs", "ls-files", "-tsz", "--", name, old])?;
    for row in rows.split_terminator('\0') {
        let (mode, path) = row.split_once('\t').ok_or(DiscardError::Changed)?;
        if mode.starts_with("S ") || mode.contains(" 160000 ") || (path != name && path != old) {
            return Err(failed("il percorso è escluso dal checkout o contiene un altro repository o una cartella"));
        }
    }
    Ok(rows)
}

/// La conferma si riferisce anche al branch, al commit e alle versioni nell'indice, non solo alla data del file.
pub fn plan(root: &Path, path: &str) -> Result<Seen, DiscardError> {
    let place = repo::locate(root).ok_or_else(|| failed("Il progetto non è sotto Git"))?;
    let g = Git { top: &place.top, env: &Vec::new() };
    let prefix = place.prefix(root);
    let name = format!("{prefix}{path}");
    let file = checked(&place.top, &name)?;
    let head = head(&g)?;
    let content = content(&file)?;
    let mut c = crate::git::status_for(root, Some(path)).map_err(|e| failed(String::from(e)))?.changes.into_iter()
        .find(|c| c.path == path).ok_or(DiscardError::Changed)?;
    if c.kind == Kind::Deleted && content != "-" { return Err(DiscardError::Changed); }
    let old = format!("{prefix}{}", c.old_path.as_deref().unwrap_or(path));
    checked(&place.top, &old)?;
    let entries = entries(&g, &name, &old)?;
    // Dopo git rm --cached il file sembra nuovo, ma scartando si ripristina quello del commit.
    if c.kind == Kind::Added && !head.contains("# branch.oid (initial)")
        && !run(&g, &["--literal-pathspecs", "ls-tree", "-z", "HEAD", "--", &name])?.is_empty() {
        c.kind = Kind::Modified;
        c.added = None;
        c.removed = None;
        c.prepared = true;
    }
    Ok(Seen { change: c, head, entries, content })
}

/// L'indice reale cambia una volta sola, anche per una rinomina. Il lock resta nostro
/// dalla verifica delle voci preparate fino alla pubblicazione dell'indice.
pub fn discard(env: &Env, root: &Path, seen: &Seen, permanent: bool) -> Result<(), DiscardError> {
    let place = repo::locate(root).ok_or_else(|| failed("Il progetto non è sotto Git"))?;
    let lock = crate::document::writes(&place.top);
    let _writing = lock.write().unwrap();
    let index = place.git_dir.join("index");
    let pending = place.git_dir.join("index.lock");
    match fs::File::create_new(&pending) {
        Ok(_) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(DiscardError::Locked),
        Err(e) => return Err(io(&e)),
    }
    let result = (|| {
        let g = Git { top: &place.top, env };
        let c = &seen.change;
        let prefix = place.prefix(root);
        let name = format!("{prefix}{}", c.path);
        let old = format!("{prefix}{}", c.old_path.as_deref().unwrap_or(&c.path));
        let path = checked(&place.top, &name)?;
        let back = checked(&place.top, &old)?;
        let verify = || {
            if let Some(name) = repo::operation(&place.git_dir) {
                return Err(DiscardError::Operation { name: name.into() });
            }
            if stamp(&path) != c.stamp || content(&path)? != seen.content {
                return Err(DiscardError::Changed);
            }
            if head(&g)? != seen.head {
                return Err(failed("un altro programma ha cambiato il branch o il commit"));
            }
            Ok(())
        };
        verify()?;
        if entries(&g, &name, &old)? != seen.entries {
            return Err(failed("un altro programma ha cambiato la versione preparata"));
        }
        // Il piano arriva dalla WebView: anche tipo e vecchio nome devono corrispondere a Git.
        if &plan(root, &c.path)? != seen { return Err(DiscardError::Changed); }
        let mut extra = env.clone();
        extra.push(("GIT_INDEX_FILE".into(), pending.clone().into_os_string()));
        let tmp = Git { top: &place.top, env: &extra };
        let publish = || fs::rename(&pending, &index).map_err(|e| io(&e));
        if c.kind == Kind::Added && seen.entries.is_empty() {
            verify()?;
            return added(&path, permanent, seen, || fs::remove_file(&pending).map_err(|e| io(&e)));
        }
        if index.try_exists().map_err(|e| io(&e))? {
            fs::copy(&index, &pending).map_err(|e| io(&e))?;
        } else {
            run(&tmp, &["read-tree", "--empty"])?;
        }
        if c.kind == Kind::Added || c.kind == Kind::Renamed {
            run(&tmp, &["update-index", "--force-remove", "--", &name])?;
        }
        if c.kind == Kind::Added {
            verify()?;
            return added(&path, permanent, seen, publish);
        }
        let tree = run(&g, &["--literal-pathspecs", "ls-tree", "-z", "HEAD", "--", &old])?;
        let (entry, rel) = tree.split_once('\t').ok_or(DiscardError::Changed)?;
        if rel.strip_suffix('\0') != Some(&old) || !entry.contains(" blob ") {
            return Err(failed("nell'ultimo commit il percorso non è un file"));
        }
        let (mode, id) = entry.split_once(" blob ").ok_or(DiscardError::Changed)?;
        run(&tmp, &["update-index", "--add", "--cacheinfo", mode, id, &old])?;
        // Git applica filtri, permessi e fine riga in una cartella vuota. Nessun checkout sul file dell'utente.
        let dir = crate::commit::temporary(&place.top).map_err(|e| io(&e))?;
        let result = (|| {
            let prefix = format!("--prefix={}/", dir.file_name().unwrap().to_string_lossy());
            run(&tmp, &["checkout-index", &prefix, "--", &old])?;
            let ready = dir.join(&old);
            let expected = content(&ready)?;
            if expected == "-" { return Err(failed("Git non ha ripristinato il file")); }
            checked(&place.top, &name)?;
            checked(&place.top, &old)?;
            verify()?;
            replace(&path, seen, || {
                if fs::symlink_metadata(&back).is_ok() { return Err(failed(format!("esiste già {old}"))); }
                fs::create_dir_all(back.parent().unwrap()).map_err(|e| io(&e))?;
                move_new(&ready, &back).map_err(|e| io(&e))?;
                publish().inspect_err(|_| {
                    if content(&back).ok().as_ref() == Some(&expected) { let _ = fs::remove_file(&back); }
                })
            })
        })();
        let _ = fs::remove_dir_all(dir);
        result
    })();
    if result.is_err() { let _ = fs::remove_file(&pending); }
    result
}

fn added(path: &Path, permanent: bool, seen: &Seen, publish: impl FnOnce() -> Result<(), DiscardError>) -> Result<(), DiscardError> {
    if permanent {
        return replace(path, seen, publish);
    }
    trash::trash(path).map_err(|e| match e {
        TrashError::Unavailable => DiscardError::NoTrash,
        TrashError::Failed(m) => failed(m),
    })?;
    publish().map_err(|_| failed("file nel Cestino, impossibile aggiornare l'indice Git"))
}

fn replace(path: &Path, seen: &Seen, work: impl FnOnce() -> Result<(), DiscardError>) -> Result<(), DiscardError> {
    if seen.change.stamp == "-" { return work(); }
    let aside = crate::document::temp_path(path);
    move_new(path, &aside).map_err(|e| io(&e))?;
    let result = (|| {
        if stamp(&aside) != seen.change.stamp || content(&aside)? != seen.content { return Err(DiscardError::Changed); }
        work()
    })();
    if let Err(e) = result {
        if move_new(&aside, path).is_err() { return Err(failed(format!("la versione di prima è in {}", aside.display()))); }
        return Err(e);
    }
    // Su Linux un altro programma può ancora scrivere tramite un descrittore aperto prima dello spostamento.
    if stamp(&aside) != seen.change.stamp || content(&aside).as_ref() != Ok(&seen.content) {
        return Err(failed(format!("file cambiato durante lo scarto - versione conservata in {}", aside.display())));
    }
    if fs::remove_file(&aside).is_err() {
        #[cfg(windows)]
        if let Ok(m) = fs::symlink_metadata(&aside) {
            if m.is_file() {
                let mut p = m.permissions();
                p.set_readonly(false);
                let _ = fs::set_permissions(&aside, p).and_then(|()| fs::remove_file(&aside));
            }
        }
        if fs::symlink_metadata(&aside).is_ok() { return Err(failed(format!("la versione di prima è in {}", aside.display()))); }
    }
    Ok(())
}

fn run(g: &Git, args: &[&str]) -> Result<String, DiscardError> {
    let o = g.run(args, None)?;
    if o.ok { return String::from_utf8(o.stdout).map_err(|_| failed("percorso non valido")); }
    let details = o.text();
    if details.contains("index.lock") { return Err(DiscardError::Locked); }
    Err(DiscardError::Failed { message: first_line(&details), details })
}

#[cfg(test)]
#[path = "discard_tests.rs"]
mod tests;
