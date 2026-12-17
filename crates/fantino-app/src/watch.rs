//! Sorveglianza della repo aperta: a riposo non consuma nulla.
use fantino_core::{git, repo};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher, event::ModifyKind};
use std::{path::Path, sync::mpsc, thread, time::Duration};
use tauri::{AppHandle, Emitter};

/// Attesa per raccogliere in un solo avviso le raffiche di scritture.
const SETTLE: Duration = Duration::from_millis(300);
const SKIPPED: [&str; 6] = ["bin", "obj", "node_modules", ".vs", ".idea", ".git"];
/// File nella cartella di Git che cambiano i numeri ↑ e ↓ o segnano un'operazione di un altro programma.
const MARKS: [&str; 7] = ["packed-refs", "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG", "rebase-merge", "rebase-apply"];

/// `Some(true)` se cambia l'elenco dei file, `Some(false)` se cambia solo il contenuto.
fn relevant(root: &Path, git_dir: Option<&Path>, common: Option<&Path>, e: &Event) -> Option<bool> {
    if matches!(e.kind, EventKind::Access(_)) {
        return None;
    }
    let structure = matches!(e.kind, EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)));
    let mut found = None;
    for p in &e.paths {
        // Di .git contano HEAD e index, che cambiano con commit, stage e cambio di branch; i riferimenti, per i commit
        // da inviare e da ricevere (REQ-233); i segni delle operazioni lasciate a metà da altri programmi (REQ-198).
        if let Some(g) = git_dir.filter(|g| p.starts_with(g)).or_else(|| common.filter(|g| p.starts_with(g))) {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if p.parent() == Some(g) && (name == "HEAD" || name == "index") {
                found = Some(true);
            } else if !name.ends_with(".lock") && (p.starts_with(g.join("refs")) || (p.parent() == Some(g) && MARKS.contains(&name))) {
                found = Some(found.unwrap_or(false));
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
    let common = repo::locate(root).and_then(|p| {
        let dir = p.common_dir();
        if dir == p.git_dir { git_dir.clone() } else { dir.canonicalize().ok() }
    });
    let (r, g, shared) = (root.to_path_buf(), git_dir.clone(), common.clone());
    let mut watcher = notify::recommended_watcher(move |e: notify::Result<Event>| {
        let change = match e {
            Ok(e) => relevant(&r, g.as_deref(), shared.as_deref(), &e),
            // Eventi persi: si rilegge tutto.
            Err(_) => Some(true),
        };
        if let Some(c) = change {
            let _ = tx.send(c);
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    if let Some(g) = git_dir.as_ref().filter(|g| !g.starts_with(root)) {
        watcher.watch(g, RecursiveMode::NonRecursive)?;
    }
    if let Some(dir) = common.filter(|d| !d.starts_with(root)) {
        if Some(&dir) != git_dir.as_ref() {
            watcher.watch(&dir, RecursiveMode::NonRecursive)?;
        }
        let refs = dir.join("refs");
        if refs.is_dir() {
            watcher.watch(&refs, RecursiveMode::Recursive)?;
        }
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
