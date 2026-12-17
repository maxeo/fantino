//! Commit dei soli file selezionati, come sono su disco (REQ-213), con un indice temporaneo: l'indice di Git, con le
//! versioni preparate da altri programmi per i file non selezionati, cambia solo a commit riuscito e solo per i file
//! del commit; se il commit non riesce resta com'era (REQ-219). Gli hook partono come dalla riga di comando, che per
//! `git commit <file>` usa allo stesso modo un indice temporaneo.
use crate::{
    git::{Kind, stamp},
    process::{self, Env, Output},
    repo::{self, Place},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::Path};

/// File scelto per il commit.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: Kind,
    /// Impronta vista nell'elenco; per un file appena salvato vale la versione scritta da Fantino.
    pub stamp: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Committed {
    /// Codice breve del commit.
    pub hash: String,
    /// File cambiati su disco mentre il commit era in corso (REQ-214).
    pub changed: Vec<String>,
    /// Motivo per cui l'indice di Git non è stato allineato al commit, se succede.
    pub index: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CommitError {
    /// REQ-214: file cambiati su disco dopo l'ultimo aggiornamento dell'elenco.
    Changed { files: Vec<String> },
    /// REQ-218: Git non sa con quale nome firmare; i valori che ha già.
    Identity { name: String, email: String },
    /// REQ-197.
    Locked,
    /// REQ-198.
    Operation { name: String },
    /// REQ-217: un hook ha rifiutato il commit.
    Hook { details: String },
    /// REQ-199: un altro programma ha cambiato branch o commit mentre si preparava il commit.
    Moved,
    Failed { message: String, details: String },
}

fn failed(message: impl Into<String>, out: Option<&Output>) -> CommitError {
    let details = out.map(Output::text).unwrap_or_default();
    let message = message.into();
    let message = if message.is_empty() { first_line(&details) } else { message };
    CommitError::Failed { message, details }
}

/// Prima riga utile del messaggio di Git, senza `fatal:` o `error:`.
pub fn first_line(text: &str) -> String {
    let l = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    l.trim_start_matches("fatal: ").trim_start_matches("error: ").to_string()
}

struct Git<'a> {
    top: &'a Path,
    env: &'a Env,
}

impl Git<'_> {
    fn run(&self, args: &[&str], extra: &[(&str, &Path)], input: Option<&[u8]>) -> Result<Output, CommitError> {
        let mut c = process::command(self.top, self.env);
        c.args(args);
        for (k, v) in extra {
            c.env(k, v);
        }
        process::run(c, input, None, |_| {}).map_err(|e| failed(format!("git non disponibile: {}", crate::document::message(&e)), None))
    }

    fn text(&self, args: &[&str]) -> Option<String> {
        let o = self.run(args, &[], None).ok().filter(|o| o.ok)?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }
}

/// Fa il commit di `picks`, percorsi relativi a `root`, con il messaggio `message`.
pub fn commit(env: &Env, root: &Path, message: &str, picks: &[Pick]) -> Result<Committed, CommitError> {
    commit_on(env, root, message, picks, None)
}

