//! L'indice e le richieste di navigazione vivono nello stesso thread di fondo.
use fantino_core::{files, nav::{self, Index, Lookup, Throttle, Unsaved}};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

const SETTLE: Duration = Duration::from_millis(300);
const SAVE_DELAY: Duration = Duration::from_secs(1);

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
    id: u64,
    at: Position,
    unsaved: Unsaved,
    reply: mpsc::Sender<Lookup>,
}

enum Work {
    Open(u64, PathBuf),
    Leave,
    Changed(u64, PathBuf, Vec<String>, bool, bool),
    Saved(u64, PathBuf, String),
    Query(u64, PathBuf, Query),
}

pub struct Navigation {
    work: mpsc::Sender<Work>,
    epoch: Arc<AtomicU64>,
    latest: Arc<AtomicU64>,
}

impl Navigation {
    pub fn new(app: AppHandle, data: PathBuf, keep: Vec<PathBuf>) -> Self {
        let (work, rx) = mpsc::channel();
        let epoch = Arc::new(AtomicU64::new(0));
        let latest = Arc::new(AtomicU64::new(0));
        let (generation, request) = (epoch.clone(), latest.clone());
        thread::spawn(move || {
            nav::prune(&data, &keep);
            run(&app, &data, rx, &generation, &request);
        });
        Self { work, epoch, latest }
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
    nav.latest.fetch_max(id, Relaxed);
}

#[tauri::command]
pub async fn nav_declaration(
    app: State<'_, super::App>, nav: State<'_, Navigation>, root: PathBuf, id: u64, at: Position, unsaved: Unsaved,
) -> Result<Option<Lookup>, String> {
    if app.root().as_ref() != Some(&root) || nav.latest.fetch_max(id, Relaxed) > id {
        return Ok(None);
    }
    files::resolve(&root, &at.path).map_err(|e| e.to_string())?;
    let (reply, result) = mpsc::channel();
    let epoch = nav.epoch.load(Relaxed);
    nav.work.send(Work::Query(epoch, root, Query { id, at, unsaved, reply })).map_err(|_| "Indice non disponibile")?;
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
    save_at: Option<Instant>,
    saved: Vec<String>,
    warned: bool,
    queries: Vec<Query>,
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
            epoch, root, dir, index, listed, changes: Throttle::default(), scan_at: None, save_at,
            saved: vec![], warned: false, queries: vec![],
        })
    }

    fn deadline(&self) -> Option<Instant> {
        let update = self.scan_at.or_else(|| self.changes.next());
        [update, self.save_at].into_iter().flatten().min()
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

    fn update(&mut self, current: &AtomicU64) {
        let now = Instant::now();
        let cancel = || current.load(Relaxed) != self.epoch;
        let changed = if self.scan_at.is_some_and(|at| at <= now) {
            self.scan_at = None;
            self.changes = Throttle::default();
            self.saved.clear();
            self.listed = files::list(&self.root);
            self.index.refresh(&self.listed, &cancel)
        } else if self.scan_at.is_none() {
            let paths = self.changes.due(now);
            self.saved.extend(paths);
            self.saved.sort_unstable();
            self.saved.dedup();
            let paths = std::mem::take(&mut self.saved);
            if paths.is_empty() { None } else { self.index.update(&paths, &cancel) }
        } else {
            None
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

    fn answer(&mut self, latest: &AtomicU64) {
        if self.scan_at.is_some() || self.changes.next().is_some() {
            return;
        }
        for Query { id, at, mut unsaved, reply } in self.queries.drain(..) {
            if id != latest.load(Relaxed) {
                continue;
            }
            unsaved.retain(|p, _| (p == &at.path || self.listed.binary_search(p).is_ok()) && indexed_path(p));
            let _ = reply.send(self.index.declaration(&at.path, at.line, at.column, &unsaved));
        }
    }
}

fn run(app: &AppHandle, data: &Path, rx: mpsc::Receiver<Work>, current: &AtomicU64, latest: &AtomicU64) {
    let mut active: Option<Project> = None;
    loop {
        let received = match active.as_ref().and_then(Project::deadline) {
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
                        let mut known = paths.iter().filter(|path| indexed_path(path) && p.listed.binary_search(path).is_ok()).peekable();
                        if full || new_or_removed || p.scan_at.is_some() && known.peek().is_some() {
                            p.scan_at = Some(now + SETTLE);
                        }
                        for path in known {
                            p.changes.touch(path, now);
                        }
                    }
                }
                Work::Saved(epoch, root, path) => {
                    if let Some(p) = active.as_mut().filter(|p| p.matches(epoch, &root)) {
                        p.saved.push(path);
                    }
                }
                Work::Query(epoch, root, query) => {
                    if let Some(p) = active.as_mut().filter(|p| p.matches(epoch, &root)) {
                        p.queries.push(query);
                    }
                }
                Work::Open(..) => {}
            }
        }
        if let Some(p) = active.as_mut().filter(|p| p.epoch == current.load(Relaxed)) {
            p.update(current);
            p.answer(latest);
            if p.save_at.is_some_and(|at| at <= Instant::now()) {
                p.save(app);
            }
        }
    }
}
