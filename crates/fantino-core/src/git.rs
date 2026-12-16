//! Modifiche non ancora committate, lette con il git installato.
use serde::Serialize;
use std::{path::Path, process::Command};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Modified,
    /// Nuovo, anche se non è ancora stato fatto `git add`.
    Added,
    Deleted,
    Renamed,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub path: String,
    /// Percorso precedente di un file rinominato.
    pub old_path: Option<String>,
    pub kind: Kind,
    /// Righe aggiunte e tolte; assenti nei file binari.
    pub added: Option<usize>,
    pub removed: Option<usize>,
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut c = Command::new("git");
    // Senza lock facoltativi non si disturba chi sta lavorando nella stessa repo.
    c.arg("--no-optional-locks").arg("-C").arg(root).args(args);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    let out = c.output().map_err(|e| format!("git non disponibile: {e}"))?;
    if out.status.success() { Ok(out.stdout) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

fn fields(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes.split(|b| *b == 0).filter(|f| !f.is_empty()).map(|f| String::from_utf8_lossy(f).into_owned())
}

/// Righe di un file nuovo, `None` se binario o illeggibile.
fn count_lines(path: &Path) -> Option<usize> {
    let b = std::fs::read(path).ok()?;
    if b.iter().take(8000).any(|c| *c == 0) {
        return None;
    }
    let ends = b.iter().filter(|c| **c == b'\n').count();
    Some(ends + usize::from(b.last().is_some_and(|c| *c != b'\n')))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    /// Vuoto se HEAD non è su un branch.
    pub branch: String,
    pub changes: Vec<Change>,
}

/// Branch e differenze tra l'ultimo commit e i file su disco, in stage o no.
pub fn status(root: &Path) -> Result<Status, String> {
    std::thread::scope(|s| {
        let branch = s.spawn(|| git(root, &["branch", "--show-current"]));
        let others = s.spawn(|| git(root, &["ls-files", "--others", "--exclude-standard", "-z"]));
        let mut changes = tracked(root)?;
        let branch = branch.join().unwrap()?;
        for path in fields(&others.join().unwrap()?) {
            let added = count_lines(&root.join(&path));
            // Tolto con `git rm --cached` ma ancora su disco: non va elencato due volte.
            changes.retain(|c| c.path != path);
            changes.push(Change { path, old_path: None, kind: Kind::Added, added, removed: added.map(|_| 0) });
        }
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Status { branch: String::from_utf8_lossy(&branch).trim().to_string(), changes })
    })
}

/// Modifiche ai file già conosciuti da git.
fn tracked(root: &Path) -> Result<Vec<Change>, String> {
    const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    let diff = |base| git(root, &["diff", "--relative", "--no-ext-diff", "-M", "-z", "--raw", "--numstat", base]);
    // Senza ancora un commit HEAD non esiste.
    let bytes = diff("HEAD").or_else(|_| diff(EMPTY_TREE))?;
    let mut out: Vec<Change> = vec![];
    let mut f = fields(&bytes);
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
            if !out.iter().any(|c| c.path == path) {
                out.push(Change { path, old_path, kind, added: None, removed: None });
            }
            continue;
        }
        let mut p = row.splitn(3, '\t');
        let (a, r, path) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
        // Nei rinominati il percorso è vuoto e seguono vecchio e nuovo nome.
        let path = if path.is_empty() { f.next(); f.next().unwrap_or_default() } else { path.to_string() };
        if let Some(c) = out.iter_mut().find(|c| c.path == path) {
            (c.added, c.removed) = (a.parse().ok(), r.parse().ok());
        }
    }
    Ok(out)
}

/// Cartella `.git` reale, che può stare sopra la root o altrove nei worktree.
pub fn git_dir(root: &Path) -> Option<std::path::PathBuf> {
    let out = git(root, &["rev-parse", "--absolute-git-dir"]).ok()?;
    Some(String::from_utf8_lossy(&out).trim().into())
}

/// Testo di un file nell'ultimo commit.
pub fn committed_text(root: &Path, rel: &str) -> Result<String, String> {
    let bytes = git(root, &["show", "--no-textconv", &format!("HEAD:./{rel}")])?;
    let body = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    if body.contains(&0) { Err("file binario".into()) } else { Ok(String::from_utf8_lossy(body).into_owned()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, remove_dir_all, remove_file, rename, write};

    #[test]
    fn distingue_modificati_nuovi_eliminati_e_rinominati() {
        let d = std::env::temp_dir().join(format!("fantino-git-{}", std::process::id()));
        create_dir_all(d.join("src")).unwrap();
        assert!(status(&d).is_err());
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

        let trovati: Vec<_> = status(&d).unwrap().changes.into_iter().map(|c| (c.path, c.kind, c.added, c.removed)).collect();
        let atteso = |p: &str, k, a, r| (format!("src/{p}"), k, Some(a), Some(r));
        assert_eq!(trovati, [
            atteso("in stage.cs", Kind::Added, 2, 0),
            atteso("mod.cs", Kind::Modified, 2, 1),
            atteso("nuovo nome.cs", Kind::Renamed, 0, 0),
            atteso("perché.cs", Kind::Added, 3, 0),
            atteso("via.cs", Kind::Deleted, 0, 5),
        ]);
        assert!(committed_text(&d, "src/mod.cs").unwrap().contains("due"));
        // Da una sottocartella i percorsi sono relativi a quella cartella.
        assert_eq!(status(&d.join("src")).unwrap().changes[1].path, "mod.cs");
        assert!(!status(&d).unwrap().branch.is_empty());
        let _ = remove_dir_all(&d);
    }
}
