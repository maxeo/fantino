//! L'indice e le richieste di navigazione vivono nello stesso thread di fondo.
use fantino_core::{files, nav::{self, Index, Lookup, Throttle, Unsaved}};
use serde::{Deserialize, Serialize};
use std::{
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::Relaxed}, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

const SETTLE: Duration = Duration::from_millis(300);
/// Una scansione completa chiesta di continuo, per esempio da un agente che crea file, parte comunque entro 2 s.
const SCAN_LIMIT: Duration = Duration::from_secs(2);
/// Una richiesta aspetta gli aggiornamenti dei file in corso al massimo 1 s (REQ-531, REQ-593).
const WAIT_LIMIT: Duration = Duration::from_secs(1);
const SAVE_DELAY: Duration = Duration::from_secs(1);
const CANCELLED: &str = "Richiesta annullata";
const FAILED: &str = "Errore interno della navigazione: riprova dopo aver salvato il file";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Notice<'a> {
    root: &'a Path,
    progress: Option<[usize; 2]>,
    message: Option<&'a str>,
}

#[derive(Deserialize)]
pub struct Position {
    path: String,
    line: u32,
    column: u32,
}

struct Query {
    /// Numero crescente assegnato all'arrivo del comando: decide quale richiesta è la più recente.
    seq: u64,
    /// Numero dell'interfaccia, per l'annullamento con Esc o con un clic (REQ-531).
    id: u64,
    epoch: u64,
    root: PathBuf,
    since: Instant,
    at: Position,
    unsaved: Unsaved,
    reply: mpsc::Sender<Lookup>,
}

/// L'unica richiesta in attesa. Non passa dal canale, così durante la prima costruzione dell'indice non se ne
/// accumulano: una richiesta più vecchia di quella presente, o sostituita da una più recente, si chiude subito.
#[derive(Default)]
struct Slot(Mutex<Option<Query>>);

impl Slot {
    fn put(&self, query: Query) {
        let mut slot = self.0.lock().unwrap();
        let dropped = match &*slot {
            Some(present) if present.seq > query.seq => Some(query),
            _ => slot.replace(query),
        };
        drop(slot);
        if let Some(q) = dropped {
            let _ = q.reply.send(Lookup::none(CANCELLED));
        }
    }

    fn take_if(&self, keep: impl FnOnce(&Query) -> bool) -> Option<Query> {
        let mut slot = self.0.lock().unwrap();
        if slot.as_ref().is_some_and(keep) { slot.take() } else { None }
    }

    fn cancel_if(&self, cancel: impl FnOnce(&Query) -> bool) {
        if let Some(q) = self.take_if(cancel) {
            let _ = q.reply.send(Lookup::none(CANCELLED));
        }
    }

    fn since(&self) -> Option<Instant> {
        self.0.lock().unwrap().as_ref().map(|q| q.since)
    }
}

enum Work {
    Open(u64, PathBuf),
    Leave,
    Changed(u64, PathBuf, Vec<String>, bool, bool),
    Saved(u64, PathBuf, String),
    /// C'è una richiesta nello slot.
    Wake,
}

pub struct Navigation {
    work: mpsc::Sender<Work>,
    epoch: Arc<AtomicU64>,
    latest: Arc<AtomicU64>,
    slot: Arc<Slot>,
    seq: AtomicU64,
}

impl Navigation {
    pub fn new(app: AppHandle, data: PathBuf, keep: Vec<PathBuf>) -> Self {
        let (work, rx) = mpsc::channel();
        let epoch = Arc::new(AtomicU64::new(0));
        let latest = Arc::new(AtomicU64::new(0));
        let slot = Arc::new(Slot::default());
        let (generation, request, waiting) = (epoch.clone(), latest.clone(), slot.clone());
        thread::spawn(move || {
            nav::prune(&data, &keep);
            run(&app, &data, rx, &generation, &request, &waiting);
        });
        Self { work, epoch, latest, slot, seq: AtomicU64::new(0) }
    }

    pub fn open(&self, root: PathBuf) {
        let epoch = self.epoch.fetch_add(1, Relaxed) + 1;
        let _ = self.work.send(Work::Open(epoch, root));
    }

    pub fn leave(&self) {
        self.epoch.fetch_add(1, Relaxed);
        let _ = self.work.send(Work::Leave);
    }

    pub fn changed(&self, root: &Path, paths: Vec<String>, full: bool, structure: bool) {
        if full || !paths.is_empty() {
            let _ = self.work.send(Work::Changed(self.epoch.load(Relaxed), root.to_path_buf(), paths, full, structure));
        }
    }

