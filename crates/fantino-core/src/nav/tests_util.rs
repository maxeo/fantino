//! Strumenti comuni alle prove della navigazione: un progetto in una cartella temporanea e la ricerca di un punto
//! segnato con `|` nel testo.
use super::index::Index;
use super::result::{Lookup, line_col};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) struct SampleProject {
    pub dir: PathBuf,
    pub idx: Index,
}

impl Drop for SampleProject {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn sample_project(name: &str, files: &[(&str, &str)]) -> SampleProject {
    // Le prove girano in parallelo: ogni progetto ha la sua cartella.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("fantino-nav-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let listed = crate::files::list(&dir);
    let idx = Index::build(&dir, &listed, &|| false, &|_, _| {}).unwrap();
    SampleProject { dir, idx }
}

/// Riga e colonna del punto `|` dentro `segno`, cercato nel file `path`.
pub(crate) fn position(dir: &Path, path: &str, mark: &str) -> (u32, u32) {
    let text = std::fs::read_to_string(dir.join(path)).unwrap();
    let at = mark.find('|').expect("manca |");
    let clean = mark.replace('|', "");
    let start = text.find(&clean).unwrap_or_else(|| panic!("«{clean}» non trovato in {path}"));
    assert!(text[start + 1..].find(&clean).is_none(), "«{clean}» compare più volte in {path}");
    let (l, c, _, _) = line_col(&text, start + at).unwrap();
    (l, c)
}

/// Esito in breve: `certo File.cs:riga Genere` per ogni risultato, oppure il messaggio.
pub(crate) fn brief(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let parts: Vec<String> = targets.iter().map(|t| format!("{}:{} {:?}", t.path, t.line, t.kind)).collect();
            format!("{} {}", if *certain { "certo" } else { "possibile" }, parts.join(", "))
        }
        Lookup::Declaration { target, .. } => format!("dichiarazione {}:{}", target.path, target.line),
        Lookup::None { message } => format!("nessuno: {message}"),
    }
}

impl SampleProject {
    pub fn go(&self, path: &str, mark: &str) -> String {
        let (l, c) = position(&self.dir, path, mark);
        brief(&self.idx.declaration(path, l, c, &HashMap::new()))
    }

    pub fn go_with(&self, path: &str, mark: &str, unsaved: &HashMap<String, String>) -> String {
        let text = &unsaved[path];
        let at = mark.find('|').unwrap();
        let start = text.find(&mark.replace('|', "")).unwrap();
        let (l, c, _, _) = line_col(text, start + at).unwrap();
        brief(&self.idx.declaration(path, l, c, unsaved))
    }
}
