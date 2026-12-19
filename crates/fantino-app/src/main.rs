#![windows_subsystem = "windows"]

mod agentcli;
mod agentops;
mod agentrun;
mod askpass;
mod browseops;
mod browser;
mod buildops;
#[cfg(windows)]
mod closing;
#[cfg(windows)]
mod unlock;
mod entryops;
mod gitops;
mod historyops;
mod infoops;
mod icon;
mod instance;
mod memory;
mod navops;
mod nugetops;
mod debugops;
mod runops;
mod updatenet;
mod updateops;
#[cfg(windows)]
mod profile_lock;
mod reveal;
mod watch;

use fantino_core::{
    blame::{self, Blame},
    document::{self, Doc, ReadError, Saved},
    files::{self, Entry},
    git::{self, Change, GitError, Status},
    preview::{self, ImageError},
    recent::{self, Recent},
    search::{self, Hit, Query},
    solution::{self, Solution},
    startup,
    text::Format,
};
use serde::Serialize;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::{AtomicU64, Ordering}},
};
use instance::{Claim, Launch};
use tauri::{AppHandle, State, ipc::Channel};

/// Solo il progetto corrente è indicizzato e sorvegliato; degli altri si conosce il percorso.
struct App {
    recent_file: PathBuf,
    recent: Mutex<Vec<Recent>>,
    /// Vuoto finché non si apre un progetto (REQ-36).
    current: Mutex<Option<Recent>>,
    /// Progetto indicato all'avvio, o messaggio per la barra di stato.
    start: Launch,
    /// Progetti aperti in questa sessione: i loro file si possono salvare anche se usciti dai recenti.
    opened: Mutex<HashSet<PathBuf>>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    /// Numero dell'ultima ricerca: quelle precedenti si fermano da sole.
    search_id: AtomicU64,
}

impl App {
    fn root(&self) -> Option<PathBuf> {
        self.current.lock().unwrap().as_ref().map(|r| r.root.clone())
    }

    /// Accetta solo cartelle di progetti già aperti o recenti.
    fn known(&self, root: &Path) -> Result<PathBuf, String> {
        let known = self.root().as_deref() == Some(root)
            || self.opened.lock().unwrap().contains(root)
            || self.recent.lock().unwrap().iter().any(|r| r.root == root);
        if known { Ok(root.to_path_buf()) } else { Err("progetto sconosciuto".into()) }
    }
}

#[derive(Serialize)]
struct RepoInfo {
    project: Recent,
    files: Vec<String>,
    /// Cartelle vuote, che l'albero mostra lo stesso (REQ-277).
    dirs: Vec<String>,
    solution: Option<Solution>,
}

fn describe(project: Recent) -> RepoInfo {
    let (files, dirs) = files::scan(&project.root);
    RepoInfo { files, dirs, solution: solution::load(&project.path), project }
}

/// Stato del progetto già aperto.
#[tauri::command(async)]
fn current(app: State<App>) -> Result<RepoInfo, String> {
    let project = app.current.lock().unwrap().clone().ok_or("nessun progetto aperto")?;
    Ok(describe(project))
}

/// Progetto da aprire all'avvio (REQ-33 - REQ-38).
#[tauri::command]
fn start(app: State<App>) -> Launch {
    app.start.clone()
}

/// Passa a un altro progetto, rilasciando la sorveglianza di quello precedente.
#[tauri::command(async)]
fn open_project(handle: AppHandle, app: State<App>, nav: State<navops::Navigation>, path: PathBuf) -> Result<RepoInfo, String> {
    if !path.exists() {
        return Err(format!("{} non esiste più", path.display()));
    }
    startup::check(&path)?;
    // Aprendo una cartella si usa la sua soluzione, se c'è (REQ-17, REQ-18).
    let path = if path.is_dir() { solution::find(&path).unwrap_or(path) } else { path };
    let project = Recent::new(path.clone());
    *app.watcher.lock().unwrap() = None;
    *app.current.lock().unwrap() = Some(project.clone());
    app.opened.lock().unwrap().insert(project.root.clone());
    app.search_id.fetch_add(1, Ordering::SeqCst);
    let _ = recent::touch(&app.recent_file, &mut app.recent.lock().unwrap(), path);
    *app.watcher.lock().unwrap() = watch::start(handle, &project.root).ok();
    let info = describe(project);
    nav.open(info.project.root.clone());
    Ok(info)
}

/// Progetto che non esiste più su disco, mostrato solo per il suo testo non salvato (REQ-30): non si sorveglia più nulla.
#[tauri::command]
fn leave_project(app: State<App>, nav: State<navops::Navigation>) {
    *app.watcher.lock().unwrap() = None;
    *app.current.lock().unwrap() = None;
    app.search_id.fetch_add(1, Ordering::SeqCst);
    nav.leave();
}

