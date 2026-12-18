//! Risultati pronti per l'interfaccia: posizione con riga e colonna, testo della riga, genere, certo o possibile,
//! progetto e tipo contenitore (REQ-559 - REQ-564), ordinati come in REQ-561.
use super::file;
use super::index::Index;
use super::lookup::{D, Resolver};
use super::syntax::{Kind, NONE};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;

/// Una posizione da mostrare o su cui saltare.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    /// Percorso relativo alla root, con `/`.
    pub path: String,
    /// Riga e colonna da 1; la colonna conta le unità UTF-16, come le stringhe dell'interfaccia.
    pub line: u32,
    pub column: u32,
    /// Lunghezza del nome in unità UTF-16, 0 per un componente (si salta all'inizio del file, REQ-546).
    pub len: u32,
    /// Testo della riga senza spazi ai lati e parte da evidenziare, come nella ricerca nei file (REQ-564).
    pub text: String,
    pub mark: Option<[usize; 2]>,
    pub kind: Kind,
    pub certain: bool,
    /// Motivo di un risultato possibile, per il suggerimento (REQ-560, REQ-564).
    pub reason: Option<String>,
    /// Progetto .NET e tipo che contiene la dichiarazione, in grigio (REQ-564).
    pub project: String,
    pub container: String,
}

/// Esito di Ctrl+clic, Ctrl+B, Ctrl+U e Ctrl+Alt+B.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Lookup {
    /// Dichiarazioni, tipi da cui eredita o derivate. Con un solo risultato si salta subito (REQ-560).
    Found { name: String, certain: bool, reason: Option<String>, targets: Vec<Target> },
    /// Il nome è già una dichiarazione: si cercano i suoi utilizzi (REQ-511).
    Declaration { name: String, target: Target },
    /// Nessun risultato: messaggio per la barra di stato (REQ-513, REQ-535, REQ-544, REQ-556, REQ-558, REQ-562).
    None { message: String },
}

impl Lookup {
    pub fn none(m: impl Into<String>) -> Lookup {
        Lookup::None { message: m.into() }
    }

    /// Scarta i risultati che non si sono potuti collocare nel testo (riga 0); se non resta nulla l'esito è assente.
    pub(crate) fn checked(self, absent: impl FnOnce() -> String) -> Lookup {
        match self {
            Lookup::Found { name, certain, reason, mut targets } => {
                targets.retain(|t| t.line > 0);
                if targets.is_empty() { Lookup::none(absent()) } else { Lookup::Found { name, certain, reason, targets } }
            }
            Lookup::Declaration { target, .. } if target.line == 0 => Lookup::none(absent()),
            other => other,
        }
    }
}

/// Testi dei file con le righe, letti una volta per richiesta.
pub(crate) struct Texts<'a> {
    pub idx: &'a Index,
    pub unsaved: &'a HashMap<String, String>,
    cache: RefCell<HashMap<String, Option<std::rc::Rc<String>>>>,
}

impl<'a> Texts<'a> {
    pub fn new(idx: &'a Index, unsaved: &'a HashMap<String, String>) -> Self {
        Texts { idx, unsaved, cache: RefCell::default() }
    }

    pub fn get(&self, path: &str) -> Option<std::rc::Rc<String>> {
        if let Some(t) = self.cache.borrow().get(path) {
            return t.clone();
        }
        let t = match self.unsaved.get(path) {
            Some(t) => file::unsaved(t),
            None => std::fs::read(self.idx.root.join(path)).ok().and_then(|b| file::decode(&b).ok()),
        }
        .map(std::rc::Rc::new);
        self.cache.borrow_mut().insert(path.to_string(), t.clone());
        t
    }
}

/// Riga (da 1), colonna UTF-16 (da 1) e testo della riga di un byte. `None` se il byte non è all'inizio di un carattere,
/// per esempio con un indice letto da un testo diverso: allora il risultato è assente, non un panic.
pub(crate) fn line_col(text: &str, pos: usize) -> Option<(u32, u32, &str, usize)> {
    let pos = pos.min(text.len());
    if !text.is_char_boundary(pos) {
        return None;
    }
    let start = text[..pos].rfind('\n').map_or(0, |i| i + 1);
    let end = text[pos..].find('\n').map_or(text.len(), |i| pos + i);
    let line = text[..start].bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let col = text[start..pos].encode_utf16().count() as u32 + 1;
    Some((line, col, text[start..end].trim_end_matches('\r'), pos - start))
}