    pub fn saved(&self, root: PathBuf, path: &str) {
        if indexed_path(path) {
            let _ = self.work.send(Work::Saved(self.epoch.load(Relaxed), root, path.to_owned()));
        }
    }
}

pub fn indexed_path(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    [".cs", ".cshtml", ".razor", ".csproj"].iter().any(|ext| path.ends_with(ext))
        || path.rsplit('/').next() == Some("directory.build.props")
}

#[tauri::command]
pub fn nav_cancel(nav: State<Navigation>, id: u64) {
    let latest = nav.latest.fetch_max(id, Relaxed).max(id);
    nav.slot.cancel_if(|q| q.id < latest);
}

#[tauri::command]
pub async fn nav_declaration(
    app: State<'_, super::App>, nav: State<'_, Navigation>, root: PathBuf, id: u64, at: Position, unsaved: Unsaved,
) -> Result<Option<Lookup>, String> {
    let seq = nav.seq.fetch_add(1, Relaxed) + 1;
    if app.root().as_ref() != Some(&root) || nav.latest.fetch_max(id, Relaxed) > id {
        return Ok(None);
    }
    files::resolve(&root, &at.path).map_err(|e| e.to_string())?;
    let (reply, result) = mpsc::channel();
    let epoch = nav.epoch.load(Relaxed);
    nav.slot.put(Query { seq, id, epoch, root, since: Instant::now(), at, unsaved, reply });
    nav.work.send(Work::Wake).map_err(|_| "Indice non disponibile")?;
    tauri::async_runtime::spawn_blocking(move || result.recv().ok()).await.map_err(|e| e.to_string())
}

struct Project {
    epoch: u64,
    root: PathBuf,
    dir: PathBuf,
    index: Index,
    listed: Vec<String>,
    changes: Throttle,
    scan_at: Option<Instant>,
    /// Prima richiesta della scansione in attesa, per il limite di `SCAN_LIMIT`.
    scan_from: Option<Instant>,
    save_at: Option<Instant>,
    saved: Vec<String>,
    warned: bool,
}

impl Project {
    fn open(app: &AppHandle, data: &Path, epoch: u64, root: PathBuf, current: &AtomicU64) -> Option<Self> {
        let dir = nav::store_dir(data, &root);
        let cancel = || current.load(Relaxed) != epoch;
        let notify = |progress, message| {
            if !cancel() {
                let _ = app.emit("nav-index", Notice { root: &root, progress, message });
            }
        };
        let listed = files::list(&root);
        let (index, save_at) = match Index::load(&dir, &root) {
            Ok(mut index) => {
                let changed = index.refresh(&listed, &cancel)?;
                (index, (changed > 0).then(Instant::now))
            }
            Err(error) => {
                notify(Some([0, listed.iter().filter(|path| indexed_path(path)).count()]), None);
                let last = std::sync::Mutex::new((0, Instant::now()));
                let progress = |done, total| {
                    let mut last = last.lock().unwrap();
                    if done > last.0 && (done == total || last.1.elapsed() >= Duration::from_millis(60)) {
                        *last = (done, Instant::now());
                        notify(Some([done, total]), None);
                    }
                };
                let built = Index::build(&root, &listed, &cancel, &progress)?;
                let message = (error == nav::LoadError::Invalid).then_some("Indice ricostruito");
                notify(None, message);
                (built, Some(Instant::now()))
            }
        };
        Some(Self {
            epoch, root, dir, index, listed, changes: Throttle::default(), scan_at: None, scan_from: None, save_at,
            saved: vec![], warned: false,
        })
    }

    fn deadline(&self, slot: &Slot) -> Option<Instant> {
        let waiting = slot.since().map(|since| since + WAIT_LIMIT);
        [self.scan_at, self.changes.next(), self.save_at, waiting].into_iter().flatten().min()
    }

    fn scan_later(&mut self, now: Instant) {
        let first = *self.scan_from.get_or_insert(now);
        self.scan_at = Some((now + SETTLE).min(first + SCAN_LIMIT));
    }

    fn matches(&self, epoch: u64, root: &Path) -> bool {
        self.epoch == epoch && self.root == root
    }

    fn file_list_changed(&self, path: &str) -> bool {
        if indexed_path(path) && self.listed.binary_search_by(|p| p.as_str().cmp(path)).is_ok() != self.root.join(path).is_file() {
            return true;
        }
        // Una rinomina o eliminazione può segnalare solo la cartella, anche se il suo nome contiene un punto.
        let prefix = format!("{path}/");
        let first = self.listed.partition_point(|p| p < &prefix);
        self.listed.get(first).is_some_and(|p| p.starts_with(&prefix)) && !self.root.join(path).is_dir()
    }

