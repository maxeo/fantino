//! Struttura di un file C#: namespace, tipi, membri, parametri e `using`, senza entrare nei corpi dei metodi
//! (REQ-524). I corpi restano come intervalli di token, letti solo quando serve (`scope.rs`).
use super::lex::{K, Tok, matching};
use super::typ::{parse_type, text};
use serde::Serialize;

pub(crate) const NONE: u32 = u32::MAX;

/// Genere di una dichiarazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, serde::Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum Kind {
    Class,
    Struct,
    Interface,
    Enum,
    Record,
    Delegate,
    Method,
    Constructor,
    Property,
    Indexer,
    Field,
    Event,
    EnumMember,
    /// Parametro di un costruttore primario (REQ-548).
    Parameter,
    TypeParameter,
    /// Blocco `extension(...)` dentro una classe statica (REQ-551): non ha nome.
    Extension,
    Local,
    LocalFunction,
    /// Componente Razor: la classe del file `.razor` (REQ-546).
    Component,
}

impl Kind {
    pub fn is_type(self) -> bool {
        matches!(self, Kind::Class | Kind::Struct | Kind::Interface | Kind::Enum | Kind::Record | Kind::Delegate | Kind::Component)
    }
    pub(crate) fn from_u8(v: u8) -> Option<Kind> {
        const ALL: [Kind; 19] = [
            Kind::Class, Kind::Struct, Kind::Interface, Kind::Enum, Kind::Record, Kind::Delegate, Kind::Method, Kind::Constructor,
            Kind::Property, Kind::Indexer, Kind::Field, Kind::Event, Kind::EnumMember, Kind::Parameter, Kind::TypeParameter,
            Kind::Extension, Kind::Local, Kind::LocalFunction, Kind::Component,
        ];
        ALL.get(v as usize).copied()
    }
}

/// Modificatori e altre caratteristiche di una dichiarazione, come bit.
pub(crate) mod m {
    pub const PARTIAL: u32 = 1;
    pub const STATIC: u32 = 1 << 1;
    pub const ABSTRACT: u32 = 1 << 2;
    pub const VIRTUAL: u32 = 1 << 3;
    pub const OVERRIDE: u32 = 1 << 4;
    pub const SEALED: u32 = 1 << 5;
    pub const PRIVATE: u32 = 1 << 6;
    pub const CONST: u32 = 1 << 7;
    /// Proprietà con `[Parameter]` o `[CascadingParameter]` (REQ-544).
    pub const PARAMETER: u32 = 1 << 8;
    /// Metodo con `this` sul primo parametro, o membro di un blocco `extension` (REQ-551).
    pub const EXTENSION: u32 = 1 << 9;
    /// Proprietà nata da un parametro di un record (REQ-548).
    pub const RECORD_PARAM: u32 = 1 << 10;
    /// Struct o interfaccia scritta come record struct: serve solo a non trattarla come classe madre.
    pub const VALUE: u32 = 1 << 11;
    /// Proprietà dichiarata con `@inject` in un file Razor (REQ-542).
    pub const INJECT: u32 = 1 << 12;
    /// Tipo scritto come `record`.
    pub const RECORD: u32 = 1 << 13;
    /// Implementazione esplicita: `void IServizio.Salva()` (REQ-571).
    pub const EXPLICIT: u32 = 1 << 14;
}

/// Parametro di un metodo, di un costruttore, di un delegate o di un indicizzatore.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Param {
    pub name: String,
    pub tok: u32,
    pub pos: u32,
    pub ty: String,
    pub flags: u8,
}

pub(crate) mod pf {
    pub const DEFAULT: u8 = 1;
    pub const PARAMS: u8 = 2;
    pub const THIS: u8 = 4;
}

#[derive(Debug, Clone)]
pub(crate) struct Decl {
    pub name: String,
    pub kind: Kind,
    /// Token del nome, `NONE` per le dichiarazioni sintetiche (componenti Razor).
    pub tok: u32,
    /// Byte del nome nel testo.
    pub pos: u32,
    /// Tipo o blocco che contiene la dichiarazione.
    pub parent: u32,
    pub ns: String,
    pub mods: u32,
    /// Parametri di tipo.
    pub arity: u8,
    /// Tipo scritto: di una proprietà, di un campo, di un parametro o il tipo restituito di un metodo.
    pub ty: String,
    /// Tipi da cui eredita come sono scritti (REQ-550).
    pub bases: Vec<String>,
    pub params: Vec<Param>,
    pub cond: u32,
    /// Token della dichiarazione intera e, per i tipi, delle graffe del corpo.
    pub span: (u32, u32),
    pub body: (u32, u32),
    /// Indice dopo l'ultima dichiarazione contenuta.
    pub end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) enum UsingKind {
    Namespace,
    Static,
    Alias,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Using {
    pub kind: UsingKind,
    pub global: bool,
    pub alias: String,
    pub target: String,
    pub tok: u32,
}

/// Parte del file con codice da leggere per le variabili locali.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Body {
    pub owner: u32,
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Syntax<'a> {
    pub toks: Vec<Tok<'a>>,
    pub decls: Vec<Decl>,
    pub usings: Vec<Using>,
    pub bodies: Vec<Body>,
    /// Namespace dichiarati, per riconoscere i loro nomi (REQ-558).
    pub namespaces: Vec<String>,
}

