//! Collegamenti nell'output (REQ-332): file seguiti dalla posizione, `<file>(<riga>,<colonna>)`, `<file>:line <riga>`
//! e `<file>:<riga>`, e indirizzi web. Prima si trova la posizione, poi il percorso all'indietro: fino all'inizio di un
//! percorso assoluto o della cartella del progetto, oppure fino al separatore che precede un percorso relativo.
//! Spazi e parentesi possono far parte del nome. Si controlla solo il percorso intero; davanti a un percorso relativo
//! si tolgono le parole iniziali finché non si trova il percorso più lungo che esiste.
use super::diagnostic::{relative, roots};
use serde::Serialize;
use std::path::Path;

/// Un collegamento in una riga; `from` e `to` in unità UTF-16, come le conta l'interfaccia.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub from: usize,
    pub to: usize,
    pub url: Option<String>,
    /// File relativo alla cartella del progetto, con `/`.
    pub path: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// Percorso e posizione citati nel testo, con gli estremi in byte.
#[derive(Debug, PartialEq)]
pub struct Place<'a> {
    pub start: usize,
    pub path: &'a str,
    pub end: usize,
    pub line: u32,
    pub column: Option<u32>,
}

/// Caratteri che non stanno in un percorso; `:` solo dopo la lettera del disco.
fn forbidden(b: u8) -> bool {
    matches!(b, b'"' | b'*' | b'?' | b'<' | b'>' | b'|' | b':') || b < b' '
}

/// Numero di cifre da `at`, con il valore.
fn digits(b: &[u8], at: usize) -> Option<(usize, u32)> {
    let n = b[at.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    if n == 0 || n > 9 {
        return None;
    }
    Some((at + n, std::str::from_utf8(&b[at..at + n]).ok()?.parse().ok()?))
}

/// Posizione che inizia in `i`: `(r)`, `(r,c)`, `(r,c,r,c)`, `(r-r)`, `:line r`, `:r`, `:r:c`.
fn position(b: &[u8], i: usize) -> Option<(usize, u32, Option<u32>)> {
    match b[i] {
        b'(' => {
            let (mut at, line) = digits(b, i + 1)?;
            let mut column = None;
            while at < b.len() && matches!(b[at], b',' | b'-') {
                let (next, n) = digits(b, at + 1)?;
                if b[at] == b',' && column.is_none() {
                    column = Some(n);
                }
                at = next;
            }
            (b.get(at) == Some(&b')')).then_some((at + 1, line, column))
        }
        b':' => {
            let from = if b[i + 1..].starts_with(b"line ") { i + 6 } else { i + 1 };
            let (at, line) = digits(b, from)?;
            if b.get(at).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'\\' | b'/' | b'.')) {
                return None;
            }
            match (from == i + 1 && b.get(at) == Some(&b':')).then(|| digits(b, at + 1)).flatten() {
                Some((end, column)) if !b.get(end).is_some_and(u8::is_ascii_alphanumeric) => Some((end, line, Some(column))),
                _ => Some((at, line, None)),
            }
        }
        _ => None,
    }
}

/// Inizio di un percorso assoluto in `i`: lettera del disco con `\` o `/`, oppure `/` dopo uno spazio o all'inizio.
fn absolute_start(b: &[u8], i: usize) -> bool {
    let after_word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] >= 0x80);
    if b[i].is_ascii_alphabetic() && b.get(i + 1) == Some(&b':') && matches!(b.get(i + 2), Some(b'\\' | b'/')) {
        return !after_word;
    }
    b[i] == b'/' && (i == 0 || b[i - 1].is_ascii_whitespace() || matches!(b[i - 1], b'"' | b'\'' | b'(' | b'=' | b'['))
}

