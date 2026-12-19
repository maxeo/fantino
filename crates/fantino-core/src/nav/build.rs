//! Costruzione e aggiornamento dell'indice (REQ-528 - REQ-532, REQ-594). L'elenco dei file e i percorsi cambiati
//! arrivano da fuori: l'indice non sorveglia nulla da sé. La lettura dei file non tocca l'indice (`changes`, con `&self`)
//! e si applica dopo in un colpo (`apply`), così chi lo usa da più thread lo blocca solo per poco.
use super::file::{self, Lang, Parsed, State};
use super::index::Index;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Funzione che dice se il lavoro va interrotto.
pub type Cancel<'a> = &'a (dyn Fn() -> bool + Sync);
/// Ogni quanti passi le letture lunghe di un file controllano l'annullamento (REQ-570).
pub(crate) const STOP_EVERY: u32 = 4096;
/// Avanzamento: file letti e file da leggere (REQ-528).
pub type Progress<'a> = &'a (dyn Fn(usize, usize) + Sync);

/// File da leggere vicino al momento del salvataggio: la data potrebbe non distinguere due scritture (REQ-529).
const UNSAFE_WINDOW: u64 = 2_000_000_000;

/// Un file letto: `parsed` è `None` se il contenuto è uguale a quello dell'indice.
type Read = (String, (u64, u64, u64), Lang, State, Option<Parsed>);

/// File letti e rimossi, pronti da applicare all'indice.
#[derive(Debug, Default)]
pub struct Changes {
    read: Vec<Read>,
    removed: Vec<String>,
    /// Elenco completo: i file dell'indice che non ci sono più si tolgono.
    keep: Option<Vec<String>>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.read.is_empty() && self.removed.is_empty() && self.keep.is_none()
    }
    /// File letti di nuovo.
    pub fn count(&self) -> usize {
        self.read.len() + self.removed.len()
    }
}

/// Dimensione e data di modifica in nanosecondi.
fn stat(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    if !m.is_file() {
        return None;
    }
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    Some((m.len(), t))
}

/// Vero per i file fuori indice anche se arrivano nell'elenco: `bin`, `obj`, `.git` (REQ-526).
fn excluded(rel: &str) -> bool {
    rel.split('/').any(|p| crate::files::skipped(std::ffi::OsStr::new(p)))
}

impl Index {
    /// Costruisce l'indice da zero (REQ-528). `None` se interrotto.
    pub fn build(root: &Path, files: &[String], cancel: Cancel, progress: Progress) -> Option<Index> {
        let mut idx = Index::new(root);
        let ch = idx.changes(files, cancel, progress)?;
        idx.apply(ch);
        Some(idx)
    }

    /// Confronta `files` (tutti i file dell'indice, relativi alla root con `/`) con l'indice e legge solo quelli nuovi
    /// o cambiati (REQ-529, REQ-532, REQ-594). `None` se interrotto.
    pub fn changes(&self, files: &[String], cancel: Cancel, progress: Progress) -> Option<Changes> {
        let wanted: Vec<&String> = files.iter().filter(|f| Lang::of(f).is_some() && !excluded(f)).collect();
        let todo: Vec<(&str, Option<(u64, u64)>)> = wanted
            .iter()
            .filter_map(|rel| {
                let st = stat(&self.root.join(rel.as_str()));
                match (self.file(rel), st) {
                    (_, None) => None,
                    (Some(i), Some((size, mtime))) => {
                        let f = &self.files[i as usize];
                        let same = f.size == size && f.mtime == mtime;
                        let risky = mtime.saturating_add(UNSAFE_WINDOW) >= self.saved_at;
                        (!same || risky).then_some((rel.as_str(), Some((size, mtime))))
                    }
                    (None, st) => Some((rel.as_str(), st)),
                }
            })
            .collect();
        let read = self.read_all(&todo, cancel, progress)?;
        Some(Changes { read, removed: vec![], keep: Some(wanted.into_iter().cloned().collect()) })
    }