const MODIFIERS: [&str; 20] = [
    "public", "private", "protected", "internal", "static", "abstract", "virtual", "override", "sealed", "readonly", "const",
    "volatile", "extern", "unsafe", "new", "partial", "async", "required", "file", "fixed",
];

pub(crate) struct Parser<'a> {
    pub s: Syntax<'a>,
}

impl<'a> Parser<'a> {
    pub fn new(toks: Vec<Tok<'a>>) -> Self {
        Parser { s: Syntax { toks, ..Default::default() } }
    }

    pub(super) fn t(&self, i: usize) -> Option<&Tok<'a>> {
        self.s.toks.get(i)
    }

    pub(super) fn is(&self, i: usize, t: &str) -> bool {
        self.t(i).is_some_and(|x| x.is(t))
    }

    pub(super) fn ident(&self, i: usize) -> bool {
        self.t(i).is_some_and(|x| x.ident())
    }

    /// File C# intero.
    pub fn file(mut self) -> Syntax<'a> {
        let n = self.s.toks.len();
        self.members(0, n, NONE, String::new(), true);
        self.s
    }

    /// Salta `[...]` e restituisce gli attributi trovati: serve solo sapere se c'è `[Parameter]`.
    pub(super) fn attributes(&self, mut i: usize, mods: &mut u32) -> usize {
        while self.is(i, "[") {
            let end = matching(&self.s.toks, i);
            for j in i + 1..end {
                let t = &self.s.toks[j];
                let prev_ok = self.is(j - 1, "[") || self.is(j - 1, ",") || self.is(j - 1, ":");
                if t.ident() && prev_ok {
                    let name = t.t.strip_suffix("Attribute").unwrap_or(t.t);
                    if name == "Parameter" || name == "CascadingParameter" {
                        *mods |= m::PARAMETER;
                    }
                }
            }
            i = end + 1;
        }
        i
    }

    fn modifiers(&self, mut i: usize, mods: &mut u32) -> usize {
        loop {
            let Some(t) = self.t(i) else { return i };
            // Una parola chiave contestuale è un modificatore solo se dopo viene ancora una dichiarazione.
            let contextual = t.ident() && matches!(t.t, "partial" | "async" | "required" | "file");
            if contextual && !(self.ident(i + 1) || self.t(i + 1).is_some_and(|n| n.k == K::Kw)) {
                return i;
            }
            if !MODIFIERS.contains(&t.t) || t.k == K::Str {
                return i;
            }
            *mods |= match t.t {
                "partial" => m::PARTIAL,
                "static" => m::STATIC,
                "abstract" => m::ABSTRACT,
                "virtual" => m::VIRTUAL,
                "override" => m::OVERRIDE,
                "sealed" => m::SEALED,
                "private" => m::PRIVATE,
                "const" => m::CONST,
                _ => 0,
            };
            i += 1;
        }
    }

    /// Membri tra `i` e `end`. `top` vale per il livello del file, dove possono esserci istruzioni.
    pub(super) fn members(&mut self, mut i: usize, end: usize, parent: u32, mut ns: String, top: bool) {
        let mut statements: Option<usize> = None;
        while i < end {
            let start = i;
            if self.is(i, ";") {
                i += 1;
                continue;
            }
            if top && (self.is(i, "using") || (self.is(i, "global") && self.is(i + 1, "using"))) && !self.is(i + 1, "(") {
                if let Some(next) = self.using(i, end) {
                    i = next;
                    continue;
                }
            }
            // Attributi dell'assembly: non sono istruzioni.
            if self.is(i, "[") && (self.is(i + 1, "assembly") || self.is(i + 1, "module")) && self.is(i + 2, ":") {
                i = matching(&self.s.toks, i) + 1;
                continue;
            }
            if self.is(i, "extern") && self.is(i + 1, "alias") {
                i = self.skip_statement(i, end);
                continue;
            }
            if self.is(i, "namespace") {
                let mut j = i + 1;
                let mut name = String::new();
                while self.ident(j) || self.is(j, ".") {
                    name.push_str(self.s.toks[j].t);
                    j += 1;
                }
                let full = if ns.is_empty() { name } else { format!("{ns}.{name}") };
                self.add_namespaces(&full);
                if self.is(j, ";") {
                    ns = full;
                    i = j + 1;
                } else if self.is(j, "{") {
                    let close = matching(&self.s.toks, j).min(end);
                    self.members(j + 1, close, NONE, full, true);
                    i = close + 1;
                } else {
                    i = j;
                }
                continue;
            }
            let mut mods = 0;
            let j = self.attributes(i, &mut mods);
            let j = self.modifiers(j, &mut mods);
            if let Some(next) = self.type_decl(start, j, mods, parent, &ns, end) {
                i = next;
                continue;
            }
            if top && parent == NONE {
                // Istruzioni di primo livello: fino alla prima dichiarazione di tipo o namespace (REQ-555).
                statements.get_or_insert(i);
                i = self.skip_statement(i, end);
                continue;
            }
            i = self.member(start, j, mods, parent, &ns, end);
        }
        if let Some(from) = statements {
            self.s.bodies.push(Body { owner: NONE, from: from as u32, to: end as u32 });
            // Le istruzioni di primo livello stanno nella classe `Program` (REQ-555), che nasce qui.
            let t = &self.s.toks[from];
            let n = self.s.decls.len() as u32;
            self.s.decls.push(Decl {
                name: "Program".into(),
                kind: Kind::Class,
                tok: NONE,
                pos: t.s,
                parent: NONE,
                ns: String::new(),
                mods: m::PARTIAL,
                arity: 0,
                ty: String::new(),
                bases: vec![],
                params: vec![],
                cond: 0,
                span: (from as u32, end as u32),
                body: (from.saturating_sub(1) as u32, end as u32),
                end: n + 1,
            });
        }
    }

    /// Fine di un'istruzione o di un membro non riconosciuto: dopo `;` o dopo il blocco `{}` a profondità zero.
    pub(crate) fn skip_statement(&self, i: usize, end: usize) -> usize {
        let mut j = i;
        while j < end {
            let t = &self.s.toks[j];
            if t.is(";") {
                return j + 1;
            }
            if t.is("(") || t.is("[") {
                j = matching(&self.s.toks, j) + 1;
                continue;
            }
            if t.is("{") {
                j = matching(&self.s.toks, j) + 1;
                // Dopo un blocco l'istruzione continua solo con else, catch, finally o while di un do.
                if !(self.is(j, "else") || self.is(j, "catch") || self.is(j, "finally") || self.is(j, "while") || self.is(j, ")") || self.is(j, ",") || self.is(j, ".")) {
                    // Un inizializzatore `= new X { ... };` continua fino al punto e virgola.
                    if self.is(j, ";") {
                        return j + 1;
                    }
                    return j;
                }
                continue;
            }
            j += 1;
        }
        end
    }

    pub(crate) fn type_members(&mut self, from: usize, to: usize, parent: u32, ns: &str) {
        self.members(from, to, parent, ns.to_string(), false);
    }

    pub(crate) fn decl(&self, name_tok: usize, kind: Kind, parent: u32, ns: &str, mods: u32, start: usize) -> Decl {
        let t = &self.s.toks[name_tok];
        Decl {
            name: t.t.to_string(),
            kind,
            tok: name_tok as u32,
            pos: t.s,
            parent,
            ns: ns.to_string(),
            mods,
            arity: 0,
            ty: String::new(),
            bases: vec![],
            params: vec![],
            cond: t.cond,
            span: (start as u32, name_tok as u32 + 1),
            body: (NONE, NONE),
            end: 0,
        }
    }

    /// Parametri tra parentesi in `i`; restituisce la fine dopo `)`.
    pub(crate) fn params(&self, i: usize) -> (usize, Vec<Param>) {
        let close = matching(&self.s.toks, i);
        let mut out = vec![];
        let mut j = i + 1;
        while j < close {
            let mut flags = 0;
            let mut ignored = 0;
            j = self.attributes(j, &mut ignored);
            while let Some(t) = self.t(j) {
                match t.t {
                    "this" => flags |= pf::THIS,
                    "params" => flags |= pf::PARAMS,
                    "ref" | "out" | "in" | "readonly" | "scoped" if t.k != K::Str => {}
                    _ => break,
                }
                j += 1;
            }
            let ty_end = parse_type(&self.s.toks, j).filter(|&e| e < close && self.ident(e));
            let next = self.s.toks[j..close].iter().position(|t| t.is(",")).map_or(close, |p| p + j);
            // La virgola dentro un generico o un valore predefinito non chiude il parametro.
            let next = self.param_end(j, close).unwrap_or(next);
            if let Some(e) = ty_end {
                let ty = text(&self.s.toks, j, e);
                if self.is(e + 1, "=") {
                    flags |= pf::DEFAULT;
                }
                out.push(Param { name: self.s.toks[e].t.to_string(), tok: e as u32, pos: self.s.toks[e].s, ty, flags });
            }
            j = next + 1;
        }
        (close + 1, out)
    }

}