/// Le posizioni citate in `text`; `root` è la cartella del progetto, scritta come nell'output, per i percorsi che non
/// iniziano in modo riconoscibile. Gli indirizzi web non contano.
pub fn places<'a>(text: &'a str, root: Option<&str>) -> Vec<Place<'a>> {
    let b = text.as_bytes();
    // La cartella del progetto si cerca una volta sola, con `/` e, su Windows, senza maiuscole.
    let fold = |t: &str| {
        let t = t.replace('\\', "/");
        if cfg!(windows) { t.to_ascii_lowercase() } else { t }
    };
    let mut at_root = match root.map(fold).filter(|r| !r.is_empty()) {
        Some(r) => fold(text).match_indices(r.as_str()).map(|(i, _)| i).collect::<Vec<_>>(),
        None => vec![],
    }
    .into_iter()
    .peekable();
    let mut start = 0;
    let mut found = vec![];
    let mut i = 0;
    while i < b.len() {
        while at_root.next_if(|r| *r < i).is_some() {}
        if absolute_start(b, i) || (at_root.peek() == Some(&i) && (i == 0 || forbidden(b[i - 1]))) {
            start = i;
            // I due punti dopo la lettera del disco fanno parte del percorso.
            if b.get(i + 1) == Some(&b':') {
                i += 2;
                continue;
            }
        }
        if i > start && !b[i - 1].is_ascii_whitespace()
            && let Some((end, line, column)) = position(b, i)
            // In App(2)/A.cs, App(2)-test e App(2).cs il nome continua dopo le parentesi.
            && b.get(end).is_none_or(|c| c.is_ascii_whitespace() || matches!(c, b':' | b',' | b';' | b')' | b']' | b'"' | b'\''))
        {
            let path = text[start..i].trim_start();
            let path = match b.get(end) {
                Some(b')') => path.strip_prefix('('),
                Some(b']') => path.strip_prefix('['),
                Some(b'\'') => path.strip_prefix('\''),
                _ => None,
            }.unwrap_or(path);
            if !path.is_empty() {
                found.push(Place { start: i - path.len(), path, end, line, column });
            }
            start = end;
            i = end;
            continue;
        }
        if forbidden(b[i]) {
            start = i + 1;
        }
        i += 1;
    }
    found
}

/// Indirizzi `http://` e `https://`, senza la punteggiatura finale.
pub fn urls(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut found = vec![];
    let mut i = 0;
    while let Some(at) = text[i..].find("http").map(|n| n + i) {
        let scheme = if b[at..].starts_with(b"https://") { 8 } else if b[at..].starts_with(b"http://") { 7 } else { 0 };
        if scheme == 0 {
            i = at + 4;
            continue;
        }
        let mut end = at + scheme;
        while end < b.len() && !b[end].is_ascii_whitespace() && !matches!(b[end], b'"' | b'\'' | b'<' | b'>' | b'(' | b')' | b'[' | b']' | b'{' | b'}') {
            end += 1;
        }
        while end > at + scheme && matches!(b[end - 1], b'.' | b',' | b';' | b':' | b'!' | b'?') {
            end -= 1;
        }
        if end > at + scheme {
            found.push((at, end));
        }
        i = end.max(at + scheme);
    }
    found
}

/// Prova prima il nome intero. Solo per i riferimenti relativi si possono togliere parole introduttive.
/// Non si scarta mai una parte che contiene un separatore di cartella o una lettera di unità.
fn existing(root: &Path, roots: &[std::path::PathBuf], p: &Place<'_>) -> Option<(usize, String)> {
    let mut path = p.path;
    loop {
        if let Some(rel) = roots.iter().find_map(|r| relative(r, Path::new(path)))
            && root.join(&rel).is_file()
        {
            return Some((p.start + p.path.len() - path.len(), rel));
        }
        let (word, rest) = path.split_once(char::is_whitespace)?;
        if word.contains(['/', '\\', ':']) {
            return None;
        }
        path = rest.trim_start();
    }
}

/// I collegamenti di ogni riga: indirizzi web e file del progetto `root` che esistono.
pub fn resolve(root: &Path, texts: &[String]) -> Vec<Vec<Span>> {
    let roots = roots(root);
    let written = root.to_string_lossy();
    texts
        .iter()
        .map(|text| {
            let mut spans: Vec<(usize, usize, Span)> = vec![];
            for (from, to) in urls(text) {
                spans.push((from, to, Span { from, to, url: Some(text[from..to].to_string()), path: None, line: None, column: None }));
            }
            for p in places(text, Some(&written)) {
                let Some((start, rel)) = existing(root, &roots, &p) else { continue };
                if spans.iter().any(|(a, b, _)| start < *b && p.end > *a) {
                    continue;
                }
                spans.push((start, p.end, Span { from: start, to: p.end, url: None, path: Some(rel), line: Some(p.line), column: p.column }));
            }
            spans.sort_by_key(|s| s.0);
            let units = utf16(text);
            spans.into_iter().map(|(a, b, mut s)| { (s.from, s.to) = (units[a], units[b]); s }).collect()
        })
        .collect()
}

/// Per ogni byte di `text`, e per la fine, la posizione in unità UTF-16.
fn utf16(text: &str) -> Vec<usize> {
    let mut units = vec![0; text.len() + 1];
    let mut n = 0;
    for (i, c) in text.char_indices() {
        units[i..i + c.len_utf8()].fill(n);
        n += c.len_utf16();
    }
    units[text.len()] = n;
    units
}
