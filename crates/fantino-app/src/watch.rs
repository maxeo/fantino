//! Sorveglianza della repo aperta: a riposo non consuma nulla.
use fantino_core::git;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher, event::ModifyKind};
use std::{path::Path, sync::mpsc, thread, time::Duration};
use tauri::{AppHandle, Emitter};

/// Attesa per raccogliere in un solo avviso le raffiche di scritture.
const SETTLE: Duration = Duration::from_millis(300);
const SKIPPED: [&str; 6] = ["bin", "obj", "node_modules", ".vs", ".idea", ".git"];

/// `Some(true)` se cambia l'elenco dei file, `Some(false)` se cambia solo il contenuto.
fn relevant(root: &Path, git_dir: Option<&Path>, e: &Event) -> Option<bool> {
    if matches!(e.kind, EventKind::Access(_)) {
        return None;
    }
    let structure = matches!(e.kind, EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)));
    let mut found = None;
    for p in &e.paths {
        // Di .git contano solo HEAD e index: cambiano con commit, stage e cambio di branch.
        if git_dir.is_some_and(|g| p.parent() == Some(g)) {
            if p.file_name().is_some_and(|n| n == "HEAD" || n == "index") {
                found = Some(true);
            }
            continue;
        }
        let Ok(rel) = p.strip_prefix(root) else { continue };
        if !rel.components().any(|c| SKIPPED.iter().any(|s| c.as_os_str() == *s)) {
            // Anche senza rinomina cambiano i file inclusi nell'indice o nella soluzione.
            let index = p.file_name().is_some_and(|n| n == ".gitignore") || fantino_core::solution::is_solution(p);
            found = Some(found.unwrap_or(false) || structure || index);
        }
    }
    found
}

/// Avvisa l'interfaccia con `repo-changed`. Si ferma quando il watcher viene rilasciato.
pub fn start(app: AppHandle, root: &Path) -> notify::Result<RecommendedWatcher> {
    let (tx, rx) = mpsc::channel();
    let git_dir = git::git_dir(root).map(|g| g.components().collect::<std::path::PathBuf>());
    let (r, g) = (root.to_path_buf(), git_dir.clone());
    let mut watcher = notify::recommended_watcher(move |e: notify::Result<Event>| {
        let change = match e {
            Ok(e) => relevant(&r, g.as_deref(), &e),
            // Eventi persi: si rilegge tutto.
            Err(_) => Some(true),
        };
        if let Some(c) = change {
            let _ = tx.send(c);
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    if let Some(g) = git_dir.filter(|g| !g.starts_with(root)) {
        watcher.watch(&g, RecursiveMode::NonRecursive)?;
    }
    thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            thread::sleep(SETTLE);
            let structure = rx.try_iter().fold(first, |a, b| a || b);
            let _ = app.emit("repo-changed", structure);
        }
    });
    Ok(watcher)
}
