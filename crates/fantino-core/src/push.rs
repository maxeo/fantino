//! Push del branch corrente verso il branch remoto collegato, mai forzato (REQ-241 - REQ-248). Gli esiti si
//! riconoscono dall'uscita `--porcelain` e dai messaggi di Git in lingua C, uguali qualunque sia la lingua di Git.
use crate::{
    commit::first_line,
    process::{self, Cancel, Env, Output},
    repo,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Quanti commit mostra la finestra «Push» (REQ-241).
pub const SHOWN: usize = 200;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub hash: String,
    pub author: String,
    /// Secondi, data dell'autore.
    pub time: i64,
    pub subject: String,
}

impl Line {
    /// Da `git log -z --format=%h%x00%an%x00%at%x00%s`.
    pub fn parse(text: &str) -> Vec<Line> {
        let f: Vec<&str> = text.split('\0').collect();
        f.chunks_exact(4).map(|c| Line { hash: c[0].into(), author: c[1].into(), time: c[2].parse().unwrap_or(0), subject: c[3].into() }).collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub head: String,
    /// Impronta degli URL di push, senza trasferire eventuali credenziali alla finestra.
    pub destination: String,
    pub branch: String,
    pub remote: String,
    /// Branch di destinazione sul remoto.
    pub target: String,
    /// Il branch remoto non esiste ancora: dopo il push diventa il branch remoto collegato (REQ-242).
    pub new: bool,
    pub link: bool,
    /// Più remoti e nessuno chiamato `origin`: la finestra fa scegliere il remoto.
    pub choose: bool,
    pub remotes: Vec<String>,
    pub commits: Vec<Line>,
    /// Commit da inviare, anche oltre quelli mostrati.
    pub total: usize,
    /// Commit da ricevere: il push sarà rifiutato (REQ-243).
    pub behind: usize,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PushError {
    NoRemotes,
    Detached,
    Operation { name: String },
    /// REQ-244: il remoto ha commit che il branch non ha.
    Behind { details: String },
    /// REQ-244: rifiutato dal remoto per un altro motivo.
    Rejected { reason: String, details: String },
    /// REQ-248.
    Unreachable { reason: String, details: String },
    /// REQ-204.
    Denied { details: String },
    Cancelled,
    Locked,
    Failed { message: String, details: String },
}

fn git(env: &Env, root: &Path, args: &[&str]) -> Option<String> {
    let mut c = process::command(root, env);
    c.args(args);
    let o = process::run(c, None, None, |_| {}).ok().filter(|o| o.ok)?;
    Some(String::from_utf8_lossy(&o.stdout).trim_end().to_string())
}

fn failed(message: &str) -> PushError {
    PushError::Failed { message: message.into(), details: String::new() }
}

fn destination(env: &Env, root: &Path, remote: &str) -> Result<String, PushError> {
    use std::{hash::{BuildHasher, RandomState}, sync::LazyLock};
    static KEY: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    let urls = git(env, root, &["remote", "get-url", "--push", "--all", "--", remote])
        .ok_or_else(|| failed("Impossibile leggere la destinazione del push"))?;
    Ok(format!("{:x}", KEY.hash_one(urls)))
}

/// Destinazione e commit da inviare. `remote`: remoto scelto nella finestra quando non è deciso dalla configurazione.
pub fn plan(env: &Env, root: &Path, remote: Option<&str>) -> Result<Plan, PushError> {
    let place = repo::locate(root).ok_or_else(|| PushError::Failed { message: "Il progetto non è sotto Git".into(), details: String::new() })?;
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(PushError::Operation { name: name.into() });
    }
    let branch = git(env, root, &["symbolic-ref", "-q", "HEAD"])
        .and_then(|b| b.strip_prefix("refs/heads/").map(str::to_owned)).ok_or(PushError::Detached)?;
    let mut remotes: Vec<String> = git(env, root, &["remote"]).unwrap_or_default().lines().map(str::to_string).collect();
    remotes.sort();
    if remotes.is_empty() {
        return Err(PushError::NoRemotes);
    }
    let config = |k: &str| git(env, root, &["config", "--get", &format!("branch.{branch}.{k}")]);
    let head = git(env, root, &["rev-parse", "--verify", "HEAD"]).ok_or_else(|| failed("Non ci sono commit da inviare"))?;
    let push_remote = config("pushRemote").or_else(|| git(env, root, &["config", "--get", "remote.pushDefault"]));
    let linked = config("remote");
    if push_remote.as_ref().is_some_and(|r| !remotes.contains(r)) || (push_remote.is_none() && linked.as_deref() == Some(".")) {
        return Err(failed("Il branch non ha una destinazione di push remota valida"));
    }
    let merge = config("merge").and_then(|m| m.strip_prefix("refs/heads/").map(str::to_string));
    let linked = linked.filter(|r| remotes.contains(r) || r == ".");
    let link = linked.is_none() || merge.is_none();
    let choose = link && push_remote.is_none() && !remotes.iter().any(|r| r == "origin") && remotes.len() > 1;
    let remote = push_remote.or_else(|| linked.clone().filter(|_| !link))
        .or_else(|| remote.filter(|r| choose && remotes.iter().any(|x| x == r)).map(str::to_owned))
        .or_else(|| remotes.iter().find(|r| *r == "origin").cloned()).unwrap_or_else(|| remotes[0].clone());
    // Un remoto di pubblicazione diverso da quello di lettura non deve sostituire il collegamento per il pull.
    let upstream = linked.as_ref() == Some(&remote) && !link
        && git(env, root, &["config", "--get", "push.default"]).as_deref() != Some("current");
    let target = if upstream { merge.unwrap() } else { branch.clone() };
    let tracking = if upstream {
        git(env, root, &["rev-parse", "-q", "--verify", "--symbolic-full-name", "@{upstream}"])
    } else {
        let name = format!("refs/remotes/{remote}/{target}");
        git(env, root, &["show-ref", "--verify", "--hash", &name]).map(|_| name)
    };
    let new = tracking.is_none();
    let range = match &tracking {
        Some(t) => vec![format!("{t}..{head}")],
        None => vec![head.clone(), "--not".into(), format!("--remotes={remote}")],
    };
    let mut log = vec!["log", "-z", "--format=%h%x00%an%x00%at%x00%s", "-n", "200"];
    log.extend(range.iter().map(String::as_str));
    log.push("--");
    let text = git(env, root, &log).ok_or_else(|| failed("Impossibile leggere i commit da inviare"))?;
    let commits = Line::parse(&text);
    let mut count = vec!["rev-list", "--count"];
    count.extend(range.iter().map(String::as_str));
    count.push("--");
    let total = git(env, root, &count).and_then(|n| n.parse().ok()).ok_or_else(|| failed("Impossibile contare i commit da inviare"))?;
    let behind = match tracking {
        Some(t) => git(env, root, &["rev-list", "--count", &format!("{head}..{t}"), "--"])
            .and_then(|n| n.parse().ok()).ok_or_else(|| failed("Impossibile contare i commit da ricevere"))?,
        None => 0,
    };
    let destination = destination(env, root, &remote)?;
    Ok(Plan { head, destination, link, branch, remote, target, new, choose, remotes, commits, total, behind })
}

/// Invia `branch` a `target` su `remote`. `progress`: percentuale della scrittura degli oggetti.
pub fn push(env: &Env, root: &Path, p: &Plan, cancel: &Cancel, mut progress: impl FnMut(u8)) -> Result<(), PushError> {
    if cancel.cancelled() { return Err(PushError::Cancelled); }
    let now = plan(env, root, Some(&p.remote))?;
    if now.head != p.head || now.branch != p.branch || now.remote != p.remote || now.target != p.target
        || now.link != p.link || now.new != p.new || now.destination != p.destination || now.behind != p.behind || now.total != p.total {
        return Err(failed("Il branch, i commit o la destinazione sono cambiati. Riapri la finestra Push."));
    }
    let mut c = process::command(root, env);
    // I messaggi da riconoscere sono in lingua C; il push non è mai forzato.
    c.env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0");
    c.args(["push", "--porcelain", "--progress"]);
    if p.link {
        c.arg("--set-upstream");
    }
    let source = if p.link { format!("refs/heads/{}", p.branch) } else { p.head.clone() };
    c.arg("--").arg(&p.remote).arg(format!("{source}:refs/heads/{}", p.target));
    let out = process::run(c, None, Some(cancel), |l| {
        if let Some(n) = l.strip_prefix("Writing objects:").and_then(|r| r.trim_start().split('%').next()).and_then(|n| n.trim().parse().ok()) {
            progress(n);
        }
    });
    if cancel.cancelled() {
        return Err(PushError::Cancelled);
    }
    let out = out.map_err(|e| PushError::Failed { message: format!("git non disponibile: {}", crate::document::message(&e)), details: String::new() })?;
    classify(&out)
}

/// Esito del push dall'uscita di Git.
pub fn classify(out: &Output) -> Result<(), PushError> {
    let details = out.text();
    // `!` nella colonna del segno: il riferimento è stato rifiutato.
    for l in String::from_utf8_lossy(&out.stdout).lines() {
        let mut f = l.split('\t');
        if f.next() != Some("!") {
            continue;
        }
        let summary = f.nth(1).unwrap_or("");
        if matches!(summary, "[rejected] (non-fast-forward)" | "[rejected] (fetch first)") {
            return Err(PushError::Behind { details });
        }
        let reason = summary.split_once('(').map(|(_, r)| r.trim_end_matches(')')).unwrap_or(summary);
        return Err(PushError::Rejected { reason: reason.to_string(), details });
    }
    if out.ok {
        return Ok(());
    }
    match trouble(&String::from_utf8_lossy(&out.stderr)) {
        Some(Trouble::Denied) => Err(PushError::Denied { details }),
        Some(Trouble::Locked) => Err(PushError::Locked),
        Some(Trouble::Unreachable(reason)) => Err(PushError::Unreachable { reason, details }),
        None => Err(PushError::Failed { message: first_line(&details), details }),
    }
}

/// Motivi comuni a fetch, pull e push, dai messaggi di Git in lingua C.
#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// REQ-204.
    Denied,
    /// REQ-197.
    Locked,
    /// REQ-248, con la riga del motivo.
    Unreachable(String),
}

pub fn trouble(err: &str) -> Option<Trouble> {
    let has = |words: &[&str]| words.iter().any(|w| err.contains(w));
    if has(&["Authentication failed", "Permission denied", "Access denied", "returned error: 401", "returned error: 403", "could not read Username", "could not read Password"]) {
        return Some(Trouble::Denied);
    }
    if has(&[".lock': File exists", "cannot lock ref", "Unable to create"]) && err.contains(".lock") {
        return Some(Trouble::Locked);
    }
    const UNREACHABLE: [&str; 11] = [
        "Could not resolve", "Failed to connect", "Connection refused", "Connection timed out", "timed out", "unable to access",
        "does not appear to be a git repository", "Could not read from remote repository", "No route to host", "Network is unreachable", "not found",
    ];
    has(&UNREACHABLE).then(|| {
        let reason = err.lines().map(str::trim).find(|l| UNREACHABLE.iter().any(|w| l.contains(w))).unwrap_or("");
        Trouble::Unreachable(first_line(reason))
    })
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
