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

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub hash: String,
    pub author: String,
    /// Secondi, data dell'autore.
    pub time: i64,
    pub subject: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub branch: String,
    pub remote: String,
    /// Branch di destinazione sul remoto.
    pub target: String,
    /// Il branch remoto non esiste ancora: dopo il push diventa il branch remoto collegato (REQ-242).
    pub new: bool,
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

/// Destinazione e commit da inviare. `remote`: remoto scelto nella finestra quando non è deciso dalla configurazione.
pub fn plan(env: &Env, root: &Path, remote: Option<&str>) -> Result<Plan, PushError> {
    let place = repo::locate(root).ok_or_else(|| PushError::Failed { message: "Il progetto non è sotto Git".into(), details: String::new() })?;
    if let Some(name) = repo::operation(&place.git_dir) {
        return Err(PushError::Operation { name: name.into() });
    }
    let branch = git(env, root, &["symbolic-ref", "-q", "--short", "HEAD"]).ok_or(PushError::Detached)?;
    let mut remotes: Vec<String> = git(env, root, &["remote"]).unwrap_or_default().lines().map(str::to_string).collect();
    remotes.sort();
    if remotes.is_empty() {
        return Err(PushError::NoRemotes);
    }
    let config = |k: &str| git(env, root, &["config", "--get", &format!("branch.{branch}.{k}")]);
    let linked = config("remote").filter(|r| remotes.contains(r));
    let merge = config("merge").and_then(|m| m.strip_prefix("refs/heads/").map(str::to_string));
    let tracking = git(env, root, &["rev-parse", "-q", "--verify", "--symbolic-full-name", &format!("{branch}@{{upstream}}")]);
    let local = format!("refs/heads/{branch}");
    let (remote, target, new, choose, range) = match (linked, merge, tracking) {
        (Some(r), Some(m), Some(t)) => (r, m, false, false, vec![format!("{t}..{local}")]),
        // Collegato a un branch remoto che non c'è più: lo si ricrea.
        (Some(r), Some(m), None) => { let not = format!("--remotes={r}"); (r, m, true, false, vec![local.clone(), "--not".into(), not]) }
        _ => {
            let choose = !remotes.iter().any(|r| r == "origin") && remotes.len() > 1;
            let r = match remote {
                Some(r) if remotes.iter().any(|x| x == r) => r.to_string(),
                _ if remotes.iter().any(|r| r == "origin") => "origin".into(),
                _ => remotes[0].clone(),
            };
            let not = format!("--remotes={r}");
            (r, branch.clone(), true, choose, vec![local.clone(), "--not".into(), not])
        }
    };
    let mut log = vec!["log", "-z", "--format=%h%x00%an%x00%at%x00%s", "-n", "200"];
    log.extend(range.iter().map(String::as_str));
    let text = git(env, root, &log).unwrap_or_default();
    let f: Vec<&str> = text.split('\0').collect();
    let commits = f.chunks_exact(4).map(|c| Line { hash: c[0].into(), author: c[1].into(), time: c[2].parse().unwrap_or(0), subject: c[3].into() }).collect();
    let mut count = vec!["rev-list", "--count"];
    count.extend(range.iter().map(String::as_str));
    let total = git(env, root, &count).and_then(|n| n.parse().ok()).unwrap_or(0);
    let behind = match new {
        false => git(env, root, &["rev-list", "--count", &format!("{local}..{branch}@{{upstream}}")]).and_then(|n| n.parse().ok()).unwrap_or(0),
        true => 0,
    };
    Ok(Plan { branch, remote, target, new, choose, remotes, commits, total, behind })
}

/// Invia `branch` a `target` su `remote`. `progress`: percentuale della scrittura degli oggetti.
pub fn push(env: &Env, root: &Path, p: &Plan, cancel: &Cancel, mut progress: impl FnMut(u8)) -> Result<(), PushError> {
    let mut c = process::command(root, env);
    // I messaggi da riconoscere sono in lingua C; il push non è mai forzato.
    c.env("LC_ALL", "C").env("GIT_TERMINAL_PROMPT", "0");
    c.args(["push", "--porcelain", "--progress"]);
    if p.new {
        c.arg("--set-upstream");
    }
    c.arg(&p.remote).arg(format!("refs/heads/{}:refs/heads/{}", p.branch, p.target));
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
        if summary.starts_with("[rejected]") {
            return Err(PushError::Behind { details });
        }
        let reason = summary.split_once('(').map(|(_, r)| r.trim_end_matches(')')).unwrap_or(summary);
        return Err(PushError::Rejected { reason: reason.to_string(), details });
    }
    if out.ok {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let has = |words: &[&str]| words.iter().any(|w| err.contains(w));
    if has(&["Authentication failed", "Permission denied", "Access denied", "returned error: 401", "returned error: 403", "could not read Username", "could not read Password"]) {
        return Err(PushError::Denied { details });
    }
    if has(&[".lock': File exists", "cannot lock ref", "Unable to create"]) && err.contains(".lock") {
        return Err(PushError::Locked);
    }
    const UNREACHABLE: [&str; 11] = [
        "Could not resolve", "Failed to connect", "Connection refused", "Connection timed out", "timed out", "unable to access",
        "does not appear to be a git repository", "Could not read from remote repository", "No route to host", "Network is unreachable", "not found",
    ];
    if has(&UNREACHABLE) {
        let reason = err.lines().map(str::trim).find(|l| UNREACHABLE.iter().any(|w| l.contains(w))).unwrap_or("");
        return Err(PushError::Unreachable { reason: first_line(reason), details });
    }
    Err(PushError::Failed { message: first_line(&details), details })
}

#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
