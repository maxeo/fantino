//! Lettura di un file per l'indice: dal testo alla forma compatta, senza toccare l'indice (si fa in parallelo).
use super::intern::hash;
use super::build::Cancel;
use super::lex::{K, Lexer};
use super::project::{self, ProjectFile};
use super::razor::{self, RazorInfo};
use super::syntax::{Decl, Parser, Syntax, Using};

/// File oltre questa dimensione restano fuori dall'indice (REQ-535, come REQ-104).
pub(crate) const MAX_SIZE: u64 = crate::document::LARGE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Lang {
    Cs,
    Razor,
    Cshtml,
    Project,
    Props,
}

impl Lang {
    pub fn of(rel: &str) -> Option<Lang> {
        let l = rel.to_ascii_lowercase();
        Some(if l.ends_with(".cs") {
            Lang::Cs
        } else if l.ends_with(".razor") {
            Lang::Razor
        } else if l.ends_with(".cshtml") {
            Lang::Cshtml
        } else if project::is_project(&l) {
            Lang::Project
        } else if project::is_props(rel) {
            Lang::Props
        } else {
            return None;
        })
    }
    pub fn from_u8(v: u8) -> Option<Lang> {
        [Lang::Cs, Lang::Razor, Lang::Cshtml, Lang::Project, Lang::Props].get(v as usize).copied()
    }
}

/// Stato di lettura di un file (REQ-535).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum State {
    Ok,
    TooBig,
    Unreadable,
}

/// Un file letto, con le stringhe ancora da internare.
#[derive(Debug, Default)]
pub(crate) struct Parsed {
    pub decls: Vec<Decl>,
    pub usings: Vec<Using>,
    pub namespaces: Vec<String>,
    pub uses: Vec<u32>,
    /// `@namespace` di un file Razor, soprattutto di `_Imports.razor` (REQ-542).
    pub razor_ns: Option<String>,
    pub project: Option<ProjectFile>,
}

/// Testo di un file come lo legge l'editor, con i fine riga `\n`; `Err` con lo stato se non entra nell'indice.
pub(crate) fn decode(bytes: &[u8]) -> Result<String, State> {
    if bytes.len() as u64 > MAX_SIZE {
        return Err(State::TooBig);
    }
    match crate::text::decode(bytes) {
        crate::text::Decoded::Text { text, lossless: true, .. } => Ok(lf(text)),
        _ => Err(State::Unreadable),
    }
}

/// Fine riga `\r\n` e `\r` come `\n`, come li conta l'editor: posizioni e hash valgono così per il file su disco e
/// per il testo di una scheda (REQ-515, REQ-516).
pub(crate) fn lf(text: String) -> String {
    if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n") } else { text }
}

/// Hash del contenuto (FNV-1a a 64 bit), per riconoscere i file cambiati con la stessa data (REQ-529).
pub(crate) fn content_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Hash del testo senza `\r`, che dopo `lf` resta solo per prudenza: lo stesso per il file su disco e per una scheda.
pub(crate) fn text_hash(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in text.as_bytes() {
        if b != b'\r' {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// Annullamento che non arriva mai.
fn never() -> bool {
    false
}

/// Struttura di un file C# o Razor dal suo testo.
pub(crate) fn syntax<'a>(rel: &str, lang: Lang, text: &'a str) -> (Syntax<'a>, Option<RazorInfo>) {
    syntax_until(rel, lang, text, &never).expect("senza annullamento la lettura finisce")
}

/// Come `syntax`, ma la lettura dei token si ferma con `stop` (REQ-570): allora il risultato è `None`.
pub(crate) fn syntax_until<'a>(rel: &str, lang: Lang, text: &'a str, stop: Cancel<'a>) -> Option<(Syntax<'a>, Option<RazorInfo>)> {
    let out = match lang {
        Lang::Razor | Lang::Cshtml => {
            let name = rel.rsplit('/').next().unwrap_or(rel);
            let stem = name.split('.').next().unwrap_or(name);
            let (s, info) = razor::parse_until(text, stem, lang == Lang::Razor, Some(stop));
            (s, Some(info))
        }
        _ => {
            let mut l = Lexer::new(text);
            l.stop = Some(stop);
            let mut toks = Vec::with_capacity(text.len() / 5);
            while let Some(t) = l.next_tok() {
                toks.push(t);
            }
            if stop() {
                return None;
            }
            (Parser::new(toks).file(), None)
        }
    };
    (!stop()).then_some(out)
}

/// Nomi usati nel file, come hash ordinati: bastano per sapere in quali file cercare gli utilizzi (REQ-568).
pub(crate) fn uses(s: &Syntax, info: Option<&RazorInfo>) -> Vec<u32> {
    let mut out: Vec<u32> = s.toks.iter().filter(|t| t.k == K::Ident && !t.synth()).map(|t| hash(t.t)).collect();
    if let Some(info) = info {
        for t in &info.tags {
            out.extend(t.name.split('.').map(hash));
            out.extend(t.attrs.iter().map(|a| hash(&a.name)));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Legge un file per l'indice.
pub(crate) fn parse(rel: &str, lang: Lang, text: &str) -> Parsed {
    parse_until(rel, lang, text, &never).expect("senza annullamento la lettura finisce")
}

/// Come `parse`; `None` se `stop` diventa vero durante la lettura (REQ-570).
pub(crate) fn parse_until(rel: &str, lang: Lang, text: &str, stop: Cancel) -> Option<Parsed> {
    match lang {
        Lang::Project | Lang::Props => Some(Parsed { project: Some(project::parse(rel, text)), ..Default::default() }),
        _ => {
            let (s, info) = syntax_until(rel, lang, text, stop)?;
            let uses = uses(&s, info.as_ref());
            let razor_ns = info.and_then(|i| i.namespace);
            Some(Parsed { uses, razor_ns, decls: s.decls, usings: s.usings, namespaces: s.namespaces, project: None })
        }
    }
}
