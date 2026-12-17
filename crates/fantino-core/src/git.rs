//! Modifiche non ancora committate, lette con il git installato.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, process::Command};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Modified,
    /// Nuovo, anche se non è ancora stato fatto `git add`.
    Added,
    Deleted,
    Renamed,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    /// Percorso precedente di un file rinominato.
    pub old_path: Option<String>,
    pub kind: Kind,
    /// Righe aggiunte e tolte; assenti nei file binari.
    pub added: Option<usize>,
    pub removed: Option<usize>,
    /// Un altro programma ha preparato per il commit una versione diversa sia dall'ultimo commit sia dal disco (REQ-215).
    #[serde(default)]
    pub prepared: bool,
    /// Dimensione e data del file su disco quando l'elenco è stato letto, per accorgersi dei cambiamenti (REQ-214).
    #[serde(default)]
    pub stamp: String,
}

/// Perché lo stato Git non si può leggere (REQ-167).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum GitError {
    /// Git non è installato o non si trova.
    Missing,
    /// La cartella non è dentro una repo Git.
    NotRepo,
    Failed(String),
}

impl From<GitError> for String {
    fn from(e: GitError) -> String {
        match e {
            GitError::Missing => "Git non è installato o non si trova".into(),
            GitError::NotRepo => "Il progetto non è sotto Git".into(),
            GitError::Failed(m) => m,
        }
    }
}

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, GitError> {
    run("git", root, args, None)
}

