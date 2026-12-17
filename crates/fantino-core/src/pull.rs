//! Fetch e pull (REQ-235 - REQ-240, REQ-247, REQ-248). Si scarica, e solo questa parte si può annullare; poi il merge
//! si calcola senza toccare la cartella (`git merge-tree --write-tree`, Git 2.38 o successivo) e i file cambiano con
//! `git read-tree -m -u`, che porta avanti le modifiche locali dei file non toccati e rifiuta prima di scrivere se ne
//! sovrascriverebbe una. Con un conflitto non cambia nulla: niente MERGE_HEAD, file in rosso o rerere. Mai rebase,
//! qualunque cosa dica la configurazione (pull.rebase, pull.ff, merge.ff, autostash): solo avanzamento o merge.
use crate::{
    commit::first_line,
    process::{self, Cancel, Env, Output},
    push::{Trouble, trouble},
    repo,
};
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, path::Path};

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PullError {
    NoRemotes,
    Detached,
    /// REQ-237: il branch non ha un branch remoto collegato.
    NoUpstream { branch: String },
    /// Il branch remoto collegato non esiste più, per esempio eliminato sul remoto.
    Gone { upstream: String },
    Operation { name: String },
    Cancelled,
    Locked,
    /// REQ-248.
    Unreachable { remote: String, reason: String, details: String },
    /// REQ-204.
    Denied { remote: String, details: String },
    /// REQ-239: i commit ricevuti cambiano file modificati, nuovi o eliminati in locale.
    Touched { files: Vec<String> },
    /// REQ-240.
    Conflict { files: Vec<String> },
    /// REQ-199: branch o commit cambiati da un altro programma durante il pull.
    Moved,
    /// Serve un commit di merge e Git è più vecchio della 2.38.
    OldGit { version: String },
    /// REQ-218: Git non sa con quale nome firmare il commit di merge.
    Identity { name: String, email: String },
    Failed { message: String, details: String },
}

/// Avanzamento per la barra di stato.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Percentuale della ricezione degli oggetti.
    Percent(u8),
    /// Il pull sta aggiornando i file: non si annulla più (REQ-247).
    Merging,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fetched {
    /// Commit da ricevere nel branch corrente.
    pub behind: u32,
    /// Il fetch ha portato commit, branch o tag nuovi, o ha tolto branch eliminati sul remoto.
    pub news: bool,
    /// Remoti non raggiunti o che hanno rifiutato, con il motivo.
    pub failed: Vec<PullError>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pulled {
    /// Zero: già aggiornato.
    pub received: u32,
    pub files: usize,
    pub merge: bool,
}

fn failed(message: impl Into<String>, out: Option<&Output>) -> PullError {
    let details = out.map(Output::text).unwrap_or_default();
    let message = message.into();
    PullError::Failed { message: if message.is_empty() { first_line(&details) } else { message }, details }
}

pub(crate) struct Git<'a> {
    pub top: &'a Path,
    pub env: &'a Env,
}