#[tauri::command(async)]
fn recents(app: State<App>) -> Vec<Recent> {
    app.recent.lock().unwrap().iter().filter(|r| startup::check(&r.path).is_ok()).cloned().collect()
}

#[tauri::command(async)]
fn list_dir(app: State<App>, root: PathBuf, path: &str) -> Result<Vec<Entry>, String> {
    files::list_dir(&app.known(&root)?, path).map_err(|e| document::message(&e))
}

#[tauri::command(async)]
fn git_status(app: State<App>, root: PathBuf) -> Result<Status, GitError> {
    git::status(&app.known(&root).map_err(GitError::Failed)?)
}

#[tauri::command(async)]
fn committed_text(app: State<App>, root: PathBuf, path: &str) -> Result<String, String> {
    git::committed_text(&app.known(&root)?, path)
}

#[tauri::command(async)]
fn read_file(app: State<App>, root: PathBuf, path: &str, diff: Option<bool>) -> Result<String, String> {
    let read = if diff == Some(true) { git::worktree_text } else { files::read_text };
    read(&app.known(&root)?, path).map_err(|e| document::message(&e))
}

#[tauri::command(async)]
fn read_doc(app: State<App>, root: PathBuf, path: &str, large: bool, confined: Option<bool>) -> Result<Doc, ReadError> {
    let root = app.known(&root).map_err(|message| ReadError::Io { message })?;
    // Le schede aperte da un agente o da una tappa si leggono solo dentro il progetto (REQ-387, REQ-396).
    document::read_with(&root, path, large, confined == Some(true))
}

/// Versione su disco dei file delle schede; `None` se il file non c'è più.
#[tauri::command(async)]
fn file_version(app: State<App>, root: PathBuf, path: &str) -> Result<Option<String>, String> {
    document::version(&app.known(&root)?, path).map_err(|e| document::message(&e))
}

#[tauri::command(async)]
fn files_exist(app: State<App>, root: PathBuf, paths: Vec<String>) -> Result<Vec<bool>, String> {
    let root = app.known(&root)?;
    Ok(paths.iter().map(|p| files::resolve(&root, p).is_ok_and(|p| p.try_exists().unwrap_or(true))).collect())
}

#[tauri::command(async)]
fn save_file(app: State<App>, nav: State<navops::Navigation>, root: PathBuf, path: &str, text: &str, base: Option<String>, format: Format) -> Result<Saved, String> {
    let saved = document::save(&app.known(&root)?, path, text, base.as_deref(), &format)?;
    if matches!(saved, Saved::Saved { .. }) { nav.saved(root, path); }
    Ok(saved)
}

/// Apre il gestore dei file sulla cartella che contiene l'elemento.
#[tauri::command(async)]
fn show_in_folder(app: State<App>, root: PathBuf, path: &str) -> Result<(), String> {
    let root = app.known(&root)?;
    // Percorso vuoto: la cartella del progetto stessa, senza separatore finale.
    let target = if path.is_empty() { root } else { files::resolve(&root, path).map_err(|e| document::message(&e))? };
    let mut c;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c = std::process::Command::new("explorer");
        c.raw_arg(format!("/select,\"{}\"", target.display().to_string().replace('/', "\\")));
    }
    #[cfg(not(windows))]
    {
        c = std::process::Command::new("xdg-open");
        c.arg(target.parent().unwrap_or(&target));
    }
    let mut child = c.spawn().map_err(|e| document::message(&e))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Se per il file si può chiedere il blame (REQ-134).
#[tauri::command(async)]
fn blame_state(app: State<App>, root: PathBuf, path: &str) -> Result<blame::State, String> {
    Ok(blame::state(&app.known(&root)?, path))
}

/// Blame del testo della scheda, anche non salvato (REQ-130, REQ-133).
#[tauri::command(async)]
fn blame_file(app: State<App>, root: PathBuf, path: &str, text: &str, format: Format) -> Result<Blame, String> {
    blame::blame(&app.known(&root)?, path, text, &format)
}

#[tauri::command(async)]
fn commit_files(app: State<App>, root: PathBuf, hash: &str) -> Result<Vec<Change>, String> {
    blame::commit_files(&app.known(&root)?, hash)
}

/// Testo prima e dopo il commit.
#[tauri::command(async)]
fn commit_texts(app: State<App>, root: PathBuf, hash: &str, change: Change) -> Result<(String, String), String> {
    blame::commit_texts(&app.known(&root)?, hash, &change)
}

