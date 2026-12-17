//! Operazioni Git di Fantino: al massimo una per progetto (REQ-192), fuori dal thread dell'interfaccia (REQ-191),
//! con le richieste di password inoltrate alla finestra (REQ-202) e l'annullamento (REQ-247).
use crate::{App, askpass};
use fantino_core::{
    branch::{self, BranchError, Branches, Switched, Target},
    commit::{self, CommitError, Committed, Pick},
    discard::{self, DiscardError, Seen},
    process::{Cancel, Env},
    pull::{self, Fetched, PullError, Pulled, Step},
    push::{self, Plan, PushError},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering}, mpsc},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State, ipc::Channel};

const BUSY: &str = "È in corso un'operazione Git";

struct Op {
    token: String,
    root: PathBuf,
    project: String,
    cancel: Cancel,
}

#[derive(Default)]
pub struct Ops {
    running: Mutex<HashMap<PathBuf, Arc<Op>>>,
    /// Domande in attesa di risposta, con il progetto a cui appartengono.
    prompts: Mutex<HashMap<u64, (PathBuf, mpsc::Sender<Option<String>>)>>,
    next: AtomicU64,
    server: OnceLock<Option<askpass::Server>>,
}

/// Domanda di Git mostrata nella finestra «Git chiede una risposta».
#[derive(Clone, Serialize)]
struct Prompt {
    id: u64,
    root: PathBuf,
    project: String,
    text: String,
    /// Password, token e passphrase: i caratteri scritti sono nascosti.
    hidden: bool,
}

/// Operazione registrata finché esiste; alla fine le sue domande spariscono dalla finestra.
struct Running<'a> {
    ops: &'a Ops,
    op: Arc<Op>,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut running = self.ops.running.lock().unwrap();
        running.remove(&self.op.root);
        let ended: Vec<u64> = self.ops.prompts.lock().unwrap().iter().filter(|(_, (r, _))| *r == self.op.root).map(|(id, _)| *id).collect();
        for id in ended {
            if let Some((_, tx)) = self.ops.prompts.lock().unwrap().remove(&id) {
                let _ = tx.send(None);
            }
        }
    }
}

impl Ops {
    fn begin<'a>(&'a self, handle: &'a AppHandle, root: PathBuf, project: String) -> Result<(Running<'a>, Env), String> {
        let mut running = self.running.lock().unwrap();
        if running.contains_key(&root) {
            return Err(BUSY.into());
        }
        let op = Arc::new(Op { token: askpass::random(), root: root.clone(), project, cancel: Cancel::default() });
        running.insert(root, op.clone());
        drop(running);
        let env = self.server(handle).as_ref().map(|s| s.env(&op.token)).unwrap_or_default();
        Ok((Running { ops: self, op }, env))
    }

    fn server(&self, handle: &AppHandle) -> &Option<askpass::Server> {
        self.server.get_or_init(|| {
            let h = handle.clone();
            askpass::Server::start(Arc::new(move |token, text| h.state::<Ops>().ask(&h, token, text)))
        })
    }

    /// Mostra la domanda e aspetta la risposta, l'annullamento o la fine dell'operazione.
    fn ask(&self, handle: &AppHandle, token: &str, text: &str) -> Option<String> {
        let running = self.running.lock().unwrap();
        let op = running.values().find(|o| o.token == token)?.clone();
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = mpsc::channel();
        self.prompts.lock().unwrap().insert(id, (op.root.clone(), tx));
        drop(running);
        let shown = text.starts_with("Username") || text.contains("(yes/no");
        if handle.emit("git-prompt", Prompt { id, root: op.root.clone(), project: op.project.clone(), text: text.trim().to_string(), hidden: !shown }).is_err() {
            self.prompts.lock().unwrap().remove(&id);
            op.cancel.cancel();
            return None;
        }
        let start = Instant::now();
        let answer = loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(a) => break a,
                Err(mpsc::RecvTimeoutError::Timeout) if !op.cancel.cancelled() && start.elapsed() < askpass::WAIT => {}
                Err(_) => break None,
            }
        };
        self.prompts.lock().unwrap().remove(&id);
        let _ = handle.emit("git-prompt-end", id);
        // REQ-204: «Annulla» interrompe l'operazione.
        if answer.is_none() {
            op.cancel.cancel();
        }
        answer
    }
}