impl Git<'_> {
    /// Messaggi in lingua C; i sottomoduli non si aggiornano, come con `git pull` senza `--recurse-submodules`.
    pub fn run(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output, PullError> {
        let mut c = process::command(self.top, self.env);
        c.env("LC_ALL", "C").args(["-c", "submodule.recurse=false"]).args(args);
        process::run(c, input, None, |_| {}).map_err(|e| failed(format!("git non disponibile: {}", crate::document::message(&e)), None))
    }

    pub fn text(&self, args: &[&str]) -> Option<String> {
        let o = self.run(args, None).ok().filter(|o| o.ok)?;
        Some(String::from_utf8_lossy(&o.stdout).trim_end().to_string())
    }

    pub fn ok(&self, args: &[&str]) -> bool {
        self.run(args, None).is_ok_and(|o| o.ok)
    }

    pub fn remotes(&self) -> Vec<String> {
        self.text(&["remote"]).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn download(&self, remote: &str, target: Option<(&str, &str)>, cancel: &Cancel, progress: &mut impl FnMut(u8)) -> Result<(), PullError> {
        let mut c = process::command(self.top, self.env);
        c.env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0");
        c.args(["fetch", "--progress", "--no-recurse-submodules"]);
        if target.is_none() {
            c.arg("--prune");
        }
        c.arg("--").arg(remote);
        if let Some((source, _)) = target {
            c.arg(source);
        }
        let out = process::run(c, None, Some(cancel), |l| {
            if let Some(n) = l.strip_prefix("Receiving objects:").and_then(|r| r.trim_start().split('%').next()).and_then(|n| n.trim().parse().ok()) {
                progress(n);
            }
        });
        if cancel.cancelled() {
            return Err(PullError::Cancelled);
        }
        let out = out.map_err(|e| failed(format!("git non disponibile: {}", crate::document::message(&e)), None))?;
        if out.ok {
            return Ok(());
        }
        let details = out.text();
        if let Some((_, upstream)) = target {
            if details.contains("couldn't find remote ref") || details.contains("could not find remote ref") {
                return Err(PullError::Gone { upstream: upstream.into() });
            }
        }
        Err(match trouble(&String::from_utf8_lossy(&out.stderr)) {
            Some(Trouble::Denied) => PullError::Denied { remote: remote.into(), details },
            Some(Trouble::Locked) => PullError::Locked,
            Some(Trouble::Unreachable(reason)) => PullError::Unreachable { remote: remote.into(), reason, details },
            None => PullError::Failed { message: first_line(&details), details },
        })
    }
}

pub(crate) fn open(root: &Path) -> Result<repo::Place, PullError> {
    repo::locate(root).ok_or_else(|| failed("Il progetto non è sotto Git", None))
}

/// REQ-235: riceve da tutti i remoti; un remoto non raggiunto non ferma gli altri.
pub fn fetch(env: &Env, root: &Path, cancel: &Cancel, mut progress: impl FnMut(u8)) -> Result<Fetched, PullError> {
    let place = open(root)?;
    let g = Git { top: &place.top, env };
    let remotes = g.remotes();
    if remotes.is_empty() {
        return Err(PullError::NoRemotes);
    }
    let refs = || g.text(&["for-each-ref", "--format=%(objectname) %(refname)", "refs/remotes", "refs/tags"]);
    let before = refs();
    let mut failed = Vec::new();
    for r in &remotes {
        match g.download(r, None, cancel, &mut progress) {
            Err(PullError::Cancelled) => return Err(PullError::Cancelled),
            Err(e) => failed.push(e),
            Ok(()) => {}
        }
    }
    let behind = g.text(&["rev-list", "--count", "HEAD..@{upstream}", "--"]).and_then(|n| n.parse().ok()).unwrap_or(0);
    Ok(Fetched { behind, news: refs() != before, failed })
}

/// REQ-236 - REQ-240: porta nel branch corrente i commit del branch remoto collegato.
pub fn pull(env: &Env, root: &Path, cancel: &Cancel, mut step: impl FnMut(Step)) -> Result<Pulled, PullError> {
    let place = open(root)?;
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(PullError::Operation { name: name.into() });
    }
    let g = Git { top: &place.top, env };
    let branch = g.text(&["symbolic-ref", "-q", "HEAD"]).and_then(|b| b.strip_prefix("refs/heads/").map(str::to_owned)).ok_or(PullError::Detached)?;
    let config = |k: &str| g.text(&["config", "--get", &format!("branch.{branch}.{k}")]);
    let remotes = g.remotes();
    let (Some(remote), Some(merge)) = (config("remote"), config("merge")) else {
        return Err(if remotes.is_empty() { PullError::NoRemotes } else { PullError::NoUpstream { branch } });
    };
    // Con il remoto `.` il branch collegato è un branch locale: non c'è niente da scaricare.
    let local = remote == ".";
    if !local && !remotes.contains(&remote) {
        return Err(if remotes.is_empty() { PullError::NoRemotes } else { failed(format!("Il remoto {remote} del branch {branch} non esiste"), None) });
    }
    let Some(short) = merge.strip_prefix("refs/heads/").filter(|_| g.ok(&["check-ref-format", &merge])) else {
        return Err(PullError::NoUpstream { branch });
    };
    let upstream = if local { short.to_string() } else { format!("{remote}/{short}") };
    let head = g.text(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]).ok_or_else(|| failed(format!("Il branch {branch} non ha ancora commit"), None))?;
    let (theirs, line) = if local {
        let id = g.text(&["rev-parse", "-q", "--verify", &format!("{merge}^{{commit}}")]).ok_or(PullError::Gone { upstream })?;
        let line = format!("{id}\t\tbranch '{short}'\n");
        (id, line)
    } else {
        g.download(&remote, Some((&merge, &upstream)), cancel, &mut |p| step(Step::Percent(p)))?;
        // Git scrive in FETCH_HEAD anche la descrizione per fmt-merge-msg.
        let fetched = std::fs::read_to_string(place.git_dir.join("FETCH_HEAD")).map_err(|e| failed(crate::document::message(&e), None))?;
        let (id, desc) = fetched.lines().next().and_then(|l| l.split_once("\t\t")).ok_or(PullError::Moved)?;
        if !desc.starts_with(&format!("branch '{short}' of ")) || id.len() != head.len() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(PullError::Moved);
        }
        (id.to_string(), format!("{id}\t\t{desc}\n"))
    };
    let moved = || g.text(&["symbolic-ref", "-q", "HEAD"]).as_deref() != Some(&format!("refs/heads/{branch}")) || g.text(&["rev-parse", "-q", "--verify", "HEAD"]).as_deref() != Some(&head);
    if moved() {
        return Err(PullError::Moved);
    }
    step(Step::Merging);
    // Chiesto prima che la barra di stato lo sapesse: ancora nulla è cambiato.
    if cancel.cancelled() {
        return Err(PullError::Cancelled);
    }
    if g.ok(&["merge-base", "--is-ancestor", &theirs, &head]) {
        return Ok(Pulled { received: 0, files: 0, merge: false });
    }
    let merge = !g.ok(&["merge-base", "--is-ancestor", &head, &theirs]);
    let new = if merge { merged(&g, &place, &head, &theirs, &line)? } else { theirs.clone() };
    let incoming = incoming(&g, &head, &new)?;
    let lock = crate::document::writes(&place.top);
    let writing = lock.write().unwrap();
    let touched = touched(&g, &incoming)?;
    if !touched.is_empty() {
        return Err(PullError::Touched { files: touched });
    }
    if place.git_dir.join("index.lock").exists() {
        return Err(PullError::Locked);
    }
    if moved() {
        return Err(PullError::Moved);
    }
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(PullError::Operation { name: name.into() });
    }
    update(&g, &place, &incoming, &head, &new)?;
    let what = if merge { "Merge made by the 'ort' strategy." } else { "Fast-forward" };
    let r = if moved() {
        Output { ok: false, stdout: vec![], stderr: vec![] }
    } else {
        g.run(&["update-ref", "-m", &format!("pull: {what}"), &format!("refs/heads/{branch}"), &new, &head], None)?
    };
    if !r.ok {
        // Il branch è stato spostato da un altro programma: i file tornano com'erano.
        let back = g.run(&["read-tree", "-m", "-u", &new, &head], None)?;
        return Err(if back.ok {
            if trouble(&r.text()) == Some(Trouble::Locked) { PullError::Locked }
            else if r.text().is_empty() || moved() { PullError::Moved }
            else { failed("", Some(&r)) }
        } else {
            failed("Un altro programma ha spostato il branch durante il pull: i file sono aggiornati ma il branch no. Controlla il repository con un altro programma.", Some(&back))
        });
    }
    drop(writing);
    let _ = g.run(&["update-ref", "ORIG_HEAD", &head], None);
    // Come `git merge`: l'hook post-merge riceve 0 (non è uno squash) e il suo esito non conta.
    let mut hook = process::command(&place.top, env);
    hook.args(["hook", "run", "--ignore-missing", "post-merge", "--", "0"]);
    let _ = process::run(hook, None, None, |_| {});
    let received = g.text(&["rev-list", "--count", &format!("{head}..{theirs}"), "--"]).and_then(|n| n.parse().ok()).unwrap_or(0);
    Ok(Pulled { received, files: incoming.len(), merge })
}