/// Come `git`, con `input` scritto sullo standard input del comando.
pub(crate) fn git_input(root: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, GitError> {
    run("git", root, args, Some(input))
}

fn run(program: &str, root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, GitError> {
    use std::process::Stdio;
    let mut c = Command::new(program);
    // Le variabili di un Git che avesse lanciato Fantino non devono valere qui.
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        c.env_remove(v);
    }
    // Senza lock facoltativi non si disturba chi sta lavorando nella stessa repo.
    c.arg("--no-optional-locks").arg("-C").arg(root).args(args);
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    let not_found = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => GitError::Missing,
        _ => GitError::Failed(format!("git non disponibile: {}", crate::document::message(&e))),
    };
    let mut child = c.spawn().map_err(not_found)?;
    // Si scrive in un altro thread: con molto testo git risponde prima di aver letto tutto.
    let writer = input.map(|i| {
        let mut stdin = child.stdin.take();
        let bytes = i.to_vec();
        std::thread::spawn(move || {
            use std::io::Write;
            if let Some(s) = stdin.as_mut() {
                let _ = s.write_all(&bytes);
            }
        })
    });
    let out = child.wait_with_output().map_err(not_found)?;
    if let Some(w) = writer {
        let _ = w.join();
    }
    if out.status.success() {
        Ok(out.stdout)
    } else if !in_repo(root) {
        // Il messaggio di git dipende dalla lingua: si guarda il disco.
        Err(GitError::NotRepo)
    } else {
        Err(GitError::Failed(String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

/// Vero se la cartella o una che la contiene ha `.git` (cartella, o file nei worktree).
fn in_repo(root: &Path) -> bool {
    root.ancestors().any(|a| a.join(".git").exists())
}

fn fields(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes.split(|b| *b == 0).filter(|f| !f.is_empty()).map(|f| String::from_utf8_lossy(f).into_owned())
}

/// Righe di molti file nuovi. In parallelo: la prima lettura di un file appena creato può aspettare il controllo
/// dell'antivirus, su Windows fino a 6 ms a file, e 5.000 file letti uno alla volta farebbero 30 secondi.
fn count_all(root: &Path, paths: &[String]) -> Vec<Option<usize>> {
    if paths.len() < 64 {
        return paths.iter().map(|p| count_lines(&root.join(p))).collect();
    }
    std::thread::scope(|s| {
        let parts: Vec<_> = paths.chunks(paths.len().div_ceil(16)).map(|part| s.spawn(move || part.iter().map(|p| count_lines(&root.join(p))).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

fn count_lines(path: &Path) -> Option<usize> {
    use std::io::Read;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.is_symlink() { return Some(1); }
    if !meta.is_file() { return None; }
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = [0; 32768];
    let (mut probe, mut lines, mut last) = (8000usize, 0, b'\n');
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 { return Some(lines + usize::from(last != b'\n')); }
        if buf[..probe.min(n)].contains(&0) { return None; }
        probe = probe.saturating_sub(n);
        lines += buf[..n].iter().filter(|c| **c == b'\n').count();
        last = buf[n - 1];
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Vuoto se HEAD non è su un branch.
    pub branch: String,
    pub detached: bool,
    /// Codice breve del commit corrente (REQ-250).
    pub commit: String,
    /// Branch remoto collegato, per esempio `origin/main` (REQ-233).
    pub upstream: Option<String>,
    /// Il branch remoto collegato non esiste più (REQ-237).
    pub gone: bool,
    pub ahead: u32,
    pub behind: u32,
    pub remotes: Vec<String>,
    /// Operazione lasciata a metà da un altro programma (REQ-198).
    pub operation: Option<String>,
    pub changes: Vec<Change>,
}

/// Dimensione e data di modifica, o `-` se il file non c'è.
pub fn stamp(path: &Path) -> String {
    match std::fs::symlink_metadata(path) {
        Ok(m) => {
            // In un sottomodulo viene committato il riferimento, non la data della cartella.
            if m.is_dir() && path.join(".git").exists() {
                if let Ok(id) = git(path, &["rev-parse", "--verify", "HEAD"]) {
                    return String::from_utf8_lossy(&id).trim().to_owned();
                }
            }
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default();
            format!("{}:{}.{:09}", m.len(), t.as_secs(), t.subsec_nanos())
        }
        Err(_) => "-".into(),
    }
}

/// Branch e differenze tra l'ultimo commit e i file su disco, in stage o no.
pub fn status(root: &Path) -> Result<Status, GitError> {
    // Se un merge inizia mentre Git sta leggendo i file, la barra dell'operazione
    // e le caselle dei conflitti devono riferirsi entrambe al nuovo stato.
    let before = crate::repo::locate(root).and_then(|p| crate::repo::operation(&p.git_dir));
    let state = status_for(root, None)?;
    if state.operation.as_deref() != before { status_for(root, None) } else { Ok(state) }
}

/// Per la conferma di scarto non occorre rileggere il contenuto degli altri file nuovi.
/// Le rinomine richiedono comunque il confronto Git di tutto il progetto.
pub(crate) fn status_for(root: &Path, only: Option<&str>) -> Result<Status, GitError> {
    std::thread::scope(|s| {
        let head = s.spawn(|| git(root, &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=no", "--ignore-submodules=dirty"]));
        let others = s.spawn(|| git(root, &["ls-files", "--others", "--exclude-standard", "-z"]));
        let remotes = s.spawn(|| git(root, &["remote"]));
        let mut changes = tracked(root)?;
        let head = crate::repo::parse_status(&head.join().unwrap()?);
        let others: Vec<String> = fields(&others.join().unwrap()?).filter(|p| only.is_none_or(|name| p == name)).collect();
        for (path, added) in others.iter().cloned().zip(count_all(root, &others)) {
            // Tolto con `git rm --cached` ma ancora su disco: non va elencato due volte.
            changes.insert(path.clone(), Change { path, old_path: None, kind: Kind::Added, added, removed: added.map(|_| 0), prepared: false, stamp: String::new() });
        }
        if let Some(name) = only { changes.retain(|p, _| p == name); }
        let place = crate::repo::locate(root);
        let prefix = place.as_ref().map(|p| p.prefix(root)).unwrap_or_default();
        for c in changes.values_mut() {
            let full = format!("{prefix}{}", c.path);
            if head.conflicts.contains(&full) {
                c.kind = Kind::Conflict;
            }
            c.prepared = head.prepared.contains(&full);
            c.stamp = stamp(&root.join(&c.path));
        }
        let remotes = remotes.join().unwrap()?;
        Ok(Status {
            branch: head.branch,
            detached: head.detached,
            commit: head.commit,
            upstream: head.upstream,
            gone: head.gone,
            ahead: head.ahead,
            behind: head.behind,
            remotes: String::from_utf8_lossy(&remotes).lines().map(str::to_string).collect(),
            operation: place.and_then(|p| crate::repo::operation(&p.git_dir)).map(str::to_string),
            changes: changes.into_values().collect(),
        })
    })
}

/// Modifiche ai file già conosciuti da git.
fn tracked(root: &Path) -> Result<BTreeMap<String, Change>, GitError> {
    const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    let diff = |base| git(root, &["diff", "--relative", "--no-ext-diff", "--ignore-submodules=dirty", "-M", "-z", "--raw", "--numstat", base]);
    // Senza ancora un commit HEAD non esiste.
    let bytes = diff("HEAD").or_else(|_| diff(EMPTY_TREE))?;
    Ok(parse_diff(&bytes))
}

/// Legge l'uscita di `git diff -z --raw --numstat`.
pub(crate) fn parse_diff(bytes: &[u8]) -> BTreeMap<String, Change> {
    let mut out = BTreeMap::new();
    let mut f = fields(bytes);
    while let Some(row) = f.next() {
        // Prima le righe `:modo modo sha sha TIPO`, poi quelle con i conteggi.
        if row.starts_with(':') {
            let code = row.rsplit(' ').next().and_then(|c| c.bytes().next()).unwrap_or(b'M');
            let mut path = f.next().unwrap_or_default();
            let mut old_path = None;
            let kind = match code {
                b'A' => Kind::Added,
                b'D' => Kind::Deleted,
                b'U' => Kind::Conflict,
                b'R' => {
                    old_path = Some(std::mem::replace(&mut path, f.next().unwrap_or_default()));
                    Kind::Renamed
                }
                _ => Kind::Modified,
            };
            out.entry(path.clone()).or_insert(Change { path, old_path, kind, added: None, removed: None, prepared: false, stamp: String::new() });
            continue;
        }
        let mut p = row.splitn(3, '\t');
        let (a, r, path) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
        // Nei rinominati il percorso è vuoto e seguono vecchio e nuovo nome.
        let path = if path.is_empty() { f.next(); f.next().unwrap_or_default() } else { path.to_string() };
        if let Some(c) = out.get_mut(&path) {
            (c.added, c.removed) = (a.parse().ok(), r.parse().ok());
        }
    }
    out
}

/// Cartella `.git` reale, che può stare sopra la root o altrove nei worktree.
pub fn git_dir(root: &Path) -> Option<std::path::PathBuf> {
    let out = git(root, &["rev-parse", "--absolute-git-dir"]).ok()?;
    Some(String::from_utf8_lossy(&out).trim().into())
}

/// Nel confronto Git il contenuto di un collegamento è il nome della destinazione.
/// Anche un collegamento interrotto ha un testo e si può confrontare.
pub fn worktree_text(root: &Path, rel: &str) -> std::io::Result<String> {
    let path = crate::files::resolve(root, rel)?;
    let meta = std::fs::symlink_metadata(&path)?;
    if meta.is_symlink() { return Ok(std::fs::read_link(path)?.to_string_lossy().into_owned()); }
    if !meta.is_file() { return Err(std::io::ErrorKind::InvalidInput.into()); }
    crate::files::read_text(root, rel)
}

/// Testo di un file nell'ultimo commit.
pub fn committed_text(root: &Path, rel: &str) -> Result<String, String> {
    text_at(root, "HEAD", rel)
}

/// Testo di un file nella versione `rev`, che il chiamante ha già verificato.
pub(crate) fn text_at(root: &Path, rev: &str, rel: &str) -> Result<String, String> {
    crate::files::resolve(root, rel).map_err(|e| crate::document::message(&e))?;
    let bytes = git(root, &["show", "--no-textconv", &format!("{rev}:./{rel}")]).map_err(String::from)?;
    crate::files::decoded(&bytes).ok_or_else(|| "file binario".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, remove_dir_all, remove_file, rename, write};

    #[test]
    fn distinguishes_modified_new_deleted_and_renamed() {
        let d = std::env::temp_dir().join(format!("fantino-git-{}", std::process::id()));
        create_dir_all(d.join("src")).unwrap();
        // REQ-167: senza repo si dice che il progetto non è sotto Git.
        assert_eq!(status(&d), Err(GitError::NotRepo));
        let run = |args: &[&str]| git(&d, args).unwrap();
        run(&["init", "-q"]);
        for f in ["mod.cs", "via.cs", "vecchio.cs"] {
            write(d.join("src").join(f), format!("{f}\nuno\ndue\ntre\nquattro\n")).unwrap();
        }
        write(d.join(".gitignore"), "bin/\n").unwrap();
        run(&["add", "."]);
        run(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base"]);

        write(d.join("src/mod.cs"), "mod.cs\nuno\nDUE\ntre\nquattro\ncinque\n").unwrap();
        remove_file(d.join("src/via.cs")).unwrap();
        rename(d.join("src/vecchio.cs"), d.join("src/nuovo nome.cs")).unwrap();
        write(d.join("src/in stage.cs"), "a\nb\n").unwrap();
        run(&["add", "src/in stage.cs", "src/vecchio.cs", "src/nuovo nome.cs"]);
        write(d.join("src/perché.cs"), "a\nb\nc").unwrap();
        create_dir_all(d.join("bin")).unwrap();
        write(d.join("bin/ignorato.txt"), "x").unwrap();

        let found: Vec<_> = status(&d).unwrap().changes.into_iter().map(|c| (c.path, c.kind, c.added, c.removed)).collect();
        let expected = |p: &str, k, a, r| (format!("src/{p}"), k, Some(a), Some(r));
        assert_eq!(found, [
            expected("in stage.cs", Kind::Added, 2, 0),
            expected("mod.cs", Kind::Modified, 2, 1),
            expected("nuovo nome.cs", Kind::Renamed, 0, 0),
            expected("perché.cs", Kind::Added, 3, 0),
            expected("via.cs", Kind::Deleted, 0, 5),
        ]);
        assert!(committed_text(&d, "src/mod.cs").unwrap().contains("due"));
        // Da una sottocartella i percorsi sono relativi a quella cartella.
        assert_eq!(status(&d.join("src")).unwrap().changes[1].path, "mod.cs");
        assert!(!status(&d).unwrap().branch.is_empty());
        run(&["rm", "--cached", "-q", "src/mod.cs"]);
        let changes = status(&d).unwrap().changes;
        assert_eq!(changes.iter().filter(|c| c.path == "src/mod.cs").count(), 1);
        assert_eq!(changes[1].kind, Kind::Added);
        let _ = remove_dir_all(&d);
    }

    /// REQ-167: un programma che non si trova vuol dire Git non installato.
    #[test]
    fn distinguishes_missing_git() {
        let d = std::env::temp_dir();
        assert_eq!(run("git-che-non-esiste-in-nessun-sistema", &d, &["status"], None), Err(GitError::Missing));
        assert_eq!(String::from(GitError::Missing), "Git non è installato o non si trova");
        assert_eq!(String::from(GitError::NotRepo), "Il progetto non è sotto Git");
    }
}
