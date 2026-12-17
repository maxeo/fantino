//! Cronologia dei commit del progetto, di un file o di una cartella (REQ-260 - REQ-272). Un solo `git log` letto man
//! mano: la finestra chiede le righe che mostra, così anche con 100.000 commit la sua memoria non cresce (REQ-299).
use crate::{
    git::GitError,
    process::{self, Env},
};
use serde::{Deserialize, Serialize};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufRead, BufReader, Read},
    ops::Range,
    path::Path,
    process::Child,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, Instant},
};

/// Commit da avere prima di avvisare la finestra la prima volta.
const FIRST: usize = 60;
/// Pausa tra un avviso e l'altro.
const PACE: Duration = Duration::from_millis(120);

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Query {
    /// Tutti i branch, anche remoti, e i tag; altrimenti il branch corrente.
    pub all: bool,
    /// File o cartella a cui restringere l'elenco.
    pub path: Option<String>,
    pub folder: bool,
    /// Parole da trovare in messaggio, autore, email e codice (REQ-264).
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Progress {
    pub count: usize,
    pub done: bool,
    pub error: Option<String>,
}

/// Etichetta di un commit (REQ-263).
#[derive(Debug, PartialEq, Serialize)]
pub struct Label {
    pub kind: &'static str,
    pub name: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub hash: String,
    pub time: i64,
    pub author: String,
    pub subject: String,
    pub labels: Vec<Label>,
    /// Percorso del file in quel commit, nella cronologia di un file.
    pub path: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Details {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub message: String,
}

/// Righe una di seguito all'altra, con i campi separati da zeri: pochi byte per commit oltre al testo.
#[derive(Default)]
struct List {
    bytes: Vec<u8>,
    ends: Vec<u32>,
}

impl List {
    /// Falso se l'elenco è troppo lungo per essere tenuto in memoria.
    fn push(&mut self, fields: &[&[u8]; 6]) -> bool {
        for f in fields {
            self.bytes.extend(*f);
            self.bytes.push(0);
        }
        let Ok(end) = u32::try_from(self.bytes.len()) else { return false };
        self.ends.push(end);
        true
    }

    /// A lettura finita restituisce lo spazio in più preso crescendo.
    fn trim(&mut self) {
        self.bytes.shrink_to_fit();
        self.ends.shrink_to_fit();
    }

    fn record(&self, i: usize) -> &[u8] {
        &self.bytes[if i == 0 { 0 } else { self.ends[i - 1] as usize }..self.ends[i] as usize]
    }
}

struct Shared {
    list: Mutex<List>,
    child: Mutex<Option<Child>>,
    stop: AtomicBool,
}

/// Elenco in lettura o già letto; rilasciandolo Git si ferma.
pub struct History(Arc<Shared>);

impl Drop for History {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::SeqCst);
        if let Some(c) = self.0.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }
}

