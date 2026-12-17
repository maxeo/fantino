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
    process::{Child, Command},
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
    /// File e cartelle a cui restringere l'elenco; vuoto per il progetto intero.
    pub paths: Vec<String>,
    /// Falso se `paths` è un solo file: allora si segue tra i cambi di nome.
    pub folder: bool,
    /// Righe di quel file a cui restringere l'elenco (REQ-425).
    pub lines: Option<Lines>,
    /// Parole da trovare in messaggio, autore, email e codice (REQ-264).
    pub text: String,
}

/// Righe `from`-`to` di un file nel commit `rev`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Lines {
    pub rev: String,
    pub from: usize,
    pub to: usize,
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
    /// Prima riga cambiata, nella cronologia di una selezione.
    pub line: Option<usize>,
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
    fn push(&mut self, fields: &[&[u8]; 7]) -> bool {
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
        path: (!f[5].is_empty()).then(|| f[5].into()), line: f[6].parse().ok(),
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
const FORMAT: &str = "%x01%H%x00%at%x00%an%x00%B%x00%D";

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
    // Le differenze delle righe finiscono dove comincia il commit successivo: uno zero le separa.
    let start = if q.lines.is_some() { "%x00" } else { "" };
    c.arg(format!("--format={start}{FORMAT}{}", if words.is_empty() { "" } else { "%x00%ae" }));
    if let (Some(l), Some(path)) = (&q.lines, q.paths.first()) {
        let (path, from, to) = moved(env, root, path, l).ok_or("Le righe scelte non ci sono più nell'ultimo commit")?;
        c.args(["--relative", "--no-ext-diff", "--no-textconv", "--src-prefix=a/", "--dst-prefix=b/", &format!("-L{from},{to}:{path}"), "HEAD", "--"]);
        return run(s, c, words, true, on);
    }
    if q.paths.len() == 1 && !q.folder {
        c.args(["--follow", "--name-status", "--relative", "--no-ext-diff"]);
    }
    if q.all {
        c.args(["--branches", "--remotes", "--tags"]);
    }
    if head {
        c.arg("HEAD");
    }
    c.arg("--").args(&q.paths);
    run(s, c, words, false, on)
}

/// Legge l'uscita di `git log` man mano che arriva.
fn run(s: &Shared, mut c: Command, words: Vec<String>, patch: bool, on: &impl Fn(Progress)) -> Result<(), String> {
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
    let mut parser = Parser { fields: vec![], count: if words.is_empty() { 5 } else { 6 }, path: vec![], paths_left: 0, line: None, patch, words };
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
    /// Prima riga cambiata, se dopo i campi ci sono le differenze di una selezione.
    line: Option<usize>,
    patch: bool,
    words: Vec<String>,
}

impl Parser {
    fn full(&self) -> bool {
        self.fields.len() == self.count
    }

    fn add(&mut self, token: &[u8]) {
        if !self.full() {
            if self.patch && self.fields.is_empty() && token.is_empty() {
                return;
            }
            let t = if self.fields.is_empty() { token.strip_prefix(b"\x01").unwrap_or(token) } else { token };
            self.fields.push(t.to_vec());
        } else if self.patch {
            if self.path.is_empty() {
                (self.path, self.line) = changed(token);
            }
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
            let line = self.line.map(|n| n.to_string()).unwrap_or_default();
            list.push(&[&f[0], &f[1], &f[2], subject, &f[4], &self.path, line.as_bytes()])
        };
        self.fields.clear();
        self.path.clear();
        self.line = None;
        fit
    }
}

/// Percorso e prima riga di differenze scritte da Git; un percorso tra virgolette, con caratteri speciali, non si usa.
fn changed(patch: &[u8]) -> (Vec<u8>, Option<usize>) {
    let mut lines = patch.split(|b| *b == b'\n');
    // Un percorso con spazi è seguito da una tabulazione.
    let path = lines.find_map(|l| l.strip_prefix(b"+++ b/")).map(|p| p.strip_suffix(b"\t").unwrap_or(p));
    // Con `-L` le differenze cominciano dalla prima riga scelta, anche se quella non è cambiata.
    let line = lines.find_map(|l| hunk(&String::from_utf8_lossy(l))).map(|h| (h.2 + lines.take_while(|l| l.first() == Some(&b' ')).count()).max(1));
    path.map_or_else(Default::default, |p| (p.to_vec(), line))
}

