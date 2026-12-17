//! Creazione, rinomina, spostamento ed eliminazione di file e cartelle del progetto (REQ-273 - REQ-296). Nessuna
//! operazione sostituisce un elemento esistente, nemmeno se compare un istante prima (REQ-289); se una rinomina di più
//! file si ferma a metà, quelli già rinominati tornano com'erano.
use crate::{
    csproj::{self, Cite, Warning},
    document::{message, version_of, writes},
    files::{relative, resolve},
    process::Env,
    pull::Git,
    repo,
    trash::{self, TrashError},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io, path::{Path, PathBuf}, time::Duration};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Move {
    pub from: String,
    pub to: String,
}

/// Scheda aperta che segue il suo file: il testo è lo stesso, ma la versione dipende anche dal percorso (REQ-288).
#[derive(Debug, PartialEq, Serialize)]
pub struct Followed {
    pub from: String,
    pub to: String,
    /// Versione del file con il vecchio e con il nuovo percorso; vuote se non si può leggere.
    pub before: String,
    pub after: String,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Done {
    pub followed: Vec<Followed>,
    /// File di progetto da aggiornare e non aggiornati (REQ-293).
    pub warnings: Vec<Warning>,
    /// File di progetto in stile SDK che citano ancora il vecchio percorso (REQ-294).
    pub cites: Vec<Cite>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EntryError {
    Exists { name: String },
    /// REQ-285: il Cestino non c'è; `left` sono gli elementi rimasti.
    NoTrash { left: Vec<String> },
    /// `left`: elementi rimasti al loro posto, se altri sono già stati spostati (REQ-290).
    Failed { message: String, left: Vec<String> },
}

fn failed(message: impl Into<String>) -> EntryError {
    EntryError::Failed { message: message.into(), left: vec![] }
}

fn io_failed(e: io::Error) -> EntryError {
    failed(message(&e))
}

pub(crate) fn name_of(rel: &str) -> &str {
    rel.rsplit('/').next().unwrap_or(rel)
}

pub(crate) fn parent_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |p| p.0)
}

/// REQ-278: le stesse regole su Windows e su Linux.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." {
        return Err("Scrivi un nome".into());
    }
    if name.chars().any(|c| c.is_control() || "<>:\"|?*\\/".contains(c)) {
        return Err("Il nome non può contenere < > : \" | ? * \\".into());
    }
    if name.ends_with([' ', '.']) {
        return Err("Il nome non può finire con uno spazio o un punto".into());
    }
    let base = name.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let port = base.strip_prefix("COM").or_else(|| base.strip_prefix("LPT"));
    if ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || port.is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9'])) {
        return Err(format!("{name} è un nome riservato di Windows"));
    }
    Ok(())
}

/// Elemento della cartella con lo stesso nome, senza distinguere maiuscole e minuscole.
fn taken(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    fs::read_dir(path.parent()?).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.to_lowercase() == name)
}

/// Percorso nuovo: devono rispettare le regole solo i nomi che ancora non esistono.
fn target(root: &Path, rel: &str) -> Result<PathBuf, EntryError> {
    let path = resolve(root, rel).map_err(io_failed)?;
    let mut at = root.to_path_buf();
    for part in rel.split('/') {
        at.push(part);
        if fs::symlink_metadata(&at).is_err() {
            check_name(part).map_err(failed)?;
        }
    }
    Ok(path)
}

/// Crea le cartelle mancanti e le aggiunge a `made`, dalla più esterna, per poterle togliere.
fn make_dirs(dir: &Path, made: &mut Vec<PathBuf>) -> Result<(), EntryError> {
    let mut missing: Vec<&Path> = dir.ancestors().take_while(|d| !d.is_dir()).collect();
    missing.reverse();
    for d in missing {
        if let Some(name) = taken(d) {
            return Err(EntryError::Exists { name });
        }
        fs::create_dir(d).map_err(io_failed)?;
        made.push(d.to_path_buf());
    }
    Ok(())
}

/// Toglie le cartelle appena create, se sono ancora vuote.
fn undo(made: &[PathBuf]) {
    for d in made.iter().rev() {
        let _ = fs::remove_dir(d);
    }
}

/// Nuovo file vuoto o nuova cartella; `rel` può avere cartelle intermedie da creare. `locked`: schede con testo non
/// salvato, in cui un file di progetto non si può aggiornare.
pub fn create(root: &Path, rel: &str, folder: bool, locked: &[String]) -> Result<Done, EntryError> {
    let path = target(root, rel)?;
    if let Some(name) = taken(&path) {
        return Err(EntryError::Exists { name });
    }
    let mut made = vec![];
    let done = make_dirs(path.parent().unwrap_or(root), &mut made).and_then(|()| {
        let done = if folder { fs::create_dir(&path) } else { fs::OpenOptions::new().write(true).create_new(true).open(&path).map(|_| ()) };
        done.map_err(|e| if e.kind() == io::ErrorKind::AlreadyExists { EntryError::Exists { name: name_of(rel).into() } } else { io_failed(e) })
    });
    if let Err(e) = done {
        undo(&made);
        return Err(e);
    }
    let mut out = Done::default();
    if !folder {
        (out.warnings, out.cites) = csproj::added(root, rel, locked);
    }
    Ok(out)
}

