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
    /// Inizio di ogni riga, calcolato al primo risultato nel file: con migliaia di risultati nello stesso file il numero
    /// di riga non si ricava contando ogni volta gli a capo dall'inizio.
    starts: RefCell<HashMap<String, std::rc::Rc<Vec<usize>>>>,
    /// Ultimo punto collocato in ogni file: con molti risultati sulla stessa riga, in ordine, colonna e parte mostrata
    /// si contano dal punto precedente e non dall'inizio della riga (REQ-591).
    cursors: RefCell<HashMap<String, Cursor>>,
}

#[derive(Clone, Copy)]
struct Cursor {
    line: usize,
    pos: usize,
    /// Unità UTF-16 e caratteri dall'inizio della riga a `pos`.
    units: u32,
    chars: usize,
    /// Byte e caratteri degli spazi all'inizio della riga.
    lead: usize,
    lead_chars: usize,
}

/// Un byte collocato nella sua riga.
struct Place<'t> {
    line: u32,
    column: u32,
    /// Testo della riga senza a capo, byte e carattere del punto nella riga.
    text: &'t str,
    at: usize,
    chars: usize,
    lead: usize,
    lead_chars: usize,
}

impl<'a> Texts<'a> {
    pub fn new(idx: &'a Index, unsaved: &'a HashMap<String, String>) -> Self {
        Texts { idx, unsaved, cache: RefCell::default(), starts: RefCell::default(), cursors: RefCell::default() }
    }

    /// Come `line_col`, contando dal punto precedente se è sulla stessa riga e prima di `pos`. `None` se il byte non
    /// è all'inizio di un carattere.
    fn place<'t>(&self, path: &str, text: &'t str, pos: usize) -> Option<Place<'t>> {
        let pos = pos.min(text.len());
        if !text.is_char_boundary(pos) {
            return None;
        }
        let starts = self.starts(path, text);
        let line = starts.partition_point(|&s| s <= pos).max(1);
        let start = starts[line - 1];
        let end = starts.get(line).map_or(text.len(), |&s| s - 1);
        let row = text[start..end].trim_end_matches('\r');
        let mut cursors = self.cursors.borrow_mut();
        let c = cursors.get(path).filter(|c| c.line == line && c.pos <= pos).copied().unwrap_or_else(|| {
            let lead = row.len() - row.trim_start().len();
            Cursor { line, pos: start, units: 0, chars: 0, lead, lead_chars: row[..lead].chars().count() }
        });
        let gap = &text[c.pos..pos];
        let c = Cursor { pos, units: c.units + gap.encode_utf16().count() as u32, chars: c.chars + gap.chars().count(), ..c };
        match cursors.get_mut(path) {
            Some(x) => *x = c,
            None => {
                cursors.insert(path.to_string(), c);
            }
        }
        Some(Place { line: line as u32, column: c.units + 1, text: row, at: pos - start, chars: c.chars, lead: c.lead, lead_chars: c.lead_chars })
    }

    fn starts(&self, path: &str, text: &str) -> std::rc::Rc<Vec<usize>> {
        self.starts
            .borrow_mut()
            .entry(path.to_string())
            .or_insert_with(|| std::rc::Rc::new(std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect()))
            .clone()
    }

    pub fn get(&self, path: &str) -> Option<std::rc::Rc<String>> {
        if let Some(t) = self.cache.borrow().get(path) {
            return t.clone();
        }
        let t = match self.unsaved.get(path).filter(|_| self.idx.disk_state(path) == file::State::Ok) {
            Some(t) => Some(file::lf(t.clone())),
            None => std::fs::read(self.idx.root.join(path)).ok().and_then(|b| file::decode(&b).ok()),
        }
        .map(std::rc::Rc::new);
        self.cache.borrow_mut().insert(path.to_string(), t.clone());
        t
    }
}

/// Riga (da 1), colonna UTF-16 (da 1) e testo della riga di un byte. `None` se il byte non è all'inizio di un carattere,
/// per esempio con un indice letto da un testo diverso: allora il risultato è assente, non un panic.
#[cfg(test)]
pub(crate) fn line_col(text: &str, pos: usize) -> Option<(u32, u32, &str, usize)> {
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    line_col_in(text, pos, &starts)
}