    /// Scansione completa quando scade; altrimenti i file cambiati, anche mentre la scansione aspetta.
    fn update(&mut self, current: &AtomicU64) {
        let now = Instant::now();
        let cancel = || current.load(Relaxed) != self.epoch;
        let changed = if self.scan_at.is_some_and(|at| at <= now) {
            self.scan_at = None;
            self.scan_from = None;
            self.changes = Throttle::default();
            self.saved.clear();
            self.listed = files::list(&self.root);
            self.index.refresh(&self.listed, &cancel)
        } else {
            let paths = self.changes.due(now);
            self.saved.extend(paths);
            self.saved.sort_unstable();
            self.saved.dedup();
            let paths = std::mem::take(&mut self.saved);
            if paths.is_empty() { None } else { self.index.update(&paths, &cancel) }
        };
        if changed.is_some_and(|n| n > 0) {
            self.save_at = Some(now + SAVE_DELAY);
        }
    }

    fn save(&mut self, app: &AppHandle) {
        if self.save_at.take().is_some() && self.index.save(&self.dir).is_err() && !self.warned {
            self.warned = true;
            let _ = app.emit("nav-index", Notice {
                root: &self.root, progress: None, message: Some("Indice disponibile solo in memoria"),
            });
        }
    }

    /// Risponde all'ultima richiesta quando i file in corso di aggiornamento sono letti, o dopo `WAIT_LIMIT`. Un errore
    /// del motore risponde con un messaggio e non ferma il thread dell'indice.
    fn answer(&self, slot: &Slot, latest: &AtomicU64) {
        let ready = |q: &Query| self.matches(q.epoch, &q.root) && (self.changes.next().is_none() || q.since.elapsed() >= WAIT_LIMIT);
        let Some(Query { id, at, mut unsaved, reply, .. }) = slot.take_if(ready) else { return };
        if id != latest.load(Relaxed) {
            let _ = reply.send(Lookup::none(CANCELLED));
            return;
        }
        unsaved.retain(|p, _| (p == &at.path || self.listed.binary_search(p).is_ok()) && indexed_path(p));
        let index = &self.index;
        let found = panic::catch_unwind(AssertUnwindSafe(|| index.declaration(&at.path, at.line, at.column, &unsaved)));
        let _ = reply.send(found.unwrap_or_else(|_| Lookup::none(FAILED)));
    }
}

fn run(app: &AppHandle, data: &Path, rx: mpsc::Receiver<Work>, current: &AtomicU64, latest: &AtomicU64, slot: &Slot) {
    let mut active: Option<Project> = None;
    loop {
        let received = match active.as_ref().and_then(|p| p.deadline(slot)) {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
        };
        let work = match received {
            Ok(work) => Some(work),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        for work in work.into_iter().chain(rx.try_iter()).take(4096) {
            match work {
                Work::Open(epoch, root) if epoch == current.load(Relaxed) => {
                    if let Some(mut old) = active.take() {
                        old.save(app);
                    }
                    active = Project::open(app, data, epoch, root, current);
                }
                Work::Leave => {
                    if let Some(mut old) = active.take() {
                        old.save(app);
                    }
                }
                Work::Changed(epoch, root, paths, full, structure) => {
                    if let Some(p) = active.as_mut().filter(|p| p.matches(epoch, &root)) {
                        let now = Instant::now();
                        let new_or_removed = structure && paths.iter().any(|path| p.file_list_changed(path));
                        if full || new_or_removed {
                            p.scan_later(now);
                        }
                        for path in paths.iter().filter(|path| indexed_path(path) && p.listed.binary_search(path).is_ok()) {
                            p.changes.touch(path, now);
                        }
                        if p.changes.burst() {
                            p.scan_later(now);
                        }
                    }
                }
                Work::Saved(epoch, root, path) => {
                    if let Some(p) = active.as_mut().filter(|p| p.matches(epoch, &root)) {
                        p.saved.push(path);
                    }
                }
                Work::Wake | Work::Open(..) => {}
            }
        }
        // Una richiesta di un progetto lasciato non avrà risposta; una del progetto che si sta aprendo aspetta.
        slot.cancel_if(|q| q.epoch != current.load(Relaxed));
        if let Some(p) = active.as_mut().filter(|p| p.epoch == current.load(Relaxed)) {
            if panic::catch_unwind(AssertUnwindSafe(|| p.update(current))).is_err() {
                let _ = app.emit("nav-index", Notice { root: &p.root, progress: None, message: Some(FAILED) });
            }
            p.answer(slot, latest);
            if p.save_at.is_some_and(|at| at <= Instant::now()) {
                p.save(app);
            }
        }
    }
}
