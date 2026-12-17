//! Elenco e lettura dei file di una repo.
use ignore::WalkBuilder;
use serde::Serialize;
use std::{ffi::OsStr, io, path::{Component, Path, PathBuf}};

/// Cartelle sempre fuori indice.
pub(crate) fn skipped(name: &OsStr) -> bool {
    matches!(name.to_str(), Some(".git" | "bin" | "obj" | "node_modules"))
}

/// Walker comune: rispetta .gitignore, salta bin, obj e .git, mostra i file nascosti.
pub(crate) fn walker(root: &Path) -> WalkBuilder {
    let mut b = WalkBuilder::new(root);
    b.hidden(false).filter_entry(|e| !(e.file_type().is_some_and(|t| t.is_dir()) && skipped(e.file_name())));
    b
}

/// Percorso relativo alla root, con separatore `/`.
pub(crate) fn relative(root: &Path, path: &Path) -> String {
    let name = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
    if cfg!(windows) { name.replace('\\', "/") } else { name.into_owned() }
}

/// File dell'indice: senza quelli fuori indice, compresi i nascosti (REQ-45).
pub fn list(root: &Path) -> Vec<String> {
    scan(root).0
}

/// File dell'indice e cartelle vuote, che Git non conosce ma l'albero mostra (REQ-277).
pub fn scan(root: &Path) -> (Vec<String>, Vec<String>) {
    let (mut files, mut dirs) = (vec![], vec![]);
    let mut full = std::collections::HashSet::new();
    for e in walker(root).hidden(true).build().flatten().filter(|e| e.depth() > 0) {
        full.extend(e.path().parent().map(Path::to_path_buf));
        match e.file_type() {
            Some(t) if t.is_file() => files.push(relative(root, e.path())),
            Some(t) if t.is_dir() => dirs.push(e.into_path()),
            _ => {}
        }
    }
    // Una cartella con soli file nascosti o ignorati resta fuori: si guarda sul disco, ma solo per le poche senza figli.
    dirs.retain(|d| !full.contains(d) && std::fs::read_dir(d).is_ok_and(|mut r| r.next().is_none()));
    let mut dirs: Vec<String> = dirs.iter().map(|d| relative(root, d)).collect();
    files.sort_unstable();
    dirs.sort_unstable();
    (files, dirs)
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

/// Contenuto reale di una cartella, compresi i file nascosti o ignorati da Git.
pub fn list_dir(root: &Path, rel: &str) -> io::Result<Vec<Entry>> {
    let mut out: Vec<Entry> = std::fs::read_dir(resolve(root, rel)?)?
        .flatten()
        .map(|e| Entry { name: e.file_name().to_string_lossy().into_owned(), dir: e.path().is_dir() })
        .collect();
    out.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    Ok(out)
}

/// Risolve un percorso relativo rifiutando tutto ciò che uscirebbe dalla root.
pub fn resolve(root: &Path, rel: &str) -> io::Result<PathBuf> {
    let p = Path::new(rel);
    if p.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "percorso fuori dalla repo"));
    }
    Ok(root.join(p))
}

pub fn read_text(root: &Path, rel: &str) -> io::Result<String> {
    decoded(&std::fs::read(resolve(root, rel)?)?).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "file binario"))
}

/// Testo nella codifica del file, `None` se binario.
pub(crate) fn decoded(bytes: &[u8]) -> Option<String> {
    match crate::text::decode(bytes) {
        crate::text::Decoded::Text { text, .. } => Some(text),
        crate::text::Decoded::Binary => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elenca_anche_le_cartelle_ignorate() {
        let dir = std::env::temp_dir().join(format!("fantino-dir-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/x.txt"), "x").unwrap();
        std::fs::write(dir.join("a.cs"), "x").unwrap();
        assert_eq!(list(&dir), ["a.cs"]);
        let voci = list_dir(&dir, "").unwrap();
        assert_eq!(voci, [Entry { name: "bin".into(), dir: true }, Entry { name: "a.cs".into(), dir: false }]);
        assert!(list_dir(&dir, "..").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// REQ-45: i file e le cartelle nascosti restano fuori dall'indice, anche se la root stessa è nascosta.
    #[test]
    fn lascia_fuori_i_nascosti() {
        let dir = std::env::temp_dir().join(format!("fantino-nascosti-{}", std::process::id())).join(".progetto");
        std::fs::create_dir_all(dir.join(".github")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join(".github/ci.yml"), "x").unwrap();
        std::fs::write(dir.join(".editorconfig"), "x").unwrap();
        std::fs::write(dir.join("src/A.cs"), "x").unwrap();
        std::fs::create_dir_all(dir.join("vuota/dentro")).unwrap();
        assert_eq!(scan(&dir), (vec!["src/A.cs".to_string()], vec!["vuota/dentro".to_string()]));
        // Con «Mostra tutti i file» la cartella li elenca comunque.
        assert_eq!(list_dir(&dir, "").unwrap().len(), 4);
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn conserva_la_barra_rovesciata_nel_nome() {
        assert_eq!(relative(Path::new("root"), Path::new(r"root/a\b")), r"a\b");
    }

    #[test]
    fn rifiuta_percorsi_fuori_dalla_root() {
        let r = Path::new("D:/repo");
        assert!(resolve(r, "../altro.txt").is_err());
        assert!(resolve(r, "src/../../altro.txt").is_err());
        // Su Linux e Mac "C:" è un nome di cartella qualsiasi, quindi resta dentro la root.
        assert_eq!(resolve(r, "C:/Windows/win.ini").is_err(), cfg!(windows));
        assert!(resolve(r, "/Windows/win.ini").is_err());
        assert!(resolve(r, "src/A.cs").is_ok());
    }
}