#[tauri::command(async)]
pub fn git_commit(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, branch: String, message: String, files: Vec<Pick>) -> Result<Committed, CommitError> {
    let fail = |message: String| CommitError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (_running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    commit::commit_on(&env, &root, &message, &files, Some(&branch))
}

#[tauri::command(async)]
pub fn git_set_identity(app: State<App>, root: PathBuf, name: String, email: String) -> Result<(), String> {
    commit::set_identity(&Env::new(), &app.known(&root)?, &name, &email)
}

#[tauri::command(async)]
pub fn git_push_plan(app: State<App>, root: PathBuf, remote: Option<String>) -> Result<Plan, PushError> {
    let root = app.known(&root).map_err(|message| PushError::Failed { message, details: String::new() })?;
    push::plan(&Env::new(), &root, remote.as_deref())
}

/// `progress`: percentuale della scrittura degli oggetti, quando Git la comunica.
#[tauri::command(async)]
pub fn git_push(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, plan: Plan, progress: Channel<u8>) -> Result<(), PushError> {
    let fail = |message: String| PushError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    push::push(&env, &root, &plan, &running.op.cancel, |p| {
        let _ = progress.send(p);
    })
}

/// REQ-235. `progress`: percentuale della ricezione degli oggetti.
#[tauri::command(async)]
pub fn git_fetch(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, progress: Channel<u8>) -> Result<Fetched, PullError> {
    let fail = |message: String| PullError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    pull::fetch(&env, &root, &running.op.cancel, |p| {
        let _ = progress.send(p);
    })
}

/// REQ-236 - REQ-240. `progress`: percentuale del download e inizio dell'aggiornamento dei file, che non si annulla.
#[tauri::command(async)]
pub fn git_pull(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, progress: Channel<Step>) -> Result<Pulled, PullError> {
    let fail = |message: String| PullError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    pull::pull(&env, &root, &running.op.cancel, |s| {
        let _ = progress.send(s);
    })
}

/// Branch per il menu (REQ-251, REQ-259).
#[tauri::command(async)]
pub fn git_branches(app: State<App>, root: PathBuf, sync: bool) -> Result<Branches, BranchError> {
    let root = app.known(&root).map_err(|message| BranchError::Failed { message, details: String::new() })?;
    branch::list(&Env::new(), &root, sync)
}

/// REQ-253 - REQ-255, REQ-258. `leave`: si possono lasciare i commit che non sono su nessun branch.
#[tauri::command(async)]
pub fn git_switch(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, target: Target, leave: Option<String>) -> Result<Switched, BranchError> {
    let fail = |message: String| BranchError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (_running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    branch::switch(&env, &root, &target, leave.as_deref())
}

/// REQ-256.
#[tauri::command(async)]
pub fn git_new_branch(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, name: String, switch: bool) -> Result<(), BranchError> {
    let fail = |message: String| BranchError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (_running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    branch::create(&env, &root, &name, switch)
}

#[tauri::command(async)]
pub fn git_discard_plan(app: State<App>, root: PathBuf, path: String) -> Result<Seen, DiscardError> {
    let root = app.known(&root).map_err(|message| DiscardError::Failed { message, details: String::new() })?;
    discard::plan(&root, &path)
}

/// REQ-223 - REQ-227. `permanent`: senza Cestino, un file nuovo si elimina per sempre.
#[tauri::command(async)]
pub fn git_discard(handle: AppHandle, app: State<App>, ops: State<Ops>, root: PathBuf, project: String, file: Seen, permanent: bool) -> Result<(), DiscardError> {
    let fail = |message: String| DiscardError::Failed { message, details: String::new() };
    let root = app.known(&root).map_err(fail)?;
    let (_running, env) = ops.begin(&handle, root.clone(), project).map_err(fail)?;
    discard::discard(&env, &root, &file, permanent)
}

/// «Annulla» nella barra di stato, «Interrompi e chiudi», «Annulla» nella richiesta di password.
#[tauri::command]
pub fn git_cancel(ops: State<Ops>, root: PathBuf) {
    let op = ops.running.lock().unwrap().get(&root).cloned();
    if let Some(op) = op {
        op.cancel.cancel();
    }
}

/// Risposta alla domanda `id`; `None` annulla l'operazione.
#[tauri::command]
pub fn git_answer(ops: State<Ops>, id: u64, answer: Option<String>) {
    if let Some((_, tx)) = ops.prompts.lock().unwrap().remove(&id) {
        let _ = tx.send(answer);
    }
}