/// Come `line_col`, con l'inizio delle righe già calcolato.
#[cfg(test)]
fn line_col_in<'t>(text: &'t str, pos: usize, starts: &[usize]) -> Option<(u32, u32, &'t str, usize)> {
    let pos = pos.min(text.len());
    if !text.is_char_boundary(pos) {
        return None;
    }
    let line = starts.partition_point(|&s| s <= pos).max(1);
    let start = starts[line - 1];
    let end = text[pos..].find('\n').map_or(text.len(), |i| pos + i);
    let line = line as u32;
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
    let found = text.as_deref().map(|t| texts.place(path, t, pos as usize));
    let (line, column, text, len) = match found {
        Some(Some(p)) => {
            let row = p.text;
            let end = (p.at + name_len).min(row.len());
            let end = if row.is_char_boundary(end) { end } else { p.at };
            let len = row[p.at..end].encode_utf16().count() as u32;
            (p.line, p.column, shown(&p, end), len)
        }
        Some(None) => (0, 1, (String::new(), None), 0),
        None => (1, 1, (String::new(), None), 0),
    };
    Target { path: path.to_string(), line, column, len, text: text.0, mark: text.1, kind, certain, reason, project: project.to_string(), container }
}

/// Riga mostrata e parte da evidenziare, come `excerpt::excerpt`, leggendo solo intorno al nome: con migliaia di nomi
/// su una riga lunga non si rilegge la riga intera per ognuno (REQ-591).
fn shown(p: &Place, end: usize) -> (String, Option<[usize; 2]>) {
    let row = p.text;
    let last = row.trim_end().len();
    if p.at < p.lead || p.at >= end || end > last {
        return crate::excerpt::excerpt(row, Some(p.at..end));
    }
    let a = p.chars - p.lead_chars;
    let part = Some((a, a + row[p.at..end].chars().count()));
    let skip = crate::excerpt::skip_for(part);
    // Il carattere `skip` della riga senza spazi sta `a - skip` caratteri prima del nome.
    let from = if skip == 0 { p.lead } else { row[p.lead..p.at].char_indices().rev().nth(a - skip - 1).map_or(p.lead, |(i, _)| p.lead + i) };
    crate::excerpt::shown(row[from..last].chars(), skip, part)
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

    /// Posto rispetto al file `from` (REQ-561): stesso file, stesso progetto, progetti visibili, altri.
    fn place(&self, from: u32, t: &Target) -> u8 {
        let here = &self.idx.files[from as usize];
        let f = self.idx.file(&t.path);
        let p = f.map_or(NONE, |f| self.idx.files[f as usize].proj);
        if t.path == *here.path {
            0
        } else if p == here.proj && p != NONE {
            1
        } else if f.is_some_and(|f| self.visible(from).is_none_or(|v| v.binary_search(&self.idx.files[f as usize].proj).is_ok())) {
            2
        } else {
            3
        }
    }

    /// Ordine di REQ-561: certi prima, poi stesso file, stesso progetto, progetti visibili, altri; poi percorso e riga.
    /// `parts[i]` è lo stesso per le parti di uno stesso tipo `partial`: stanno insieme al posto della migliore, e tra
    /// loro vengono prima il file `.razor`, poi quello senza suffisso, poi `.razor.cs` e `.Designer.cs`.
    pub fn sort_targets(&self, from: u32, targets: &mut Vec<Target>, parts: &[Option<D>]) {
        let base: Vec<(bool, u8, String, u32)> = targets.iter().map(|t| (!t.certain, self.place(from, t), t.path.clone(), t.line)).collect();
        let mut lead: HashMap<D, (bool, u8, String, u32)> = HashMap::new();
        for (b, g) in base.iter().zip(parts) {
            if let Some(g) = g {
                let e = lead.entry(*g).or_insert_with(|| b.clone());
                if b < e {
                    *e = b.clone();
                }
            }
        }
        let mut ranked: Vec<_> = targets
            .drain(..)
            .zip(base)
            .enumerate()
            .map(|(i, (t, b))| match parts.get(i).copied().flatten() {
                Some(g) => ((lead[&g].clone(), suffix(&t.path), b), t),
                None => ((b.clone(), (0, 0), b), t),
            })
            .collect();
        ranked.sort_by(|a, b| a.0.cmp(&b.0));
        targets.extend(ranked.into_iter().map(|(_, t)| t));
    }

    /// Le dichiarazioni che sono parti di uno stesso tipo `partial` hanno la stessa chiave (REQ-561).
    pub fn part_keys(&self, cands: &[D]) -> Vec<Option<D>> {
        let key = |d: D| {
            let p = if self.decl(d).kind.is_type() { self.parts(d) } else { vec![] };
            if p.len() > 1 { p.into_iter().min() } else { None }
        };
        cands.iter().map(|&d| key(d)).collect()
    }
}

/// Priorità tra le parti di un tipo: `Ordine.cs` prima di `Ordine.Parte.cs`, poi `.razor.cs` e `.Designer.cs`.
fn suffix(path: &str) -> (u8, usize) {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".razor") {
        (0, 0)
    } else if lower.ends_with(".designer.cs") {
        (3, 0)
    } else if lower.ends_with(".razor.cs") {
        (2, 0)
    } else {
        (1, lower.rsplit('/').next().unwrap_or("").matches('.').count())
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
