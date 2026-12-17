//! Blame: l'ultimo commit che ha cambiato ogni riga di un file, e i file cambiati in un commit, letti con il git installato.
use crate::git::{self, Change, GitError, Kind};
use crate::text::{self, Decoded, Format};
use serde::Serialize;
use std::{collections::HashMap, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    /// Secondi dal 1970, data dell'autore.
    pub time: i64,
    /// Messaggio completo.
    pub message: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Blame {
    pub commits: Vec<Commit>,
    /// Per ogni riga, dalla prima, l'indice del commit; `None` per le righe non ancora committate.
    pub lines: Vec<Option<u32>>,
}

/// Se per un file si può chiedere il blame (REQ-134).
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Ready,
    /// Nuovo, non ancora in Git o ignorato.
    Untracked,
    NotRepo,
    Missing,
}

pub fn state(root: &Path, rel: &str) -> State {
    match source(root, rel) {
        Ok(Some(_)) => State::Ready,
        Ok(None) | Err(GitError::Failed(_)) => State::Untracked,
        Err(GitError::NotRepo) => State::NotRepo,
        Err(GitError::Missing) => State::Missing,
    }
}

/// Percorso del file nell'ultimo commit: quello attuale o, se è rinominato e non ancora committato, il vecchio.
fn source(root: &Path, rel: &str) -> Result<Option<String>, GitError> {
    crate::files::resolve(root, rel).map_err(|e| GitError::Failed(crate::document::message(&e)))?;
    // I nomi sono percorsi letterali, mai modelli: `*` o `[` non devono trovare altri file.
    if !git::git(root, &["--literal-pathspecs", "ls-tree", "-z", "HEAD", "--", rel])?.is_empty() {
        return Ok(Some(rel.into()));
    }
    let renamed = git::status(root)?.changes.into_iter().find(|c| c.kind == Kind::Renamed && c.path == rel);
    Ok(renamed.and_then(|c| c.old_path))
}

/// Blame del testo della scheda (righe separate da `\n`), anche non salvato: le righe che non sono
/// nell'ultimo commit risultano non committate.
pub fn blame(root: &Path, rel: &str, text: &str, format: &Format) -> Result<Blame, String> {
    let Some(source) = source(root, rel).map_err(String::from)? else { return Err("il file non è in Git".into()) };
    let content = contents(root, rel, text, format);
    let out = git::git_input(root, &["--literal-pathspecs", "blame", "--incremental", "--contents", "-", "--", &source], &content)
        .map_err(String::from)?;
    let (hashes, lines) = parse(&out);
    let messages = messages(root, &hashes);
    let commits = hashes
        .into_iter()
        .map(|h| Commit { message: messages.get(&h.hash).cloned().unwrap_or_default(), ..h })
        .collect();
    Ok(Blame { commits, lines })
}

/// I byte che il salvataggio scriverebbe: stessa codifica e stessi fine riga del file, così le righe
/// non toccate corrispondono a quelle del commit anche con CRLF o Windows-1252.
fn contents(root: &Path, rel: &str, text: &str, format: &Format) -> Vec<u8> {
    let disk = crate::files::resolve(root, rel).ok().and_then(|p| std::fs::read(p).ok());
    let old = disk.and_then(|b| match text::decode(&b) {
        Decoded::Text { text, .. } => Some(text),
        Decoded::Binary => None,
    });
    let full = text::apply_eol(text, old.as_deref(), &format.eol);
    text::encode(&full, format).unwrap_or_else(|_| full.into_bytes())
}