    /// Rilegge i percorsi cambiati segnalati dalla sorveglianza (REQ-530, REQ-589): un percorso che non esiste più si
    /// toglie, anche come cartella. I file nuovi entrano con `changes` e l'elenco completo, che rispetta `.gitignore`.
    pub fn changes_for(&self, paths: &[String], cancel: Cancel) -> Option<Changes> {
        let mut todo = vec![];
        let mut removed = vec![];
        for rel in paths {
            let rel = rel.trim_matches('/');
            match stat(&self.root.join(rel)) {
                Some(st) if self.file(rel).is_some() => todo.push((rel, Some(st))),
                Some(_) => {}
                None if self.root.join(rel).is_dir() => {}
                None => {
                    let prefix = format!("{rel}/");
                    removed.extend(self.files.iter().filter(|f| *f.path == *rel || f.path.starts_with(&prefix)).map(|f| f.path.to_string()));
                }
            }
        }
        let read = self.read_all(&todo, cancel, &|_, _| {})?;
        Some(Changes { read, removed, keep: None })
    }

    fn read_all(&self, todo: &[(&str, Option<(u64, u64)>)], cancel: Cancel, progress: Progress) -> Option<Vec<Read>> {
        let next = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let out = Mutex::new(Vec::with_capacity(todo.len()));
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16).min(todo.len().max(1));
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    let mut mine = vec![];
                    loop {
                        if cancel() {
                            break;
                        }
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(rel, st)) = todo.get(i) else { break };
                        if let Some(r) = self.read_one(rel, st) {
                            mine.push(r);
                        }
                        progress(done.fetch_add(1, Ordering::Relaxed) + 1, todo.len());
                    }
                    out.lock().unwrap().extend(mine);
                });
            }
        });
        if cancel() {
            return None;
        }
        Some(out.into_inner().unwrap())
    }

    /// Legge un file; `None` se il contenuto non è cambiato rispetto all'indice.
    fn read_one(&self, rel: &str, st: Option<(u64, u64)>) -> Option<Read> {
        let lang = Lang::of(rel)?;
        let path = self.root.join(rel);
        let (size, mtime) = st.or_else(|| stat(&path))?;
        if size > file::MAX_SIZE {
            return Some((rel.to_string(), (size, mtime, 0), lang, State::TooBig, Some(Parsed::default())));
        }
        let bytes = std::fs::read(&path).ok()?;
        let (text, state) = match file::decode(&bytes) {
            Ok(t) => (Some(t), State::Ok),
            Err(s) => (None, s),
        };
        let hash = text.as_deref().map_or_else(|| file::content_hash(&bytes), file::text_hash);
        let size = bytes.len() as u64;
        if let Some(i) = self.file(rel) {
            let f = &self.files[i as usize];
            if f.hash == hash && f.state == state {
                // Stesso contenuto: si aggiornano solo dimensione e data, senza rileggere.
                return Some((rel.to_string(), (size, mtime, hash), lang, state, None));
            }
        }
        let parsed = text.map(|t| file::parse(rel, lang, &t)).unwrap_or_default();
        Some((rel.to_string(), (size, mtime, hash), lang, state, Some(parsed)))
    }

    /// Applica le modifiche lette e ricalcola i collegamenti tra i file. Restituisce quanti file sono entrati,
    /// cambiati o usciti: i file ricontrollati con lo stesso contenuto non contano.
    pub fn apply(&mut self, ch: Changes) -> usize {
        let mut n = 0;
        if let Some(keep) = &ch.keep {
            let keep: std::collections::HashSet<&str> = keep.iter().map(String::as_str).collect();
            let gone: Vec<String> = self.files.iter().filter(|f| !keep.contains(&*f.path)).map(|f| f.path.to_string()).collect();
            for g in gone {
                self.remove(&g);
                n += 1;
            }
        }
        for r in &ch.removed {
            if self.file(r).is_some() {
                self.remove(r);
                n += 1;
            }
        }
        for (rel, meta, lang, state, p) in ch.read {
            match p {
                Some(p) => {
                    self.insert(&rel, meta, lang, state, p);
                    n += 1;
                }
                None => {
                    if let Some(i) = self.file(&rel) {
                        let f = &mut self.files[i as usize];
                        (f.size, f.mtime) = (meta.0, meta.1);
                    }
                }
            }
        }
        self.link();
        n
    }

    /// Comodità per i casi semplici: legge e applica; restituisce i file cambiati.
    pub fn refresh(&mut self, files: &[String], cancel: Cancel) -> Option<usize> {
        let ch = self.changes(files, cancel, &|_, _| {})?;
        Some(self.apply(ch))
    }

    /// Comodità per i casi semplici: rilegge solo i percorsi cambiati.
    pub fn update(&mut self, paths: &[String], cancel: Cancel) -> Option<usize> {
        let ch = self.changes_for(paths, cancel)?;
        Some(self.apply(ch))
    }
}