/// `@@ -a,b +c,d @@`
fn hunk(line: &str) -> Option<(usize, usize, usize, usize)> {
    let mut parts = line.strip_prefix("@@ -")?.split(' ');
    let mut pair = |prefix: &str| {
        let t = parts.next()?.strip_prefix(prefix)?;
        let (at, n) = t.split_once(',').unwrap_or((t, "1"));
        Some((at.parse().ok()?, n.parse().ok()?))
    };
    let (a, b) = pair("")?;
    let (c, d) = pair("+")?;
    Some((a, b, c, d))
}

fn diff(env: &Env, root: &Path, old: &str, new: &str) -> Option<String> {
    output(env, root, &["-c", "core.quotePath=false", "diff", "--no-ext-diff", "--no-textconv", "--no-color", "-U0", old, new])
}

/// Righe del testo di prima che corrispondono a `from`-`to` di quello di dopo; niente se sono tutte nuove.
fn old_lines(diff: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let hunks: Vec<_> = diff.lines().filter_map(hunk).collect();
    let place = |n: usize, start: bool| {
        let (mut added, mut removed) = (0, 0);
        for &(a, b, c, d) in &hunks {
            if d > 0 && (c..c + d).contains(&n) {
                // Di una parte cambiata valgono tutte le righe di prima; una solo aggiunta sta dopo la riga `a`.
                return if start { a + usize::from(b == 0) } else { (a + b).saturating_sub(usize::from(b > 0)) };
            }
            if if d > 0 { c + d <= n } else { c < n } {
                (added, removed) = (added + d, removed + b);
            }
        }
        n + removed - added
    };
    let (first, last) = (place(from, true), place(to, false));
    (first <= last && last > 0).then_some((first, last))
}

/// Percorso e righe nell'ultimo commit di quelle scelte in `l.rev`, anche se intanto il file ha cambiato nome.
fn moved(env: &Env, root: &Path, path: &str, l: &Lines) -> Option<(String, usize, usize)> {
    let rev = crate::blame::checked(&l.rev).ok()?;
    if output(env, root, &["rev-parse", "HEAD"])?.trim() == rev {
        return Some((path.into(), l.from, l.to));
    }
    // Un nome tolto e poi ripreso può essere di un altro file: allora si seguono le rinomine, un commit alla volta.
    let range = format!("{rev}..HEAD");
    let left = output(env, root, &["log", "-1", "--no-renames", "--diff-filter=D", "--format=%H", &range, "--", path])?;
    let now = if left.trim().is_empty() && committed(env, root, path) { path.to_string() } else if let Some(now) = renamed(env, root, path, &range) { now } else {
        let renamed = output(env, root, &["diff", "--no-ext-diff", "-M", "--diff-filter=R", "--name-status", "--relative", "-z", rev, "HEAD", "--"])?;
        let names: Vec<&str> = renamed.split('\0').collect();
        names.chunks_exact(3).find(|c| c[1] == path)?[2].to_string()
    };
    let (from, to) = old_lines(&diff(env, root, &format!("HEAD:./{now}"), &format!("{rev}:./{path}"))?, l.from, l.to)?;
    Some((now, from, to))
}

/// Ultimo nome di `path` seguendo le rinomine dei commit di `range`.
fn renamed(env: &Env, root: &Path, path: &str, range: &str) -> Option<String> {
    let all = output(env, root, &["log", "--reverse", "--topo-order", "--no-ext-diff", "-M", "--diff-filter=R", "--name-status", "--relative", "-z", "--format=", range, "--"])?;
    let names: Vec<&str> = all.split('\0').map(|n| n.trim_start_matches('\n')).filter(|n| !n.is_empty()).collect();
    let now = names.chunks_exact(3).fold(path, |now, c| if c[1] == now { c[2] } else { now });
    (now != path && committed(env, root, now)).then(|| now.into())
}

/// Righe dell'ultimo commit che corrispondono a quelle scelte nel file su disco (REQ-425); `old` è il nome nel commit.
pub fn lines(env: &Env, root: &Path, old: &str, path: &str, from: usize, to: usize) -> Result<Option<Lines>, String> {
    let rev = output(env, root, &["rev-parse", "-q", "--verify", "HEAD"]).ok_or("Nessun commit")?.trim().to_string();
    let d = diff(env, root, &format!("{rev}:./{old}"), &format!("./{path}")).ok_or("Impossibile confrontare il file con l'ultimo commit")?;
    Ok(old_lines(&d, from, to).map(|(from, to)| Lines { rev, from, to }))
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