pub fn commit_on(env: &Env, root: &Path, message: &str, picks: &[Pick], branch: Option<&str>) -> Result<Committed, CommitError> {
    let place = repo::locate(root).ok_or_else(|| failed("Il progetto non è sotto Git", None))?;
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(CommitError::Operation { name: name.into() });
    }
    if place.git_dir.join("index.lock").exists() {
        return Err(CommitError::Locked);
    }
    if picks.iter().any(|p| p.kind == Kind::Conflict) {
        return Err(failed("un file selezionato è in conflitto", None));
    }
    let before: Vec<String> = picks.iter().map(|p| stamp(&root.join(&p.path))).collect();
    let changed: Vec<String> = picks.iter().zip(&before).filter(|(p, now)| p.stamp.as_ref().is_some_and(|s| {
        if let Some(version) = s.strip_prefix("version:") {
            crate::document::version(root, &p.path).ok().flatten().as_deref() != Some(version)
        } else { s != *now }
    })).map(|(p, _)| p.path.clone()).collect();
    if !changed.is_empty() {
        return Err(CommitError::Changed { files: changed });
    }
    let g = Git { top: &place.top, env };
    // REQ-218: `git var` fallisce, senza dipendere dalla lingua, se Git non ha nome o email validi.
    if ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"].iter().any(|v| !g.run(&["var", v], &[], None).is_ok_and(|o| o.ok)) {
        let get = |k| g.text(&["config", "--get", k]).unwrap_or_default();
        return Err(CommitError::Identity { name: get("user.name"), email: get("user.email") });
    }
    let head = || (g.text(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]), g.text(&["symbolic-ref", "-q", "HEAD"]));
    let base = head();
    if branch.is_some_and(|b| b != base.1.as_deref().and_then(|r| r.strip_prefix("refs/heads/")).unwrap_or("")) {
        return Err(CommitError::Moved);
    }
    let real = place.git_dir.join("index");
    let prefix = place.prefix(root);
    let selected: HashSet<Vec<u8>> = picks.iter().flat_map(|p| std::iter::once(&p.path).chain(p.old_path.iter()))
        .map(|p| format!("{prefix}{p}").into_bytes()).collect();
    let original = entries(&g, &real, &selected).map_err(|e| failed(e, None))?;
    // La creazione esclusiva distingue anche due sottoprogetti aperti e i residui di un arresto.
    let dir = temporary(&place.git_dir).map_err(|e| failed(crate::document::message(&e), None))?;
    let index = dir.join("index");
    let result = prepare(&g, &place, root, picks, base.0.as_deref(), &index).and_then(|()| {
        if entries(&g, &real, &selected).as_ref().ok() != Some(&original) {
            return Err(failed("Un altro programma ha modificato l'indice di Git. Controlla i file e ripeti il commit.", None));
        }
        if head() != base {
            return Err(CommitError::Moved);
        }
        if let Some(name) = repo::operation(&place.git_dir) {
            return Err(CommitError::Operation { name: name.into() });
        }
        let out = g.run(&["commit", "-F", "-"], &[("LC_ALL", Path::new("C")), ("GIT_INDEX_FILE", &index), ("GIT_EDITOR", Path::new(":"))], Some(message.as_bytes()))?;
        if out.ok {
            Ok(())
        } else if head() != base {
            Err(CommitError::Moved)
        } else {
            Err(refused(&g, &place, base.1.as_deref(), &out))
        }
    });
    let _ = std::fs::remove_file(&index);
    let _ = fs::remove_dir(&dir);
    result?;
    let new = g.text(&["rev-parse", "HEAD"]).unwrap_or_default();
    let index = align(&g, &place, &selected, &original, base.0.as_deref(), &new).err();
    let changed = picks.iter().zip(&before).filter(|(p, b)| stamp(&root.join(&p.path)) != **b).map(|(p, _)| p.path.clone()).collect();
    let hash = g.text(&["rev-parse", "--short", "HEAD"]).unwrap_or(new);
    Ok(Committed { hash, changed, index })
}

