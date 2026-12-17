//! Branch locali e remoti, cambio e creazione (REQ-250 - REQ-259, REQ-301). Il cambio aggiorna i file come il pull:
//! prima si controlla che nessuna modifica locale venga toccata, poi cambiano i file e per ultimo HEAD; se qualcosa
//! non riesce i file tornano com'erano e il branch non cambia.
use crate::{
    commit::first_line,
    process::{self, Env},
    pull::{Git, PullError, incoming, open, touched, update},
    push::Line,
    repo,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Local {
    pub name: String,
    /// Branch remoto collegato, per esempio `origin/main`; assente anche se non esiste più.
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Branches {
    /// Vuoto con HEAD staccato.
    pub current: String,
    pub locals: Vec<Local>,
    /// Per esempio `origin/main`.
    pub remotes: Vec<String>,
}

/// Dove passare.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "camelCase")]
pub enum Target {
    Local(String),
    /// Per esempio `origin/main` (REQ-255).
    Remote(String),
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Switched {
    pub name: String,
    /// Creato adesso dal branch remoto.
    pub created: bool,
    /// Commit da ricevere dal branch remoto.
    pub behind: u32,
    /// Le modifiche non committate sono rimaste (REQ-253).
    pub kept: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BranchError {
    Operation { name: String },
    Locked,
    /// REQ-199: un altro programma ha cambiato branch o commit.
    Moved,
    /// REQ-254.
    Touched { files: Vec<String> },
    /// REQ-255: il branch locale con lo stesso nome non è collegato a quello remoto.
    NotLinked { name: String, remote: String },
    /// REQ-258: commit fatti con HEAD staccato che non sono su nessun branch.
    Orphans { head: String, commits: Vec<Line>, total: usize },
    /// Il branch è già aperto in un'altra cartella di lavoro della stessa repository.
    Elsewhere { name: String, path: String },
    /// REQ-257.
    Exists { name: String },
    Invalid,
    Failed { message: String, details: String },
}

impl From<PullError> for BranchError {
    fn from(e: PullError) -> BranchError {
        match e {
            PullError::Touched { files } => BranchError::Touched { files },
            PullError::Locked => BranchError::Locked,
            PullError::Failed { message, details } => BranchError::Failed { message, details },
            e => failed(format!("{e:?}"), ""),
        }
    }
}

fn failed(message: impl Into<String>, details: &str) -> BranchError {
    BranchError::Failed { message: message.into(), details: details.into() }
}

/// Branch corrente, per esempio `refs/heads/main`, e commit corrente; mancano con HEAD staccato e senza commit.
fn head(g: &Git) -> (Option<String>, Option<String>) {
    (g.text(&["symbolic-ref", "-q", "HEAD"]), g.text(&["rev-parse", "-q", "--verify", "HEAD^{commit}"]))
}

/// REQ-251: in ordine alfabetico, senza distinguere le maiuscole; il branch corrente per primo. `sync`: anche i branch
/// remoti collegati e i numeri, che con migliaia di branch costano a Git molto più dei nomi (REQ-301).
pub fn list(env: &Env, root: &Path, sync: bool) -> Result<Branches, BranchError> {
    let place = open(root)?;
    let g = Git { top: &place.top, env };
    const NAMES: &str = "--format=%(HEAD)%00%(refname)%00%(symref)%00%00";
    const SYNC: &str = "--format=%(HEAD)%00%(refname)%00%(symref)%00%(upstream:lstrip=2)%00%(upstream:track,nobracket)";
    let out = g.run(&["for-each-ref", "--sort=refname", "--ignore-case", if sync { SYNC } else { NAMES }, "refs/heads", "refs/remotes"], None)?;
    if !out.ok {
        return Err(failed(first_line(&out.text()), &out.text()));
    }
    let mut b = Branches { current: String::new(), locals: Vec::new(), remotes: Vec::new() };
    for l in String::from_utf8_lossy(&out.stdout).lines() {
        let f: Vec<&str> = l.split('\0').collect();
        let [at, name, symref, upstream, track] = f[..] else { continue };
        if let Some(name) = name.strip_prefix("refs/heads/") {
            if at == "*" {
                b.current = name.into();
            }
            // `ahead 2, behind 3`, oppure `gone`.
            let n = |w: &str| track.split(", ").find_map(|t| t.strip_prefix(w)?.trim().parse().ok()).unwrap_or(0);
            b.locals.push(Local { name: name.into(), upstream: (!upstream.is_empty() && track != "gone").then(|| upstream.into()), ahead: n("ahead"), behind: n("behind") });
        } else if let (Some(name), true) = (name.strip_prefix("refs/remotes/"), symref.is_empty()) {
            // `origin/HEAD` indica solo il branch predefinito del remoto.
            b.remotes.push(name.into());
        }
    }
    b.locals.sort_by_key(|l| l.name != b.current);
    Ok(b)
}

/// Branch locale `name`, anche scritto con maiuscole diverse: su Windows è lo stesso file.
fn existing(g: &Git, name: &str) -> Option<String> {
    let all = g.text(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"])?;
    all.lines().find(|b| *b == name).or_else(|| all.lines().find(|b| b.to_lowercase() == name.to_lowercase())).map(str::to_string)
}

/// Operazioni di altri programmi e lock (REQ-197, REQ-198).
fn ready(place: &repo::Place) -> Result<(), BranchError> {
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(BranchError::Operation { name: name.into() });
    }
    if place.git_dir.join("index.lock").exists() || place.git_dir.join("HEAD.lock").exists() { Err(BranchError::Locked) } else { Ok(()) }
}

/// REQ-253 - REQ-255, REQ-258. `leave`: commit senza branch per cui è stato confermato il cambio.
pub fn switch(env: &Env, root: &Path, target: &Target, leave: Option<&str>) -> Result<Switched, BranchError> {
    let place = open(root)?;
    ready(&place)?;
    let g = Git { top: &place.top, env };
    let (name, remote) = match target {
        Target::Local(name) => (name.clone(), None),
        Target::Remote(full) => {
            // Il nome di un remoto può contenere `/`: vale il più lungo.
            let remotes = g.remotes();
            let remote = remotes.iter().filter(|r| full.strip_prefix(r.as_str()).is_some_and(|n| n.starts_with('/'))).max_by_key(|r| r.len())
                .ok_or_else(|| failed(format!("Il remoto del branch {full} non esiste"), ""))?;
            (full[remote.len() + 1..].to_string(), Some(remote.clone()))
        }
    };
    let mut created = false;
    if let Some(remote) = &remote {
        let full = format!("{remote}/{name}");
        match existing(&g, &name) {
            Some(local) => {
                let linked = local == name && g.text(&["for-each-ref", "--format=%(upstream)", &format!("refs/heads/{name}")]).as_deref() == Some(&format!("refs/remotes/{full}"));
                if !linked {
                    return Err(BranchError::NotLinked { name: local, remote: full });
                }
            }
            None => created = true,
        }
    }
    let (branch, commit) = head(&g);
    let full = format!("refs/heads/{name}");
    if !created && branch.as_ref() == Some(&full) {
        return Ok(Switched { behind: behind(&g, &name), name, created, kept: false });
    }
    if created && place.common_dir().join("config.lock").exists() {
        return Err(BranchError::Locked);
    }
    if let Some(path) = elsewhere(&g, &full) {
        return Err(BranchError::Elsewhere { name, path });
    }
    if leave.is_some() && (branch.is_some() || commit.as_deref() != leave) {
        return Err(BranchError::Moved);
    }
    if let (None, Some(commit), None) = (&branch, &commit, leave) {
        orphans(&g, commit)?;
    }
    let from = if created { format!("refs/remotes/{}/{name}", remote.unwrap()) } else { full.clone() };
    let new = g.text(&["rev-parse", "-q", "--verify", &format!("{from}^{{commit}}")]).ok_or_else(|| failed(format!("Il branch {name} non esiste più"), ""))?;
    let track = created.then_some(from.as_str());
    let kept = go(&g, &place, (branch, commit), &full, &new, track)?;
    Ok(Switched { behind: behind(&g, &name), name, created, kept })
}

/// Porta i file a `new` e HEAD su `full`; vero se restano modifiche non committate.
fn go(g: &Git, place: &repo::Place, from: (Option<String>, Option<String>), full: &str, new: &str, track: Option<&str>) -> Result<bool, BranchError> {
    let Some(old) = from.1.clone() else {
        return Err(failed("Il branch corrente non ha ancora commit: fai prima un commit", ""));
    };
    let changes = incoming(g, &old, new)?;
    // Come nel pull: i salvataggi automatici aspettano e poi ricontrollano la versione del file.
    let lock = crate::document::writes(g.top);
    let writing = lock.write().unwrap();
    let files = touched(g, &changes)?;
    if !files.is_empty() {
        return Err(BranchError::Touched { files });
    }
    ready(place)?;
    if head(g) != from {
        return Err(BranchError::Moved);
    }
    if !changes.is_empty() {
        update(g, place, &changes, &old, new)?;
    }
    let short = |r: &str| r.strip_prefix("refs/heads/").unwrap_or(r).to_string();
    let was = from.0.as_deref().map(short).unwrap_or_else(|| old.clone());
    // Creiamo il branch locale collegato solo dopo aver aggiornato i file.
    let mut created = false;
    let mut finish = || -> Result<(), BranchError> {
        ready(place)?;
        if let Some(remote) = track {
            if head(g) != from || g.text(&["show-ref", "--verify", "--hash", remote]).as_deref() != Some(new) {
                return Err(BranchError::Moved);
            }
            // Con --track Git può creare il branch e poi fallire scrivendo la configurazione.
            // Separiamo i due passi per sapere se il branch da togliere è nostro.
            make(g, &short(full), new)?;
            created = true;
            let link = g.run(&["branch", &format!("--set-upstream-to={remote}"), "--", &short(full)], None)?;
            if !link.ok {
                let text = link.text();
                return Err(if text.contains("could not lock config file") { BranchError::Locked } else { failed(first_line(&text), &text) });
            }
        }
        if let Some(path) = elsewhere(g, full) {
            return Err(BranchError::Elsewhere { name: short(full), path });
        }
        if g.text(&["show-ref", "--verify", "--hash", full]).as_deref() != Some(new) || head(g) != from {
            return Err(BranchError::Moved);
        }
        let out = g.run(&["symbolic-ref", "-m", &format!("checkout: moving from {was} to {}", short(full)), "HEAD", full], None)?;
        if !out.ok {
            return Err(if out.text().contains(".lock") { BranchError::Locked } else { failed(first_line(&out.text()), &out.text()) });
        }
        Ok(())
    };
    if let Err(error) = finish() {
        if created { undo_creation(g, full, new); }
        if !changes.is_empty() {
            let back = g.run(&["read-tree", "-m", "-u", new, &old], None)?;
            if !back.ok {
                return Err(failed("Cambio di branch interrotto: non è stato possibile ripristinare tutti i file. Controlla il repository prima di continuare.", &back.text()));
            }
        }
        return Err(error);
    }
    drop(writing);
    let kept = g.run(&["status", "--porcelain", "-z", "--untracked-files=all", "--ignore-submodules=dirty"], None).is_ok_and(|o| o.ok && !o.stdout.is_empty());
    // Come `git switch`: l'hook riceve il commit di prima, quello nuovo e 1 (cambio di branch); il suo esito non conta.
    let mut hook = process::command(g.top, g.env);
    hook.args(["hook", "run", "--ignore-missing", "post-checkout", "--", &old, new, "1"]);
    let _ = process::run(hook, None, None, |_| {});
    Ok(kept)
}

/// Git verifica sotto blocco il commit da eliminare. Non seguire un riferimento simbolico creato nel frattempo.
fn undo_creation(g: &Git, full: &str, commit: &str) {
    if elsewhere(g, full).is_none() && !g.ok(&["symbolic-ref", "-q", full]) {
        let _ = g.run(&["update-ref", "--no-deref", "-d", full, commit], None);
    }
}

fn behind(g: &Git, name: &str) -> u32 {
    g.text(&["rev-list", "--count", &format!("refs/heads/{name}..{name}@{{upstream}}"), "--"]).and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Altra cartella di lavoro (`git worktree`) in cui il branch è già aperto.
fn elsewhere(g: &Git, full: &str) -> Option<String> {
    let text = g.text(&["worktree", "list", "--porcelain"])?;
    text.split("\n\n").find(|w| w.lines().any(|l| l.strip_prefix("branch ") == Some(full)))
        .and_then(|w| w.lines().find_map(|l| l.strip_prefix("worktree "))).map(str::to_string)
}

/// REQ-258: si ferma se `commit` e i suoi precedenti non sono tutti su un branch.
fn orphans(g: &Git, commit: &str) -> Result<(), BranchError> {
    let range = [commit, "--not", "--branches", "--remotes", "--"];
    let total = g.text(&[&["rev-list", "--count"], &range[..]].concat()).and_then(|n| n.parse().ok()).ok_or_else(|| failed("Impossibile leggere i commit del branch", ""))?;
    if total == 0 {
        return Ok(());
    }
    let text = g.text(&[&["log", "-z", "--format=%h%x00%an%x00%at%x00%s", "-n", "200"], &range[..]].concat()).unwrap_or_default();
    Err(BranchError::Orphans { head: commit.into(), commits: Line::parse(&text), total })
}

fn make(g: &Git, name: &str, from: &str) -> Result<(), BranchError> {
    let out = g.run(&["branch", "--no-track", "--", name, from], None)?;
    if out.ok {
        return Ok(());
    }
    let text = out.text();
    // `a` e `a/b` non possono esistere insieme.
    if let Some(other) = text.split_once("' exists; cannot create").and_then(|(a, _)| a.rsplit_once("refs/heads/")).map(|(_, n)| n) {
        return Err(failed(format!("Non si può creare {name}: esiste già il branch {other}"), &text));
    }
    Err(if text.contains(".lock") { BranchError::Locked } else { failed(first_line(&text), &text) })
}

/// REQ-256, REQ-257: crea il branch `name` dal commit corrente; i file non cambiano.
pub fn create(env: &Env, root: &Path, name: &str, switch: bool) -> Result<(), BranchError> {
    let place = open(root)?;
    ready(&place)?;
    let g = Git { top: &place.top, env };
    if name.starts_with('-') || !g.ok(&["check-ref-format", "--branch", name]) || name == "HEAD" || name.starts_with("@{") {
        return Err(BranchError::Invalid);
    }
    if let Some(name) = existing(&g, name) {
        return Err(BranchError::Exists { name });
    }
    let from = head(&g);
    let Some(commit) = from.1.clone() else {
        return Err(failed("Il repository non ha ancora commit: fai prima un commit", ""));
    };
    make(&g, name, &commit)?;
    if switch {
        let full = format!("refs/heads/{name}");
        let moved = go(&g, &place, from, &full, &commit, None);
        if moved.is_err() {
            undo_creation(&g, &full, &commit);
        }
        moved?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "branch_tests.rs"]
mod tests;