/// Rinomina o sposta gli elementi. `open`: file delle schede aperte, che seguono il loro file.
pub fn relocate(env: &Env, root: &Path, moves: &[Move], open: &[String], locked: &[String]) -> Result<Done, EntryError> {
    let place = repo::locate(root);
    let mut out = Done::default();
    {
        // Salvataggi automatici e operazioni Git che scrivono i file si aspettano a vicenda.
        let lock = writes(place.as_ref().map_or(root, |p| &p.top));
        let _writing = lock.write().unwrap();
        let pairs = check_moves(root, moves)?;
        let canonical: Vec<_> = open.iter().map(|p| resolve(root, p).and_then(fs::canonicalize).ok()).collect();
        move_all(root, &pairs)?;
        for (path, old) in open.iter().zip(&canonical) {
            let Some(to) = moves.iter().find_map(|m| moved_path(path, m)) else { continue };
            let read = resolve(root, &to).and_then(fs::canonicalize).and_then(|p| fs::read(&p).map(|b| (p, b)));
            let (before, after) = match (old, read) {
                (Some(old), Ok((new, bytes))) => (version_of(old, &bytes), version_of(&new, &bytes)),
                _ => Default::default(),
            };
            out.followed.push(Followed { from: path.clone(), to, before, after });
        }
        if let Some(p) = &place {
            move_in_index(env, p, root, moves);
        }
    }
    (out.warnings, out.cites) = csproj::moved(root, moves, locked);
    Ok(out)
}

type Pair = (PathBuf, PathBuf);

fn check_moves(root: &Path, moves: &[Move]) -> Result<Vec<Pair>, EntryError> {
    let mut targets = HashSet::new();
    moves.iter().map(|m| {
        let from = resolve(root, &m.from).map_err(io_failed)?;
        fs::symlink_metadata(&from).map_err(io_failed)?;
        if m.from.is_empty() || m.to == m.from || m.to.starts_with(&format!("{}/", m.from)) {
            return Err(failed("percorso non valido"));
        }
        let to = target(root, &m.to)?;
        // REQ-280: cambiando solo una maiuscola il nome trovato è quello del file stesso.
        let same = parent_of(&m.from) == parent_of(&m.to) && name_of(&m.from).to_lowercase() == name_of(&m.to).to_lowercase();
        if let Some(name) = taken(&to).filter(|n| !same || n != name_of(&m.from)) {
            return Err(EntryError::Exists { name });
        }
        if !targets.insert(m.to.to_lowercase()) {
            return Err(EntryError::Exists { name: name_of(&m.to).into() });
        }
        Ok((from, to))
    }).collect()
}

/// Tutti o nessuno: se uno non si può spostare, gli altri tornano dov'erano.
fn move_all(root: &Path, pairs: &[Pair]) -> Result<(), EntryError> {
    let mut made = vec![];
    for (i, (from, to)) in pairs.iter().enumerate() {
        if let Err(e) = make_dirs(to.parent().unwrap_or(root), &mut made).and_then(|()| rename(from, to)) {
            let stuck: Vec<String> = pairs[..i].iter().rev().filter(|(a, b)| rename(b, a).is_err()).map(|(_, b)| relative(root, b)).collect();
            undo(&made);
            return Err(match e {
                EntryError::Failed { message, .. } => EntryError::Failed { message, left: stuck },
                e => e,
            });
        }
    }
    Ok(())
}

/// Nuovo percorso di `path` se lo spostamento riguarda lui o una cartella che lo contiene.
pub(crate) fn moved_path(path: &str, m: &Move) -> Option<String> {
    let rest = path.strip_prefix(&m.from)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{rest}", m.to))
}

/// Non sostituisce mai la destinazione. Un altro programma può tenere aperto il file per un attimo: si riprova per poco.
fn rename(from: &Path, to: &Path) -> Result<(), EntryError> {
    let mut attempt = 1;
    loop {
        let Err(e) = rename_new(from, to) else { return Ok(()) };
        if e.kind() == io::ErrorKind::AlreadyExists {
            return Err(EntryError::Exists { name: to.file_name().unwrap_or_default().to_string_lossy().into_owned() });
        }
        let busy = cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33));
        if !busy {
            return Err(io_failed(e));
        }
        if attempt == 12 {
            return Err(failed(match e.raw_os_error() {
                _ if from.is_dir() => "un file della cartella è usato da un altro programma".into(),
                Some(5) => message(&e),
                _ => "il file è usato da un altro programma".into(),
            }));
        }
        attempt += 1;
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(windows)]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    crate::document::publish(from, to)
}