pub(crate) fn temporary(dir: &Path) -> std::io::Result<std::path::PathBuf> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = dir.join(format!("fantino-index-{}-{n}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Voci dei file scelti nell'indice `index`. Si confrontano queste e non i byte del file, che un `git status` di un
/// altro programma può riscrivere senza cambiare che cosa è preparato.
fn entries(g: &Git, index: &Path, selected: &HashSet<Vec<u8>>) -> Result<HashSet<Vec<u8>>, String> {
    let out = g.run(&["ls-files", "--stage", "-z"], &[("GIT_INDEX_FILE", index)], None).map_err(|_| "git non disponibile")?;
    if !out.ok {
        return Err(first_line(&out.text()));
    }
    let path = |e: &[u8]| e.iter().position(|b| *b == b'\t').map(|t| e[t + 1..].to_vec());
    Ok(out.stdout.split(|b| *b == 0).filter(|e| path(e).is_some_and(|p| selected.contains(&p))).map(<[u8]>::to_vec).collect())
}

/// Indice temporaneo: l'ultimo commit con i file selezionati presi dal disco.
fn prepare(g: &Git, place: &Place, root: &Path, picks: &[Pick], base: Option<&str>, index: &Path) -> Result<(), CommitError> {
    let tmp = [("GIT_INDEX_FILE", index)];
    let prefix = place.prefix(root);
    let full = |p: &str| format!("{prefix}{p}");
    let out = g.run(&["read-tree", base.unwrap_or("--empty")], &tmp, None)?;
    if !out.ok {
        return Err(failed("", Some(&out)));
    }
    // Prima si tolgono i vecchi nomi, anche se un file con lo stesso nome a parte le maiuscole è ancora su disco.
    let gone: Vec<String> = picks.iter().filter_map(|p| match p.kind {
        Kind::Deleted => Some(full(&p.path)),
        Kind::Renamed => p.old_path.as_deref().map(full),
        _ => None,
    }).collect();
    let here: Vec<String> = picks.iter().filter(|p| p.kind != Kind::Deleted).map(|p| full(&p.path)).collect();
    warm(g, &here);
    for (paths, flag) in [(gone, "--force-remove"), (here, "--add")] {
        if paths.is_empty() {
            continue;
        }
        // Migliaia di nomi con qualsiasi carattere: sullo standard input, separati da NUL.
        let input: Vec<u8> = paths.iter().flat_map(|p| p.bytes().chain([0])).collect();
        let out = g.run(&["update-index", flag, "--remove", "-z", "--stdin"], &tmp, Some(&input))?;
        if !out.ok {
            return Err(failed("", Some(&out)));
        }
    }
    Ok(())
}

/// Con molti file nuovi `update-index` passa quasi tutto il tempo ad aspettare che ogni oggetto scritto sia
/// controllato (su Windows anche 8 ms a file): si scrivono prima gli oggetti con più processi in parallelo, poi
/// `update-index` li trova già pronti. Serve solo a fare prima: i modi, i filtri e i collegamenti li decide sempre
/// `update-index`, e un errore qui non conta.
fn warm(g: &Git, paths: &[String]) {
    const EACH: usize = 100;
    let files: Vec<&String> = paths.iter().filter(|p| !p.contains(['\n', '\r']) && !p.starts_with('"') && g.top.join(p).symlink_metadata().is_ok_and(|m| m.is_file())).collect();
    if files.len() < 2 * EACH {
        return;
    }
    // Un filtro può avere effetti collaterali: i file che ne usano uno non si preparano, per non eseguirlo due volte.
    // Si guarda file per file, perché Git per Windows ha sempre il filtro di LFS configurato.
    let input: Vec<u8> = files.iter().flat_map(|p| p.bytes().chain([0])).collect();
    let Some(out) = g.run(&["check-attr", "-z", "--stdin", "filter"], &[], Some(&input)).ok().filter(|o| o.ok) else { return };
    let f: Vec<&[u8]> = out.stdout.split(|b| *b == 0).collect();
    let filtered: HashSet<&[u8]> = f.chunks_exact(3).filter(|c| c[2] != b"unspecified" && c[2] != b"unset").map(|c| c[0]).collect();
    let files: Vec<&String> = files.into_iter().filter(|p| !filtered.contains(p.as_bytes())).collect();
    if files.len() < 2 * EACH {
        return;
    }
    let parts = (files.len() / EACH).min(32);
    std::thread::scope(|s| {
        for part in files.chunks(files.len().div_ceil(parts)) {
            s.spawn(move || {
                let input: Vec<u8> = part.iter().flat_map(|p| p.bytes().chain([b'\n'])).collect();
                let _ = g.run(&["hash-object", "-w", "--stdin-paths"], &[], Some(&input));
            });
        }
    });
}

/// Perché `git commit` non è riuscito: lock di altri programmi, hook o altro.
fn refused(g: &Git, place: &Place, branch: Option<&str>, out: &Output) -> CommitError {
    let mut locks = vec![place.git_dir.join("index.lock"), place.git_dir.join("HEAD.lock")];
    locks.extend(branch.map(|b| place.common_dir().join(format!("{b}.lock"))));
    if locks.iter().any(|l| l.exists()) {
        return CommitError::Locked;
    }
    if out.text().lines().any(|l| l.contains("failed to write commit object") || l.contains("gpg failed") || l.contains("failed to sign")) {
        return failed("", Some(out));
    }
    // Quando un hook rifiuta, Git non scrive nulla di suo: si guarda se gli hook del commit ci sono.
    let hooks = g.text(&["rev-parse", "--git-path", "hooks"]).map(|h| place.top.join(h));
    let present = hooks.is_some_and(|h| ["pre-commit", "prepare-commit-msg", "commit-msg"].iter().any(|n| executable(&h.join(n))));
    if present { CommitError::Hook { details: out.text() } } else { failed("", Some(out)) }
}

#[cfg(unix)]
fn executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(windows)]
fn executable(p: &Path) -> bool {
    p.is_file()
}

/// L'indice di Git prende, per i soli file cambiati dal commit, la versione committata; il resto non si tocca.
fn align(g: &Git, place: &Place, selected: &HashSet<Vec<u8>>, original: &HashSet<Vec<u8>>, base: Option<&str>, new: &str) -> Result<(), String> {
    let args: Vec<&str> = match base {
        Some(b) => vec!["diff-tree", "-r", "-z", "--raw", "--no-renames", b, new],
        None => vec!["diff-tree", "--no-commit-id", "-r", "-z", "--raw", "--no-renames", "--root", new],
    };
    let out = g.run(&args, &[], None).map_err(|_| "git non disponibile".to_string())?;
    if !out.ok {
        return Err(first_line(&out.text()));
    }
    // `:vecchio_modo nuovo_modo vecchio nuovo stato` e poi il percorso; un modo 000000 toglie il file dall'indice.
    let mut extra = false;
    let mut info = Vec::new();
    let mut f = out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty());
    while let (Some(meta), Some(path)) = (f.next(), f.next()) {
        if !selected.contains(path) {
            extra = true;
            continue;
        }
        let meta = String::from_utf8_lossy(meta);
        let m: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        if m.len() < 4 {
            continue;
        }
        info.extend_from_slice(format!("{} {}\t", m[1], m[3]).as_bytes());
        info.extend_from_slice(path);
        info.push(0);
    }
    // Un altro programma può tenere l'indice per un momento: si riprova per poco.
    let index = place.git_dir.join("index");
    let lock = place.git_dir.join("index.lock");
    for _ in 0..15 {
        match fs::File::create_new(&lock) {
            Ok(file) => drop(file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                std::thread::sleep(std::time::Duration::from_millis(200));
                continue;
            }
            Err(e) => return Err(crate::document::message(&e)),
        }
        // Controllo e sostituzione sotto lo stesso lock di Git. Nessuno stage concorrente va perso.
        let result = (|| {
            if &entries(g, &index, selected)? != original || g.text(&["rev-parse", "HEAD"]).as_deref() != Some(new) {
                return Err("un altro programma ha modificato il repository".into());
            }
            // Si parte dall'indice di adesso: un altro programma può aver preparato altri file nel frattempo.
            if index.exists() {
                fs::copy(&index, &lock).map_err(|e| crate::document::message(&e))?;
            } else {
                // Il primo indice vuoto deve avere l'intestazione di Git.
                let out = g.run(&["read-tree", "--empty"], &[("GIT_INDEX_FILE", &lock)], None).map_err(|_| "git non disponibile")?;
                if !out.ok { return Err(first_line(&out.text())); }
            }
            let out = g.run(&["update-index", "-z", "--index-info"], &[("GIT_INDEX_FILE", &lock)], Some(&info)).map_err(|_| "git non disponibile")?;
            if !out.ok { return Err(first_line(&out.text())); }
            fs::rename(&lock, &index).map_err(|e| crate::document::message(&e))
        })();
        if result.is_err() { let _ = fs::remove_file(&lock); }
        result?;
        // Senza, ogni lettura dello stato ricalcolerebbe il contenuto dei file appena committati.
        let _ = g.run(&["update-index", "-q", "--refresh"], &[], None);
        if extra { return Err("un hook ha incluso altri file nel commit, verifica la cronologia e le versioni preparate".into()); }
        return Ok(());
    }
    Err("un altro programma sta usando il repository Git".into())
}

/// REQ-218: nome ed email valgono per tutti i repository del computer.
pub fn set_identity(env: &Env, root: &Path, name: &str, email: &str) -> Result<(), String> {
    for (k, v) in [("user.name", name), ("user.email", email)] {
        let mut c = process::command(root, env);
        c.args(["config", "--global", k, v]);
        let out = process::run(c, None, None, |_| {}).map_err(|e| crate::document::message(&e))?;
        if !out.ok {
            return Err(first_line(&out.text()));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "commit_tests.rs"]
mod tests;