/// Commit di merge calcolato senza toccare indice e cartella, con il messaggio predefinito di Git.
fn merged(g: &Git, place: &repo::Place, head: &str, theirs: &str, line: &str) -> Result<String, PullError> {
    let version = g.text(&["version"]).unwrap_or_default();
    let mut n = version.trim_start_matches("git version ").split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    if (n.next().unwrap_or(0), n.next().unwrap_or(0)) < (2, 38) {
        return Err(PullError::OldGit { version: version.trim_start_matches("git version ").into() });
    }
    if ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"].iter().any(|v| !g.ok(&["var", v])) {
        let get = |k| g.text(&["config", "--get", k]).unwrap_or_default();
        return Err(PullError::Identity { name: get("user.name"), email: get("user.email") });
    }
    let out = g.run(&["merge-tree", "--write-tree", "--name-only", "-z", "--no-messages", head, theirs], None)?;
    let mut f = out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty()).map(|f| String::from_utf8_lossy(f).into_owned());
    let tree = f.next().unwrap_or_default();
    // Uscita 1: conflitti, con l'elenco dei file dopo l'albero; altre uscite: errore.
    match out.ok {
        true => {}
        false if tree.len() >= 40 && tree.bytes().all(|b| b.is_ascii_hexdigit()) => {
            let mut files: Vec<String> = f.collect();
            files.dedup();
            return Err(PullError::Conflict { files });
        }
        false => return Err(failed("", Some(&out))),
    }
    let message = g.run(&["fmt-merge-msg"], Some(line.as_bytes()))?;
    if !message.ok {
        return Err(failed("", Some(&message)));
    }
    // `commit-tree` non legge commit.gpgSign: lo si passa come fa `git merge`. Se la firma non riesce nessun file è cambiato.
    let message = hooks::check(g, place, &tree, &message.stdout)?;
    let sign = g.text(&["config", "--type=bool", "--get", "commit.gpgSign"]).as_deref() == Some("true");
    let mut args = vec!["commit-tree", &tree, "-p", head, "-p", theirs, "-F", "-"];
    if sign {
        args.push("-S");
    }
    let c = g.run(&args, Some(&message))?;
    if !c.ok {
        return Err(failed("", Some(&c)));
    }
    Ok(String::from_utf8_lossy(&c.stdout).trim().to_string())
}