#[cfg(not(windows))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidFilename));
        let (a, b) = (c(from)?, c(to)?);
        // SAFETY: due percorsi terminati da zero e vivi fino al ritorno.
        if unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) } == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        // Alcuni file system non conoscono questa richiesta: resta il controllo subito prima.
        if !matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP)) {
            return Err(e);
        }
    }
    if fs::symlink_metadata(to).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

/// REQ-281: le voci dell'indice cambiano percorso con il loro contenuto, così Git mostra un file rinominato. Se Git è
/// occupato si riprova per poco; l'operazione sui file è comunque già riuscita.
fn move_in_index(env: &Env, place: &repo::Place, root: &Path, moves: &[Move]) {
    let g = Git { top: &place.top, env };
    let prefix = place.prefix(root);
    let mut input = vec![];
    for m in moves {
        let full = Move { from: format!("{prefix}{}", m.from), to: format!("{prefix}{}", m.to) };
        let Ok(list) = g.run(&["--literal-pathspecs", "ls-files", "-s", "-z", "--", &full.from], None) else { return };
        for e in list.stdout.split(|b| *b == 0).filter(|e| !e.is_empty()) {
            let e = String::from_utf8_lossy(e);
            let Some((meta, path)) = e.split_once('\t') else { continue };
            let Some(to) = moved_path(path, &full) else { continue };
            let zeros = "0".repeat(meta.split(' ').nth(1).map_or(40, str::len));
            input.extend(format!("0 {zeros}\t{path}\0{meta}\t{to}\0").into_bytes());
        }
    }
    if input.is_empty() {
        return;
    }
    for _ in 0..20 {
        match g.run(&["update-index", "-z", "--index-info"], Some(&input)) {
            Ok(o) if o.ok => {
                // Date e dimensioni rilette una volta, altrimenti ogni lettura dello stato ricalcolerebbe i contenuti.
                let _ = g.run(&["update-index", "-q", "--refresh"], None);
                return;
            }
            Ok(o) if o.text().contains("index.lock") => std::thread::sleep(Duration::from_millis(100)),
            _ => return,
        }
    }
}

/// File che una cartella contiene, a qualsiasi livello, per la conferma dell'eliminazione (REQ-283).
pub fn inside(root: &Path, rel: &str) -> io::Result<Vec<String>> {
    let mut out = vec![];
    let mut dirs = vec![resolve(root, rel)?];
    while let Some(d) = dirs.pop() {
        for e in fs::read_dir(&d)?.flatten() {
            // I collegamenti non si seguono: nel Cestino va il collegamento.
            if e.file_type().is_ok_and(|t| t.is_dir()) { dirs.push(e.path()) } else { out.push(relative(root, &e.path())) }
        }
    }
    out.sort_unstable();
    Ok(out)
}

/// Sposta nel Cestino o, con `permanent`, elimina per sempre.
pub fn remove(root: &Path, paths: &[String], permanent: bool, locked: &[String]) -> Result<Done, EntryError> {
    let mut gone = vec![];
    let mut error = None;
    for (i, rel) in paths.iter().enumerate() {
        match remove_one(root, rel, permanent) {
            Ok(()) => gone.push(rel.clone()),
            Err(e) => {
                error = Some(match e {
                    EntryError::NoTrash { .. } => EntryError::NoTrash { left: paths[i..].to_vec() },
                    EntryError::Failed { message, left } if left.is_empty() && i > 0 => EntryError::Failed { message, left: paths[i..].to_vec() },
                    e => e,
                });
                break;
            }
        }
    }
    let (warnings, cites) = csproj::removed(root, &gone, locked);
    error.map_or(Ok(Done { warnings, cites, ..Done::default() }), Err)
}

fn remove_one(root: &Path, rel: &str, permanent: bool) -> Result<(), EntryError> {
    let path = resolve(root, rel).map_err(io_failed)?;
    if rel.is_empty() {
        return Err(failed("percorso non valido"));
    }
    let dir = fs::symlink_metadata(&path).map_err(io_failed)?.is_dir();
    let files = || if dir { inside(root, rel).unwrap_or_default() } else { vec![] };
    let before = files();
    let done = if permanent {
        if dir { fs::remove_dir_all(&path) } else { fs::remove_file(&path) }.map_err(|e| TrashError::Failed(message(&e)))
    } else {
        trash::trash(&path)
    };
    done.map_err(|e| match e {
        TrashError::Unavailable => EntryError::NoTrash { left: vec![] },
        TrashError::Failed(message) => {
            let now = files();
            EntryError::Failed { message, left: if now.len() < before.len() { now } else { vec![] } }
        }
    })
}

#[cfg(test)]
#[path = "entries_tests.rs"]
mod tests;