/// I collegamenti Markdown possono aprire solo file del progetto.
#[tauri::command(async)]
fn preview_link(app: State<App>, root: PathBuf, paths: Vec<String>) -> Result<Option<String>, String> {
    let root = app.known(&root)?;
    Ok(paths.into_iter().find(|p| preview::project_file(&root, p).is_ok()))
}

/// Immagine del progetto per l'anteprima Markdown, come byte (REQ-123).
#[tauri::command(async)]
fn read_image(app: State<App>, root: PathBuf, path: &str) -> Result<tauri::ipc::Response, ImageError> {
    let root = app.known(&root).map_err(ImageError::Refused)?;
    preview::read_image(&root, path).map(tauri::ipc::Response::new)
}

/// Dati della finestra «Informazioni su Fantino» (REQ-311).
#[derive(Serialize)]
struct About {
    /// Nome della versione, per esempio «0.0.1-alpha.8»; quella di Cargo.toml per una compilazione locale.
    version: String,
    /// «published» se la CI l'ha pubblicata, «ci» se l'ha solo compilata, «local» se compilata altrove.
    build: &'static str,
    /// Commit da cui è compilata; vuoto se non si sa.
    commit: &'static str,
    /// C'erano modifiche non committate.
    dirty: bool,
    system: String,
    webview: Option<String>,
}

#[tauri::command(async)]
fn about() -> About {
    // La CI scrive nell'eseguibile il nome della versione e se la pubblica; il commit lo scrive build.rs.
    let ci = option_env!("FANTINO_VERSION").filter(|v| !v.is_empty());
    let version = updateops::installed();
    let build = match (ci, option_env!("FANTINO_PUBLISHED")) {
        (Some(_), Some("true")) => "published",
        (Some(_), _) => "ci",
        _ => "local",
    };
    let arch = match std::env::consts::ARCH { "x86_64" => "x64", "aarch64" => "ARM64", a => a };
    let os = match std::env::consts::OS { "windows" => "Windows", "linux" => "Linux", "macos" => "macOS", o => o };
    About {
        version,
        build,
        commit: env!("FANTINO_BUILD_COMMIT"),
        dirty: env!("FANTINO_BUILD_DIRTY") == "true",
        system: format!("{os} {arch}"),
        webview: tauri::webview_version().ok(),
    }
}

/// Apre un sito nel browser predefinito (REQ-126).
#[tauri::command(async)]
fn open_url(url: &str) -> Result<(), String> {
    browser::open(url)
}

/// La finestra mostra solo l'interfaccia di Fantino: nessun collegamento la porta altrove.
fn own_page(url: &tauri::Url) -> bool {
    url.scheme() == "tauri" || (matches!(url.scheme(), "http" | "https") && url.host_str() == Some("tauri.localhost"))
}

#[tauri::command]
fn cancel_search(app: State<App>) {
    app.search_id.fetch_add(1, Ordering::SeqCst);
}

/// La ricerca vale per la root indicata; cambiando progetto quella in corso si ferma.
#[tauri::command(async)]
fn search(app: State<App>, root: PathBuf, query: Query, hits: Channel<Vec<Hit>>) -> Result<usize, String> {
    let root = app.known(&root)?;
    let id = app.search_id.fetch_add(1, Ordering::SeqCst) + 1;
    let cancelled = || app.search_id.load(Ordering::SeqCst) != id;
    search::run(&root, &query, cancelled, |h| {
        let _ = hits.send(h);
    })
}

