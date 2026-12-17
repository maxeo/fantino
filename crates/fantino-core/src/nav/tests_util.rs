//! Strumenti comuni alle prove della navigazione: un progetto in una cartella temporanea e la ricerca di un punto
//! segnato con `|` nel testo.
use super::index::Index;
use super::result::{Lookup, line_col};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) struct Progetto {
    pub dir: PathBuf,
    pub idx: Index,
}

impl Drop for Progetto {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn progetto(nome: &str, files: &[(&str, &str)]) -> Progetto {
    // Le prove girano in parallelo: ogni progetto ha la sua cartella.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("fantino-nav-{nome}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let elenco = crate::files::list(&dir);
    let idx = Index::build(&dir, &elenco, &|| false, &|_, _| {}).unwrap();
    Progetto { dir, idx }
}

/// Riga e colonna del punto `|` dentro `segno`, cercato nel file `path`.
pub(crate) fn punto(dir: &Path, path: &str, segno: &str) -> (u32, u32) {
    let text = std::fs::read_to_string(dir.join(path)).unwrap();
    let at = segno.find('|').expect("manca |");
    let pulito = segno.replace('|', "");
    let start = text.find(&pulito).unwrap_or_else(|| panic!("«{pulito}» non trovato in {path}"));
    assert!(text[start + 1..].find(&pulito).is_none(), "«{pulito}» compare più volte in {path}");
    let (l, c, _, _) = line_col(&text, start + at);
    (l, c)
}

/// Esito in breve: `certo File.cs:riga Genere` per ogni risultato, oppure il messaggio.
pub(crate) fn breve(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let parti: Vec<String> = targets.iter().map(|t| format!("{}:{} {:?}", t.path, t.line, t.kind)).collect();
            format!("{} {}", if *certain { "certo" } else { "possibile" }, parti.join(", "))
        }
        Lookup::Declaration { target, .. } => format!("dichiarazione {}:{}", target.path, target.line),
        Lookup::None { message } => format!("nessuno: {message}"),
    }
}

impl Progetto {
    pub fn vai(&self, path: &str, segno: &str) -> String {
        let (l, c) = punto(&self.dir, path, segno);
        breve(&self.idx.declaration(path, l, c, &HashMap::new()))
    }

    pub fn vai_con(&self, path: &str, segno: &str, unsaved: &HashMap<String, String>) -> String {
        let text = &unsaved[path];
        let at = segno.find('|').unwrap();
        let start = text.find(&segno.replace('|', "")).unwrap();
        let (l, c, _, _) = line_col(text, start + at);
        breve(&self.idx.declaration(path, l, c, unsaved))
    }
}