/// Raccoglie i percorsi cambiati e dice quando rileggerli (REQ-530, REQ-532): un file si rilegge al massimo due volte
/// al secondo e l'ultima versione entra entro un secondo; una raffica di molti file si legge una volta sola, quando si
/// ferma.
#[derive(Debug, Default)]
pub struct Throttle {
    pending: HashMap<String, (Instant, Instant)>,
    last: HashMap<String, Instant>,
    last_event: Option<Instant>,
}

const QUIET: Duration = Duration::from_millis(200);
const MAX_WAIT: Duration = Duration::from_millis(500);
const MIN_GAP: Duration = Duration::from_millis(500);
/// Oltre questo numero di file in attesa si aspetta che la raffica finisca (cambio di branch, pull).
const BURST: usize = 200;

impl Throttle {
    pub fn touch(&mut self, rel: &str, now: Instant) {
        self.pending.entry(rel.to_string()).and_modify(|e| e.1 = now).or_insert((now, now));
        self.last_event = Some(now);
    }

    /// Percorsi da rileggere adesso.
    pub fn due(&mut self, now: Instant) -> Vec<String> {
        if self.pending.len() > BURST {
            if self.last_event.is_some_and(|l| now.duration_since(l) >= MAX_WAIT) {
                self.last.clear();
                return self.pending.drain().map(|(k, _)| k).collect();
            }
            return vec![];
        }
        let ready: Vec<String> = self
            .pending
            .iter()
            .filter(|(k, (first, last))| {
                let settled = now.duration_since(*last) >= QUIET || now.duration_since(*first) >= MAX_WAIT;
                let gap = self.last.get(*k).is_none_or(|t| now.duration_since(*t) >= MIN_GAP);
                settled && gap
            })
            .map(|(k, _)| k.clone())
            .collect();
        for k in &ready {
            self.pending.remove(k);
            self.last.insert(k.clone(), now);
        }
        self.last.retain(|_, t| now.duration_since(*t) < MIN_GAP);
        ready
    }

    /// Più di 200 file in attesa: conviene una scansione completa, con una scadenza massima, invece di aspettare
    /// che la raffica finisca (REQ-532).
    pub fn burst(&self) -> bool {
        self.pending.len() > BURST
    }

    /// Quando chiamare di nuovo `due`, se c'è qualcosa in attesa.
    pub fn next(&self) -> Option<Instant> {
        if self.pending.len() > BURST {
            return self.last_event.map(|l| l + MAX_WAIT);
        }
        self.pending
            .iter()
            .map(|(k, (first, last))| {
                let settled = (*last + QUIET).min(*first + MAX_WAIT);
                self.last.get(k).map_or(settled, |t| settled.max(*t + MIN_GAP))
            })
            .min()
    }
}