fn main() {
    // Avviato da Git per una password o una passphrase: si chiede alla finestra e si esce (REQ-202).
    if let Some(code) = askpass::client() {
        std::process::exit(code);
    }
    // Guardiano di una compilazione (REQ-320): avvia il comando e lo ferma se Fantino termina.
    #[cfg(target_os = "linux")]
    if let Some(code) = fantino_core::process::guard::init() {
        std::process::exit(code);
    }
    // Comando per gli agenti: va al Fantino aperto e non apre finestre (REQ-382, REQ-383).
    if let Some(code) = agentcli::run() {
        std::process::exit(code);
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    // Un percorso relativo vale rispetto alla cartella da cui si lancia (REQ-34).
    let arg = std::env::args_os().nth(1).map(|a| startup::absolute(&cwd, Path::new(&a)));
    let data = instance::data_folder(&cwd);
    let requests = match instance::claim(&data, arg.as_deref()) {
        Claim::First(rx) => rx,
        Claim::Delivered | Claim::Unanswered => return,
    };
    let recent_file = data.join("progetti.json");
    let recent = recent::load(&recent_file, dirs::config_dir().map(|d| d.join("JetBrains")).as_deref());
    let index_roots = recent.iter().map(|r| r.root.clone()).collect();
    // Senza un percorso valido si apre il recente più nuovo che esiste ancora, o nessun progetto (REQ-35 - REQ-38).
    let mut launch = Launch::new(arg);
    launch.path = launch.path.or_else(|| recent.iter().find(|r| startup::check(&r.path).is_ok()).map(|r| r.path.clone()));
    let app = App {
        recent_file,
        recent: Mutex::new(recent),
        current: Mutex::default(),
        start: launch,
        opened: Mutex::default(),
        watcher: Mutex::default(),
        search_id: AtomicU64::default(),
    };
    // Tauri tiene i dati di WebView2 nella cartella locale dell'app, come quelli di Fantino senza FANTINO_DATA.
    #[cfg(windows)]
    if let Some(local) = dirs::data_local_dir() {
        profile_lock::wait_released(&local.join("net.maxeo.fantino"));
    }
    tauri::Builder::default()
        .manage(app)
        .manage(instance::Requests::default())
        .manage(agentops::Agents::default())
        .manage(gitops::Ops::default())
        .manage(historyops::Histories::default())
        .manage(buildops::Builds::default())
        .manage(nugetops::Nugets::default())
        .manage(runops::Runs::new(data.clone()))
        .manage(updateops::Updates::new(&data))
        .setup(move |app| {
            use tauri::Manager;
            app.manage(navops::Navigation::new(app.handle().clone(), data, index_roots));
            // La finestra si crea qui per dare all'interfaccia l'accesso agli appunti senza richieste del sistema.
            let config = app.config().app.windows.first().cloned().ok_or("finestra mancante")?;
            let w = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                .enable_clipboard_access()
                .on_navigation(own_page)
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .on_page_load(|w, p| reveal::on_page_load(w, p.event()))
                .build()?;
            reveal::hide_until_loaded(&w);
            #[cfg(windows)]
            closing::forward_requests(&w);
            #[cfg(windows)]
            unlock::redraw_on_unlock(&w);
            memory::release_when_unused(&w);
            icon::follow_theme(&w);
            instance::forward(app.handle().clone(), requests);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start, instance::take_requests, current, open_project, leave_project, recents, list_dir, git_status, committed_text, read_file, search, cancel_search,
            read_doc, file_version, files_exist, save_file, show_in_folder, blame_state, blame_file, commit_files, commit_texts,
            browseops::browse_places, browseops::browse_list, browseops::browse_solutions, browseops::browse_target, browseops::browse_around,
            historyops::history_open, historyops::history_close, historyops::history_rows, historyops::history_find,
            historyops::history_details, historyops::history_stamp, historyops::history_known, historyops::history_lines,
            navops::nav_declaration, navops::nav_usages, navops::nav_hierarchy, navops::nav_cancel,
            preview_link, read_image, open_url, about, gitops::git_commit, gitops::git_set_identity, gitops::git_push_plan, gitops::git_push, gitops::git_fetch, gitops::git_pull,
            gitops::git_branches, gitops::git_switch, gitops::git_new_branch, gitops::git_discard_plan, gitops::git_discard,
            gitops::git_cancel, gitops::git_answer,
            entryops::entry_create, entryops::entry_relocate, entryops::entry_count, entryops::entry_remove,
            infoops::file_info, infoops::file_picture, infoops::file_stamp, infoops::open_with_default,
            buildops::build_run, buildops::build_stop, buildops::build_clear, buildops::build_state, buildops::build_forget, buildops::build_problems,
            buildops::build_links, nugetops::nuget_read, nugetops::nuget_run, nugetops::nuget_cancel, nugetops::nuget_feeds,
            runops::run_configs, runops::run_save, runops::run_begin, runops::run_release, runops::run_start,
            runops::run_stop, runops::run_clear, runops::run_state, runops::run_forget, debugops::run_continue,
            agentops::agent_take, agentops::agent_answer, agentops::agent_front, agentops::agent_exe, agentops::agent_locate,
            agentops::agent_check, agentops::agent_read, agentops::agent_search, agentops::agent_tour, agentops::agent_diff,
            agentrun::agent_project, agentrun::agent_holder, agentrun::agent_output,
            updateops::update_info, updateops::update_save, updateops::update_check, updateops::update_skip,
            updateops::update_download, updateops::update_arm, updateops::update_disarm
        ])
        .build(tauri::generate_context!())
        .expect("avvio di Fantino non riuscito")
        .run(|handle, event| {
            // L'aggiornamento chiesto parte quando Fantino esce (REQ-423).
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                handle.state::<updateops::Updates>().on_exit();
            }
        });
}