/// File che il pull cambia: percorso dalla radice, versione prima e dopo (stringa vuota se il file non c'è).
pub(crate) struct Incoming {
    path: String,
    old: String,
    new: String,
    /// File normale, non collegamento né sottomodulo.
    file: bool,
}

const ABSENT: &str = "";

pub(crate) fn incoming(g: &Git, head: &str, new: &str) -> Result<Vec<Incoming>, PullError> {
    let out = g.run(&["diff-tree", "-r", "-z", "--raw", "--no-abbrev", "--ignore-submodules=none", "--no-renames", head, new], None)?;
    if !out.ok {
        return Err(failed("", Some(&out)));
    }
    let mut list = Vec::new();
    let mut f = out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty());
    while let (Some(meta), Some(path)) = (f.next(), f.next()) {
        // `:vecchio_modo nuovo_modo vecchio nuovo stato`
        let meta = String::from_utf8_lossy(meta);
        let m: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        if m.len() < 4 {
            continue;
        }
        let regular = |mode: &str| mode.starts_with("100") || mode == "000000";
        let zero = |s: &str| if s.bytes().all(|b| b == b'0') { ABSENT.to_string() } else { s.to_string() };
        list.push(Incoming { path: String::from_utf8_lossy(path).into_owned(), old: zero(m[2]), new: zero(m[3]), file: regular(m[0]) && regular(m[1]) });
    }
    Ok(list)
}