/// Byte di una posizione data come riga e colonna UTF-16, da 1.
pub(crate) fn offset(text: &str, line: u32, column: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let mut units = 0u32;
    for (i, c) in text[start..].char_indices() {
        if units + 1 >= column || c == '\n' {
            return Some(start + i);
        }
        units += c.len_utf16() as u32;
    }
    Some(text.len())
}

/// Risultato su un byte di `path`; con il byte fuori posto la riga è 0 e `Lookup::checked` lo scarta.
pub(crate) fn target(texts: &Texts, path: &str, pos: u32, name_len: usize, kind: Kind, certain: bool, reason: Option<String>, project: &str, container: String) -> Target {
    let text = texts.get(path);
    let found = text.as_deref().map(|t| line_col(t, pos as usize));
    let (line, column, text, len) = match found {
        Some(Some((l, c, line, at))) => {
            let end = (at + name_len).min(line.len());
            let end = if line.is_char_boundary(end) { end } else { at };
            let (ex, mark) = crate::search::excerpt(line, Some(at..end));
            let len = line[at..end].encode_utf16().count() as u32;
            (l, c, (ex, mark), len)
        }
        Some(None) => (0, 1, (String::new(), None), 0),
        None => (1, 1, (String::new(), None), 0),
    };
    Target { path: path.to_string(), line, column, len, text: text.0, mark: text.1, kind, certain, reason, project: project.to_string(), container }
}

impl Resolver<'_> {
    /// Nome dei tipi che contengono una dichiarazione: `Esterno.Interno`.
    pub fn container(&self, d: D) -> String {
        let mut names = vec![];
        let mut cur = self.parent(d);
        while let Some(c) = cur {
            let n = self.name(c);
            if !n.is_empty() {
                names.push(n);
            }
            cur = self.parent(c);
        }
        names.reverse();
        names.join(".")
    }

    pub fn target_of(&self, texts: &Texts, d: D, certain: bool, reason: Option<String>) -> Target {
        let f = &self.idx.files[d.0 as usize];
        let x = self.decl(d);
        let len = if x.kind == Kind::Component { 0 } else { self.s(x.name).len() };
        target(texts, &f.path, x.pos, len, x.kind, certain, reason, self.project_name(d.0), self.container(d))
    }

    /// Ordine di REQ-561: certi prima, poi stesso file, stesso progetto, progetti visibili, altri; poi percorso e riga.
    /// Tra le parti di un tipo prima il file `.razor`, poi quello senza suffisso, poi `.razor.cs` e `.Designer.cs`.
    pub fn sort_targets(&self, from: u32, targets: &mut [Target]) {
        let here = &self.idx.files[from as usize];
        let proj = here.proj;
        let rank = |t: &Target| {
            let f = self.idx.file(&t.path);
            let p = f.map_or(NONE, |f| self.idx.files[f as usize].proj);
            let place = if t.path == *here.path {
                0
            } else if p == proj && p != NONE {
                1
            } else if f.is_some_and(|f| self.visible(from).is_none_or(|v| v.binary_search(&self.idx.files[f as usize].proj).is_ok())) {
                2
            } else {
                3
            };
            let lower = t.path.to_ascii_lowercase();
            let suffix = if lower.ends_with(".razor") {
                (0, 0)
            } else if lower.ends_with(".designer.cs") {
                (3, 0)
            } else if lower.ends_with(".razor.cs") {
                (2, 0)
            } else {
                // Tra i file C# prima quello senza altri punti nel nome: `Ordine.cs` prima di `Ordine.Parte.cs`.
                (1, lower.rsplit('/').next().unwrap_or("").matches('.').count())
            };
            (!t.certain, place, suffix, t.path.clone(), t.line)
        };
        targets.sort_by_cached_key(rank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_columns_in_utf16() {
        let t = "uno\r\ndue è😀x\n";
        let p = t.find('x').unwrap();
        let (l, c, line, at) = line_col(t, p).unwrap();
        assert_eq!((l, c, line, at), (2, 8, "due è😀x", p - 5));
        assert_eq!(offset(t, 2, 8), Some(p));
        assert_eq!(offset(t, 1, 1), Some(0));
    }
}
