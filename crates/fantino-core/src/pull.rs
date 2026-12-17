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
use std::{collections::HashSet, path::Path};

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

    /// Scarica da `remote`; `prune` toglie i branch remoti eliminati sul remoto.
    fn download(&self, remote: &str, prune: bool, cancel: &Cancel, progress: &mut impl FnMut(u8)) -> Result<(), PullError> {
        let mut c = process::command(self.top, self.env);
        c.env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0");
        c.args(["fetch", "--progress", "--no-recurse-submodules"]);
        if prune {
            c.arg("--prune");
        }
        c.arg("--").arg(remote);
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
        match g.download(r, true, cancel, &mut progress) {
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
    let short = merge.strip_prefix("refs/heads/").unwrap_or(&merge);
    let upstream = if local { short.to_string() } else { format!("{remote}/{short}") };
    let head = g.text(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]).ok_or_else(|| failed(format!("Il branch {branch} non ha ancora commit"), None))?;
    if !local {
        g.download(&remote, false, cancel, &mut |p| step(Step::Percent(p)))?;
    }
    let theirs = g.text(&["rev-parse", "-q", "--verify", &format!("{branch}@{{upstream}}^{{commit}}")]).ok_or_else(|| PullError::Gone { upstream: upstream.clone() })?;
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
    let new = if merge { merged(&g, &head, &theirs, &upstream)? } else { theirs.clone() };
    let incoming = incoming(&g, &head, &new)?;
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
    update(&g, &place, &incoming, &head, &new)?;
    let what = if merge { "Merge made by the 'ort' strategy." } else { "Fast-forward" };
    let r = g.run(&["update-ref", "-m", &format!("pull: {what}"), &format!("refs/heads/{branch}"), &new, &head], None)?;
    if !r.ok {
        // Il branch è stato spostato da un altro programma: i file tornano com'erano.
        let back = g.run(&["read-tree", "-m", "-u", &new, &head], None)?;
        return Err(if back.ok { PullError::Moved } else {
            failed("Un altro programma ha spostato il branch durante il pull: i file sono aggiornati ma il branch no. Controlla il repository con un altro programma.", Some(&back))
        });
    }
    let _ = g.run(&["update-ref", "ORIG_HEAD", &head], None);
    // Come `git merge`: l'hook post-merge riceve 0 (non è uno squash) e il suo esito non conta.
    let mut hook = process::command(&place.top, env);
    hook.args(["hook", "run", "--ignore-missing", "post-merge", "--", "0"]);
    let _ = process::run(hook, None, None, |_| {});
    let received = g.text(&["rev-list", "--count", &format!("{head}..{theirs}"), "--"]).and_then(|n| n.parse().ok()).unwrap_or(0);
    Ok(Pulled { received, files: incoming.len(), merge })
}

/// Commit di merge calcolato senza toccare indice e cartella, con il messaggio predefinito di Git.
fn merged(g: &Git, head: &str, theirs: &str, upstream: &str) -> Result<String, PullError> {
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
    let line = format!("{theirs}\t\tremote-tracking branch '{upstream}'\n");
    let message = g.run(&["fmt-merge-msg"], Some(line.as_bytes()))?;
    if !message.ok {
        return Err(failed("", Some(&message)));
    }
    // `commit-tree` non legge commit.gpgSign: lo si passa come fa `git merge`. Se la firma non riesce nessun file è cambiato.
    let sign = g.text(&["config", "--type=bool", "--get", "commit.gpgSign"]).as_deref() == Some("true");
    let mut args = vec!["commit-tree", &tree, "-p", head, "-p", theirs, "-F", "-"];
    if sign {
        args.push("-S");
    }
    let c = g.run(&args, Some(&message.stdout))?;
    if !c.ok {
        return Err(failed("", Some(&c)));
    }
    Ok(String::from_utf8_lossy(&c.stdout).trim().to_string())
}

/// File che il pull cambia: percorso dalla radice, versione prima e dopo (zeri se il file non c'è).
pub(crate) struct Incoming {
    path: String,
    old: String,
    new: String,
    /// File normale, non collegamento né sottomodulo.
    file: bool,
}

const ABSENT: &str = "0000000000000000000000000000000000000000";

pub(crate) fn incoming(g: &Git, head: &str, new: &str) -> Result<Vec<Incoming>, PullError> {
    let out = g.run(&["diff-tree", "-r", "-z", "--raw", "--no-renames", head, new], None)?;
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
    let out = g.run(&["status", "--porcelain=v2", "-z", "--untracked-files=all", "--no-renames"], None)?;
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
    // Cartelle che contengono file locali, e cartelle sopra ogni file ricevuto: file al posto di cartelle e viceversa.
    let dirs = |p: &str| p.match_indices('/').map(|(k, _)| p[..k].to_string()).collect::<Vec<_>>();
    let parents: HashSet<String> = local.iter().flat_map(|l| dirs(l)).collect();
    let mut files: Vec<String> = incoming.iter().filter(|i| {
        local.contains(&i.path) || parents.contains(&i.path) || dirs(&i.path).iter().any(|d| local.contains(d))
            || (i.old == ABSENT && g.top.join(&i.path).symlink_metadata().is_ok())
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
    let left = restore(g, incoming);
    if !left.is_empty() {
        return Err(PullError::Failed {
            message: "Pull interrotto a metà: alcuni file non sono tornati com'erano. Controllali prima di continuare.".into(),
            details: format!("{}\n\n{}", left.join("\n"), out.text()),
        });
    }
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
    Err(failed("", Some(&out)))
}

/// File che non sono tornati alla versione di prima.
fn restore(g: &Git, incoming: &[Incoming]) -> Vec<String> {
    let files: Vec<&Incoming> = incoming.iter().filter(|i| i.file).collect();
    // Versione dei file su disco, calcolata come la calcola Git (fine riga, filtri); zeri se il file non c'è, `?` se
    // non si legge, per esempio perché è il file bloccato da un altro programma.
    let disk = |list: &[&Incoming]| -> Vec<String> {
        let path = |i: &Incoming| g.top.join(&i.path);
        let present: Vec<Option<bool>> = list.iter().map(|i| path(i).is_file().then(|| std::fs::File::open(path(i)).is_ok())).collect();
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
    // Si rimette solo ciò che Git ha scritto, cioè i file con la versione nuova.
    let written: Vec<&Incoming> = files.iter().zip(&now).filter(|(i, h)| **h == i.new && i.new != i.old).map(|(i, _)| *i).collect();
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

#[cfg(test)]
#[path = "pull_tests.rs"]
mod tests;