/// REQ-239: file cambiati dal pull che in locale sono modificati, nuovi, eliminati o preparati per il commit, compresi
/// i file fuori da Git che il pull creerebbe e le cartelle al posto di file e viceversa.
pub(crate) fn touched(g: &Git, incoming: &[Incoming]) -> Result<Vec<String>, PullError> {
    let out = g.run(&["status", "--porcelain=v2", "-z", "--untracked-files=all", "--ignore-submodules=none", "--no-renames"], None)?;
    if !out.ok {
        return Err(failed("", Some(&out)));
    }
    let mut local = HashSet::new();
    for e in out.stdout.split(|b| *b == 0).map(String::from_utf8_lossy) {
        let path = match e.as_bytes().first() {
            Some(b'1') => e.splitn(9, ' ').nth(8),
            Some(b'u') => e.splitn(11, ' ').nth(10),
            Some(b'?') => e.strip_prefix("? "),
            _ => None,
        };
        local.extend(path.map(str::to_string));
    }
    // Lo stato nasconde assume-unchanged e skip-worktree. Un file escluso dal checkout sparso può mancare.
    let flags = g.run(&["ls-files", "-v", "-z"], None)?;
    if !flags.ok { return Err(failed("", Some(&flags))); }
    let hidden: HashMap<_, _> = flags.stdout.split(|b| *b == 0)
        .filter(|f| f.len() > 2 && (f[0].is_ascii_lowercase() || f[0] == b'S'))
        .map(|f| (String::from_utf8_lossy(&f[2..]), f[0])).collect();
    for i in incoming {
        let Some(flag) = hidden.get(i.path.as_str()) else { continue };
        let changed = match g.top.join(&i.path).symlink_metadata() {
            Ok(m) => !m.is_file() || !i.file || g.text(&["hash-object", "--", &i.path]).as_ref() != Some(&i.old),
            Err(e) => e.kind() != std::io::ErrorKind::NotFound || !flag.eq_ignore_ascii_case(&b'S'),
        };
        if changed { local.insert(i.path.clone()); }
    }
    // Cartelle che contengono file locali, e cartelle sopra ogni file ricevuto: file al posto di cartelle e viceversa.
    let dirs = |p: &str| p.match_indices('/').map(|(k, _)| p[..k].to_string()).collect::<Vec<_>>();
    let parents: HashSet<String> = local.iter().flat_map(|l| dirs(l)).collect();
    let removed: HashSet<_> = incoming.iter().filter(|i| i.new == ABSENT).map(|i| i.path.as_str()).collect();
    let replaced: HashSet<_> = removed.iter().flat_map(|p| dirs(p)).collect();
    // Su Windows una rinomina che cambia solo le maiuscole trova ancora il vecchio file sul disco.
    let renamed: HashMap<_, _> = removed.iter().filter(|_| cfg!(windows)).map(|p| (p.to_lowercase(), *p)).collect();
    let occupied = |path: &str| {
        let file = g.top.join(path);
        let Ok(meta) = file.symlink_metadata() else { return false };
        if meta.is_dir() { return !replaced.contains(path); }
        if cfg!(windows) && meta.is_file() {
            if let Some(old) = renamed.get(&path.to_lowercase()) {
                return file.canonicalize().map_or(true, |actual| g.top.join(old).canonicalize().ok() != Some(actual));
            }
        }
        true
    };
    let mut files: Vec<String> = incoming.iter().filter(|i| {
        let above = dirs(&i.path);
        local.contains(&i.path) || parents.contains(&i.path) || above.iter().any(|d| local.contains(d))
            || (i.old == ABSENT && (occupied(&i.path)
                || above.iter().any(|d| !removed.contains(d.as_str()) && g.top.join(d).symlink_metadata().is_ok_and(|m| !m.is_dir()))))
    }).map(|i| i.path.clone()).collect();
    files.sort();
    Ok(files)
}