fn is_hash(s: &str) -> bool {
    (7..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Legge `git blame --incremental`: i dati di un commit compaiono solo la prima volta.
fn parse(out: &[u8]) -> (Vec<Commit>, Vec<Option<u32>>) {
    let mut commits: Vec<Commit> = vec![];
    let mut index: HashMap<String, Option<u32>> = HashMap::new();
    let mut lines: Vec<Option<u32>> = vec![];
    let mut current: Option<u32> = None;
    for line in out.split(|b| *b == b'\n') {
        let line = String::from_utf8_lossy(line);
        let mut parts = line.split(' ');
        let first = parts.next().unwrap_or("");
        let numbers: Vec<usize> = parts.clone().filter_map(|p| p.parse().ok()).collect();
        if numbers.len() == 3 && parts.count() == 3 && is_hash(first) && first.len() >= 40 {
            let id = *index.entry(first.to_string()).or_insert_with(|| {
                // Le righe non committate hanno un codice fatto solo di zeri.
                if first.bytes().all(|b| b == b'0') {
                    return None;
                }
                commits.push(Commit { hash: first.to_string(), author: String::new(), time: 0, message: String::new() });
                Some(commits.len() as u32 - 1)
            });
            let (start, count) = (numbers[1].max(1), numbers[2]);
            if lines.len() < start - 1 + count {
                lines.resize(start - 1 + count, None);
            }
            lines[start - 1..start - 1 + count].fill(id);
            current = id;
            continue;
        }
        let Some(c) = current.and_then(|i| commits.get_mut(i as usize)) else { continue };
        if let Some(author) = line.strip_prefix("author ") {
            c.author = author.to_string();
        } else if let Some(time) = line.strip_prefix("author-time ") {
            c.time = time.trim().parse().unwrap_or(0);
        }
    }
    (commits, lines)
}

/// Messaggi completi dei commit, con un solo comando.
fn messages(root: &Path, commits: &[Commit]) -> HashMap<String, String> {
    if commits.is_empty() {
        return HashMap::new();
    }
    let input: String = commits.iter().map(|c| format!("{}\n", c.hash)).collect();
    let Ok(out) = git::git_input(root, &["log", "--no-walk=unsorted", "--stdin", "-z", "--format=%H%n%B"], input.as_bytes()) else {
        return HashMap::new();
    };
    out.split(|b| *b == 0)
        .filter_map(|record| {
            let record = String::from_utf8_lossy(record);
            let (hash, message) = record.trim_start_matches('\n').split_once('\n')?;
            Some((hash.to_string(), message.trim_end().to_string()))
        })
        .collect()
}

pub(crate) fn checked(hash: &str) -> Result<&str, String> {
    if is_hash(hash) { Ok(hash) } else { Err("codice del commit non valido".into()) }
}

/// Versione da cui parte il commit: il primo genitore o, per il primo commit, l'albero vuoto.
fn parent(root: &Path, hash: &str) -> Result<String, String> {
    let id = match git::git(root, &["rev-parse", "--verify", "-q", &format!("{hash}^1")]) {
        Ok(out) => out,
        Err(GitError::Failed(_)) => git::git_input(root, &["hash-object", "-t", "tree", "--stdin"], b"").map_err(String::from)?,
        Err(e) => return Err(e.into()),
    };
    let id = String::from_utf8_lossy(&id).trim().to_string();
    checked(&id).map(str::to_string)
}

/// File cambiati nel commit rispetto al suo primo genitore, come nella vista Modifiche (REQ-132).
pub fn commit_files(root: &Path, hash: &str) -> Result<Vec<Change>, String> {
    let hash = checked(hash)?;
    let base = parent(root, hash)?;
    let out = git::git(root, &["diff", "--relative", "--no-ext-diff", "-M", "-z", "--raw", "--numstat", &base, hash, "--"])
        .map_err(String::from)?;
    Ok(git::parse_diff(&out).into_values().collect())
}

/// Testo del file prima e dopo il commit.
pub fn commit_texts(root: &Path, hash: &str, change: &Change) -> Result<(String, String), String> {
    let hash = checked(hash)?;
    let before = match change.kind {
        Kind::Added => String::new(),
        _ => git::text_at(root, &parent(root, hash)?, change.old_path.as_deref().unwrap_or(&change.path))?,
    };
    let after = if change.kind == Kind::Deleted { String::new() } else { git::text_at(root, hash, &change.path)? };
    Ok((before, after))
}

#[cfg(test)]
#[path = "blame_tests.rs"]
mod tests;
