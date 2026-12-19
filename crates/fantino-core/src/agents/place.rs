//! Progetto di un percorso (REQ-377) e posizione scritta dopo il nome del file (REQ-387).
use crate::recent::Recent;
use std::path::{Component, Path};

/// Componenti confrontabili: su Windows senza maiuscole, come il file system.
fn parts(p: &Path) -> Vec<String> {
    p.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .map(|c| {
            let s = c.as_os_str().to_string_lossy().into_owned();
            if cfg!(windows) { s.to_lowercase() } else { s }
        })
        .collect()
}

/// Percorso di `path` dentro `root`, con `/`; vuoto se è la root stessa, `None` se sta fuori.
pub fn inside(root: &Path, path: &Path) -> Option<String> {
    let (r, p) = (parts(root), parts(path));
    if p.len() < r.len() || p[..r.len()] != r[..] {
        return None;
    }
    let rest: Vec<String> = path.components().filter(|c| !matches!(c, Component::CurDir)).skip(r.len()).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some(rest.join("/"))
}

/// Progetto aperto o recente che contiene `path`: il più interno se sono più di uno (REQ-377).
pub fn owner<'a>(projects: &'a [Recent], path: &Path) -> Option<(&'a Recent, String)> {
    projects
        .iter()
        .filter_map(|p| inside(&p.root, path).map(|rel| (p, rel)))
        .max_by_key(|(p, _)| parts(&p.root).len())
}

/// Messaggio per un percorso fuori da tutti i progetti (REQ-377).
pub fn outside(path: &Path) -> String {
    format!("{} non appartiene a nessun progetto di Fantino: indica un percorso", path.display())
}

/// `file:riga:colonna` o `file:riga`: il resto dopo i due punti conta solo se sono cifre (REQ-387).
pub fn split_position(text: &str) -> (String, Option<u32>, Option<u32>) {
    let number = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
    // Una lettera di unità da sola, come `C:`, non è un file con una riga.
    let file_part = |s: &str| !s.is_empty() && !(s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic());
    let Some((head, last)) = text.rsplit_once(':').filter(|(h, l)| file_part(h) && number(l).is_some()) else {
        return (text.into(), None, None);
    };
    match head.rsplit_once(':').filter(|(h, l)| file_part(h) && number(l).is_some()) {
        Some((file, line)) => (file.into(), number(line), number(last)),
        None => (head.into(), number(last), None),
    }
}