/// Porta indice e file da `head` a `new`. Se Git si ferma a metà, per esempio per un file usato da un altro programma,
/// i file già scritti tornano com'erano; quelli cambiati nel frattempo da altri non si toccano.
pub(crate) fn update(g: &Git, place: &repo::Place, incoming: &[Incoming], head: &str, new: &str) -> Result<(), PullError> {
    let out = g.run(&["read-tree", "-m", "-u", head, new], None)?;
    if out.ok {
        return Ok(());
    }
    if trouble(&out.text()) == Some(Trouble::Locked) { return Err(PullError::Locked); }
    let text = out.text();
    if place.git_dir.join("index.lock").exists() || text.contains("index.lock") {
        return Err(PullError::Locked);
    }
    // Un file cambiato su disco dopo il controllo: Git rifiuta prima di scrivere.
    let files: Vec<String> = text.lines().filter_map(|l| {
        l.strip_prefix('\t').map(str::to_string).or_else(|| l.split_once("Entry '").and_then(|(_, r)| r.split_once('\'')).map(|(p, _)| p.to_string()))
    }).collect();
    if text.contains("would be overwritten") || text.contains("not uptodate") {
        return Err(PullError::Touched { files });
    }
    let left = restore(g, incoming, &text);
    if !left.is_empty() {
        return Err(PullError::Failed {
            message: "Aggiornamento interrotto a metà: alcuni file non sono tornati com'erano. Controllali prima di continuare.".into(),
            details: format!("{}\n\n{}", left.join("\n"), out.text()),
        });
    }
    Err(failed("", Some(&out)))
}

/// File che non sono tornati alla versione di prima.
fn restore(g: &Git, incoming: &[Incoming], error: &str) -> Vec<String> {
    let files: Vec<&Incoming> = incoming.iter().filter(|i| i.file).collect();
    // Versione dei file su disco, calcolata come la calcola Git (fine riga, filtri); stringa vuota se il file non c'è, `?` se
    // non si legge, per esempio perché è il file bloccato da un altro programma.
    let disk = |list: &[&Incoming]| -> Vec<String> {
        let path = |i: &Incoming| g.top.join(&i.path);
        let present: Vec<Option<bool>> = list.iter().map(|i| match path(i).symlink_metadata() {
            Ok(m) => Some(m.is_file() && std::fs::File::open(path(i)).is_ok()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => Some(false),
        }).collect();
        let input: Vec<u8> = list.iter().zip(&present).filter(|(_, p)| **p == Some(true)).flat_map(|(i, _)| i.path.bytes().chain([b'\n'])).collect();
        let out = g.run(&["hash-object", "--stdin-paths"], Some(&input)).ok().filter(|o| o.ok).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let mut h = out.lines();
        present.iter().map(|p| match p {
            Some(true) => h.next().unwrap_or("?").to_string(),
            Some(false) => "?".into(),
            None => ABSENT.into(),
        }).collect()
    };
    let now = disk(&files);
    // Un filtro obbligatorio può fallire dopo che Git ha già tolto la vecchia copia.
    let written: Vec<&Incoming> = files.iter().zip(&now).filter(|(i, h)| {
        let missing = **h == ABSENT && i.old != ABSENT && error.contains(&format!("{}: smudge filter", i.path));
        missing || (**h == i.new && i.new != i.old)
    }).map(|(i, _)| *i).collect();
    let mut back = Vec::new();
    for i in &written {
        if i.old == ABSENT {
            let _ = std::fs::remove_file(g.top.join(&i.path));
        } else {
            back.extend(i.path.bytes().chain([0]));
        }
    }
    if !back.is_empty() {
        // L'indice è ancora quello di prima: ha la versione da rimettere.
        let _ = g.run(&["checkout-index", "-f", "-u", "-z", "--stdin"], Some(&back));
    }
    let after = disk(&written);
    written.iter().zip(&after).filter(|(i, h)| **h != i.old).map(|(i, _)| i.path.clone()).collect()
}

#[path = "pull_hooks.rs"]
mod hooks;

#[cfg(test)]
#[path = "pull_tests.rs"]
mod tests;