fn output(env: &Env, root: &Path, args: &[&str]) -> Option<String> {
    let mut c = process::command(root, env);
    c.arg("--no-optional-locks").args(args);
    let o = process::run(c, None, None, |_| {}).ok().filter(|o| o.ok)?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

impl History {
    /// Avvia la lettura; `on` riceve quanti commit ci sono già, fino all'ultimo avviso con `done`.
    pub fn start(env: &Env, root: &Path, query: Query, on: impl Fn(Progress) + Send + 'static) -> History {
        let shared = Arc::new(Shared { list: Mutex::default(), child: Mutex::default(), stop: AtomicBool::default() });
        let (s, env, root) = (shared.clone(), env.clone(), root.to_path_buf());
        thread::spawn(move || {
            let error = read(&s, &env, &root, &query, &on).err();
            s.list.lock().unwrap().trim();
            if !s.stop.load(Ordering::SeqCst) {
                on(Progress { count: s.list.lock().unwrap().ends.len(), done: true, error });
            }
        });
        History(shared)
    }

    pub fn rows(&self, range: Range<usize>) -> Vec<Row> {
        let list = self.0.list.lock().unwrap();
        (range.start..range.end.min(list.ends.len())).map(|i| row(list.record(i))).collect()
    }

    /// Posizione del commit nell'elenco.
    pub fn find(&self, hash: &str) -> Option<usize> {
        let list = self.0.list.lock().unwrap();
        (0..list.ends.len()).find(|i| list.record(*i).starts_with(hash.as_bytes()))
    }
}

fn row(record: &[u8]) -> Row {
    let text = String::from_utf8_lossy(record);
    let f: Vec<&str> = text.split('\0').collect();
    Row {
        hash: f[0].into(), time: f[1].parse().unwrap_or(0), author: f[2].into(), subject: f[3].into(), labels: labels(f[4]),
        path: (!f[5].is_empty()).then(|| f[5].into()),
    }
}

fn labels(decoration: &str) -> Vec<Label> {
    decoration.split(", ").filter_map(|r| {
        let label = |kind, name: &str| Some(Label { kind, name: name.into() });
        if let Some(tag) = r.strip_prefix("tag: refs/tags/") {
            label("tag", tag)
        } else if let Some(local) = r.strip_prefix("refs/heads/") {
            label("local", local)
        } else {
            r.strip_prefix("refs/remotes/").filter(|n| !n.ends_with("/HEAD")).and_then(|n| label("remote", n))
        }
    }).collect()
}

/// %s unisce le righe del primo paragrafo. Da %B teniamo solo la prima riga (REQ-263).
const FORMAT: &str = "--format=%x01%H%x00%at%x00%an%x00%B%x00%D";

fn read(s: &Shared, env: &Env, root: &Path, q: &Query, on: &impl Fn(Progress)) -> Result<(), String> {
    let head = output(env, root, &["rev-parse", "-q", "--verify", "HEAD"]).is_some();
    if !head && !root.ancestors().any(|a| a.join(".git").exists()) {
        return Err(GitError::NotRepo.into());
    }
    if !head && !q.all {
        return Ok(());
    }
    let words: Vec<String> = q.text.to_lowercase().split_whitespace().map(String::from).collect();
    let mut c = process::command(root, env);
    c.args(["--no-optional-locks", "--literal-pathspecs", "-c", "log.follow=false", "-c", "core.quotePath=false", "log", "-z", "--no-color", "--no-show-signature", "--encoding=UTF-8"]);
    c.args(["--decorate=full", "--decorate-refs=refs/heads", "--decorate-refs=refs/remotes", "--decorate-refs=refs/tags"]);
    c.arg(if words.is_empty() { FORMAT.to_string() } else { format!("{FORMAT}%x00%ae") });
    let file = q.path.is_some() && !q.folder;
    if file {
        c.args(["--follow", "--name-status", "--relative", "--no-ext-diff"]);
    }
    if q.all {
        c.args(["--branches", "--remotes", "--tags"]);
    }
    if head {
        c.arg("HEAD");
    }
    c.arg("--").args(&q.path);
    let mut child = process::spawn(&mut c, None).map_err(|e| crate::document::message(&e))?;
    let (out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let errors = thread::spawn(move || {
        let mut t = vec![];
        let _ = err.read_to_end(&mut t);
        String::from_utf8_lossy(&t).trim().to_string()
    });
    {
        let mut slot = s.child.lock().unwrap();
        *slot = Some(child);
        // Chiesto mentre partiva.
        if s.stop.load(Ordering::SeqCst) {
            let _ = slot.as_mut().unwrap().kill();
        }
    }
    let mut parser = Parser { fields: vec![], count: if words.is_empty() { 5 } else { 6 }, path: vec![], paths_left: 0, words };
    let mut reader = BufReader::with_capacity(1 << 16, out);
    let mut token = vec![];
    let (mut told, mut last) = (0, Instant::now());
    let mut complete = true;
    loop {
        token.clear();
        let n = reader.read_until(0, &mut token).map_err(|e| crate::document::message(&e))?;
        if token.last() == Some(&0) {
            token.pop();
        }
        // Un commit è completo quando comincia il successivo: dopo i campi può avere il percorso del file.
        if n == 0 || (parser.full() && parser.paths_left == 0 && token.first() == Some(&1)) {
            complete &= parser.finish(&mut s.list.lock().unwrap());
            if n == 0 || !complete {
                break;
            }
            let count = s.list.lock().unwrap().ends.len();
            if count > told && ((told == 0 && count >= FIRST) || last.elapsed() >= PACE) {
                (told, last) = (count, Instant::now());
                on(Progress { count, ..Progress::default() });
            }
        }
        parser.add(&token);
    }
    let mut child = s.child.lock().unwrap().take().unwrap();
    if !complete {
        let _ = child.kill();
    }
    let ok = child.wait().is_ok_and(|e| e.success());
    let text = errors.join().unwrap_or_default();
    if ok || !complete || s.stop.load(Ordering::SeqCst) { Ok(()) } else { Err(text) }
}

struct Parser {
    fields: Vec<Vec<u8>>,
    /// Campi di un commit nel formato chiesto.
    count: usize,
    /// Ultimo percorso scritto dopo i campi: quello del file in quel commit.
    path: Vec<u8>,
    paths_left: usize,
    words: Vec<String>,
}

impl Parser {
    fn full(&self) -> bool {
        self.fields.len() == self.count
    }

    fn add(&mut self, token: &[u8]) {
        if !self.full() {
            let t = if self.fields.is_empty() { token.strip_prefix(b"\x01").unwrap_or(token) } else { token };
            self.fields.push(t.to_vec());
        } else if self.paths_left > 0 {
            self.paths_left -= 1;
            self.path = token.to_vec();
        } else if !token.is_empty() {
            // Solo lo stato ha il prefisso di Git. Anche il nome può iniziare con un carattere di controllo.
            self.paths_left = match token.strip_prefix(b"\n").unwrap_or(token).first() {
                Some(b'R' | b'C') => 2,
                _ => 1,
            };
        }
    }

    /// Aggiunge il commit letto se contiene tutte le parole cercate.
    fn finish(&mut self, list: &mut List) -> bool {
        let found = self.full() && {
            let has = |w: &String| [0, 2, 5, 3].iter().any(|i| String::from_utf8_lossy(&self.fields[*i]).to_lowercase().contains(w));
            self.words.iter().all(has)
        };
        let fit = !found || {
            let f = &self.fields;
            let subject = f[3].split(|b| matches!(b, b'\r' | b'\n')).next().unwrap();
            list.push(&[&f[0], &f[1], &f[2], subject, &f[4], &self.path])
        };
        self.fields.clear();
        self.path.clear();
        fit
    }
}

pub fn details(env: &Env, root: &Path, hash: &str) -> Result<Details, String> {
    let hash = crate::blame::checked(hash)?;
    let text = output(env, root, &["log", "-1", "--no-show-signature", "--encoding=UTF-8", "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%B", hash, "--"])
        .ok_or("Il commit non esiste più")?;
    let f: Vec<&str> = text.splitn(6, '\0').collect();
    if f.len() < 6 {
        return Err("Impossibile leggere il commit".into());
    }
    Ok(Details {
        hash: f[0].into(), parents: f[1].split_whitespace().map(String::from).collect(), author: f[2].into(), email: f[3].into(),
        time: f[4].parse().unwrap_or(0), message: f[5].trim_end().into(),
    })
}

/// Impronta di HEAD, dei branch e dei tag: se non cambia l'elenco è ancora giusto (REQ-270).
pub fn stamp(env: &Env, root: &Path) -> String {
    let mut h = DefaultHasher::new();
    output(env, root, &["rev-parse", "-q", "--verify", "HEAD"]).hash(&mut h);
    output(env, root, &["symbolic-ref", "-q", "HEAD"]).hash(&mut h);
    output(env, root, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads", "refs/remotes", "refs/tags"]).hash(&mut h);
    format!("{:x}", h.finish())
}

/// Il file o la cartella è nell'ultimo commit (REQ-269).
pub fn committed(env: &Env, root: &Path, rel: &str) -> bool {
    output(env, root, &["cat-file", "-e", &format!("HEAD:./{rel}")]).is_some()
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
