//! Contesto del file su cui si lavora: token, locali, tipo e membro che contengono un punto, argomenti delle chiamate.
use super::build::Cancel;
use super::lex::{K, Lit, Tok, matching};
use super::lookup::{D, Resolver, Scope};
use super::nest::Nest;
use super::razor::RazorInfo;
use super::scope::{Local, locals_until};
use super::syntax::{Kind, NONE, Syntax};
use std::collections::HashMap;

pub(crate) struct Ctx<'a, 'i> {
    pub r: &'a Resolver<'i>,
    pub file: u32,
    pub src: &'a str,
    pub s: &'a Syntax<'a>,
    pub razor: Option<&'a RazorInfo>,
    pub locals: Vec<Local>,
    /// Token non sintetici ordinati per posizione: nei file Razor i token dei membri e del markup stanno in due
    /// flussi. Serve a trovare il token di un punto senza scorrere tutto il file, che con migliaia di occorrenze dello
    /// stesso nome renderebbe la ricerca degli utilizzi quadratica (REQ-591).
    order: Vec<u32>,
    /// Indici per non scorrere tutto il file a ogni occorrenza (REQ-591): corpi dei tipi, membri e tipi interi, con il
    /// numero della dichiarazione; primo componente o tipo di un file Razor.
    types: Nest,
    members: Nest,
    type_spans: Nest,
    first_type: Option<usize>,
    /// Intestazioni dei tipi, tra il nome e la graffa: basi e vincoli.
    pub headers: Nest,
    /// Prima dichiarazione con il nome nel token.
    decl_by_tok: HashMap<u32, u32>,
    /// Variabili locali per nome, con il tratto in cui sono visibili, e per token.
    by_name: HashMap<&'a str, Nest>,
    by_tok: HashMap<u32, u32>,
    /// Nomi dei tag e degli attributi di un file Razor, con l'intervallo in cui si trovano: (tag, 0 per il nome o
    /// attributo + 1, inizio), nell'ordine in cui `at_razor` li prova.
    tags: Nest,
    tag_names: Vec<(u32, u32, u32)>,
    /// Valori degli attributi Razor: (tag, attributo).
    values: Nest,
    value_attrs: Vec<(u32, u32)>,
    /// Profondità delle valutazioni annidate degli inizializzatori, contro i cicli.
    pub depth: std::cell::Cell<u8>,
}

/// Tipo evidente di un argomento (REQ-540): letterali, `new T(...)`, variabili con il tipo scritto.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Arg {
    Lit(Lit),
    Str,
    Bool,
    Char,
    Null,
    Type(String),
    Unknown,
}

impl<'a, 'i> Ctx<'a, 'i> {
    /// Contesto del file; `None` se `stop` diventa vero mentre si leggono le variabili locali (REQ-570).
    pub fn new(r: &'a Resolver<'i>, file: u32, src: &'a str, s: &'a Syntax<'a>, razor: Option<&'a RazorInfo>, stop: Option<Cancel<'a>>) -> Option<Self> {
        let mut order: Vec<u32> = (0..s.toks.len() as u32).filter(|&i| !s.toks[i as usize].synth()).collect();
        // In un file C# i token sono già in ordine; in un file Razor sono due tratti ordinati.
        if !order.is_sorted_by_key(|&i| s.toks[i as usize].s) {
            order.sort_by_key(|&i| (s.toks[i as usize].s, i));
        }
        let d = &s.decls;
        let all = || d.iter().enumerate().map(|(k, x)| (k as u32, x));
        let types = Nest::new(all().filter(|(_, x)| x.kind.is_type() && x.body.0 != NONE).map(|(k, x)| (x.body.0 + 1, x.body.1, k)));
        let members = Nest::new(all().filter(|(_, x)| !x.kind.is_type() && x.kind != Kind::TypeParameter).map(|(k, x)| (x.span.0, x.span.1, k)));
        let type_spans = Nest::new(all().filter(|(_, x)| x.kind.is_type()).map(|(k, x)| (x.span.0, x.span.1, k)));
        let first_type = d.iter().position(|x| x.kind == Kind::Component || x.kind.is_type());
        let headers = Nest::new(all().filter(|(_, x)| x.kind.is_type() && x.tok != NONE && x.body.0 != NONE).map(|(k, x)| (x.tok + 1, x.body.0, k)));
        let mut decl_by_tok = HashMap::new();
        for (k, x) in all() {
            decl_by_tok.entry(x.tok).or_insert(k);
        }
        let locals = locals_until(s, stop)?;
        let mut scopes: HashMap<&'a str, Vec<(u32, u32, u32)>> = HashMap::new();
        let mut by_tok = HashMap::new();
        for (k, l) in locals.iter().enumerate() {
            scopes.entry(s.toks[l.tok as usize].t).or_default().push((l.scope.0, l.scope.1, k as u32));
            by_tok.entry(l.tok).or_insert(k as u32);
        }
        let by_name = scopes.into_iter().map(|(n, v)| (n, Nest::new(v))).collect();
        let mut tag_names = vec![];
        let mut spans = vec![];
        let mut value_attrs = vec![];
        let mut value_spans = vec![];
        for (ti, tag) in razor.iter().flat_map(|i| i.tags.iter()).enumerate() {
            let ti = ti as u32;
            let len = tag.name.len() as u32;
            for p in [tag.pos, tag.close].into_iter().filter(|&p| p != NONE) {
                spans.push((p, p.saturating_add(len + 1)));
                tag_names.push((ti, 0, p));
            }
            for (j, a) in tag.attrs.iter().enumerate() {
                spans.push((a.pos, a.pos.saturating_add(a.name.len() as u32 + 1)));
                tag_names.push((ti, j as u32 + 1, a.pos));
                if let Some(v) = a.value {
                    value_spans.push(v);
                    value_attrs.push((ti, j as u32));
                }
            }
        }
        let numbered = |v: Vec<(u32, u32)>| Nest::new(v.into_iter().enumerate().map(|(k, (a, b))| (a, b, k as u32)));
        let (tags, values) = (numbered(spans), numbered(value_spans));
        Some(Ctx {
            r, file, src, s, razor, locals, order, types, members, type_spans, first_type, headers, decl_by_tok, by_name, by_tok, tags, tag_names,
            values, value_attrs, depth: Default::default(),
        })
    }

    /// Dichiarazione del file con il nome nel token `tok`.
    pub fn decl_at(&self, tok: u32) -> Option<u32> {
        self.decl_by_tok.get(&tok).copied()
    }

    /// Primo attributo Razor, nell'ordine dei tag, il cui valore contiene il byte `pos`: (tag, attributo).
    pub fn value_at(&self, pos: u32) -> Option<(usize, usize)> {
        self.values.at(pos).into_iter().min().map(|k| self.value_attrs[k as usize]).map(|(t, a)| (t as usize, a as usize))
    }

    /// Nome di tag o di attributo di un file Razor che contiene il byte `off`: il primo nell'ordine dei tag.
    pub fn tag_name_at(&self, off: u32) -> Option<(u32, u32, u32)> {
        self.tags.at(off).into_iter().min().map(|k| self.tag_names[k as usize])
    }

    /// Prima variabile locale dichiarata nel token `tok`.
    pub fn local_of(&self, tok: u32) -> Option<&Local> {
        self.by_tok.get(&tok).map(|&k| &self.locals[k as usize])
    }

    pub fn t(&self, i: usize) -> Option<&Tok<'a>> {
        self.s.toks.get(i)
    }

    pub fn is(&self, i: usize, t: &str) -> bool {
        self.t(i).is_some_and(|x| x.is(t))
    }

    pub fn ident(&self, i: usize) -> bool {
        self.t(i).is_some_and(|x| x.ident())
    }

    /// Primo token, nell'ordine dei token, tra quelli non sintetici vicini al byte `off` che rispetta `keep`: i due che
    /// iniziano prima o in `off` e quello dopo. Basta, perché i token non sintetici non si sovrappongono.
    pub fn token_near(&self, off: u32, keep: impl Fn(&Tok) -> bool) -> Option<usize> {
        let toks = &self.s.toks;
        let k = self.order.partition_point(|&i| toks[i as usize].s <= off);
        let near = &self.order[k.saturating_sub(2)..(k + 1).min(self.order.len())];
        near.iter().map(|&i| i as usize).filter(|&i| keep(&toks[i])).min()
    }

    /// Token di un nome che contiene il byte `off` (anche subito dopo la fine del nome).
    pub fn token_at(&self, off: usize) -> Option<usize> {
        let off = off as u32;
        // `@nome`: anche la chiocciola fa parte del nome (REQ-523).
        let at = |t: &Tok| t.s > 0 && off + 1 == t.s && self.src.as_bytes().get(off as usize) == Some(&b'@');
        let found = self.token_near(off, |t| t.ident() && (t.s <= off && off < t.e || at(t)));
        found.or_else(|| self.token_near(off, |t| t.ident() && t.e == off))
    }

    /// Ambito del token `i`: tipi che lo contengono, membro e namespace.
    pub fn scope_at(&self, i: usize) -> Scope {
        let i = i as u32;
        // Tipi che contengono il punto, dal più interno: nell'ordine delle dichiarazioni il contenitore viene prima.
        let mut types = self.types.at(i);
        types.sort_unstable_by(|a, b| b.cmp(a));
        let chain: Vec<D> = types.into_iter().map(|k| (self.file, k)).collect();
        let member = self.members.at(i).into_iter().max().map(|k| (self.file, k));
        // Fuori dai corpi (basi, attributi, direttive Razor) vale il namespace del tipo che si sta dichiarando o,
        // in un file Razor, quello del componente.
        let outer = || {
            let k = self.type_spans.at(i).into_iter().min().map(|k| k as usize).or_else(|| self.razor.and(self.first_type))?;
            Some(self.r.s(self.r.decl((self.file, k as u32)).ns).to_string())
        };
        let ns = chain.first().map(|&t| self.r.s(self.r.decl(t).ns).to_string()).or_else(outer).unwrap_or_default();
        Scope { file: self.file, ns, chain, member }
    }

    /// Variabile locale, parametro o parametro di tipo visibile in `i` con quel nome: il più interno (REQ-537, passo 1).
    pub fn local(&self, i: usize, name: &str) -> Option<&Local> {
        let i = i as u32;
        let mut found = self.by_name.get(name)?.at(i);
        // Nell'ordine delle variabili, come con la scansione di tutte: a parità vince l'ultima.
        found.sort_unstable();
        found
            .into_iter()
            .map(|k| &self.locals[k as usize])
            .filter(|l| l.anywhere || l.tok <= i)
            .max_by_key(|l| (l.scope.0, std::cmp::Reverse(l.scope.1), l.tok))
    }

    /// Argomenti della chiamata con `(` in `open`: intervalli di token.
    pub fn args(&self, open: usize) -> Vec<(usize, usize)> {
        let close = matching(&self.s.toks, open);
        let mut out = vec![];
        let mut k = open + 1;
        if k >= close {
            return out;
        }
        let mut start = k;
        while k < close {
            let t = &self.s.toks[k];
            if t.k == K::Punct && matches!(t.t, "(" | "[" | "{") {
                k = matching(&self.s.toks, k) + 1;
                continue;
            }
            if t.is("<") {
                if let Some(e) = super::typ::generic_in_expr(&self.s.toks, k) {
                    k = e;
                    continue;
                }
            }
            if t.is(",") {
                out.push((start, k));
                start = k + 1;
            }
            k += 1;
        }
        out.push((start, close));
        out
    }

    /// Tipo evidente di un argomento.
    pub fn arg(&self, (a, b): (usize, usize)) -> Arg {
        // Un argomento con nome `x: valore` si valuta dal valore.
        let a = if self.ident(a) && self.is(a + 1, ":") { a + 2 } else { a };
        if b != a + 1 {
            if self.is(a, "new") {
                if let Some(e) = super::typ::parse_type(&self.s.toks, a + 1) {
                    if self.is(e, "(") || self.is(e, "{") {
                        return Arg::Type(super::typ::text(&self.s.toks, a + 1, e));
                    }
                }
            }
            if self.is(a, "-") && b == a + 2 {
                return self.arg((a + 1, b));
            }
            return Arg::Unknown;
        }
        let t = &self.s.toks[a];
        match t.k {
            K::Num => Arg::Lit(t.lit().unwrap_or(Lit::Int)),
            K::Str => Arg::Str,
            K::Char => Arg::Char,
            K::Kw if t.t == "true" || t.t == "false" => Arg::Bool,
            K::Kw if t.t == "null" => Arg::Null,
            K::Ident => match self.local(a, t.t) {
                Some(l) => l.ty.clone().map_or(Arg::Unknown, Arg::Type),
                None => Arg::Unknown,
            },
            _ => Arg::Unknown,
        }
    }
}

/// Vero se un argomento evidente non può andare in un parametro con quel tipo scritto (REQ-540).
pub(crate) fn mismatch(arg: &Arg, param: &str) -> bool {
    let p = param.trim_end_matches('?');
    let predefined = matches!(p, "int" | "long" | "short" | "byte" | "uint" | "ulong" | "ushort" | "sbyte" | "float" | "double" | "decimal" | "string" | "bool" | "char");
    if !predefined {
        // Oggetti, generici e tipi del progetto accettano quasi tutto: non si scarta nulla, salvo un letterale numerico
        // o testo verso un tipo del progetto che non è un enum noto.
        return false;
    }
    let numeric = |t: &str| matches!(t, "int" | "long" | "short" | "byte" | "uint" | "ulong" | "ushort" | "sbyte" | "float" | "double" | "decimal");
    match arg {
        Arg::Str => p != "string",
        Arg::Bool => p != "bool",
        Arg::Char => !(p == "char" || numeric(p) && !matches!(p, "byte" | "sbyte" | "short")),
        Arg::Null => !param.ends_with('?') && p != "string",
        Arg::Lit(l) => match l {
            Lit::Int => !numeric(p),
            Lit::Long => !matches!(p, "long" | "float" | "double" | "decimal"),
            Lit::UInt => !matches!(p, "uint" | "long" | "ulong" | "float" | "double" | "decimal"),
            Lit::ULong => !matches!(p, "ulong" | "float" | "double" | "decimal"),
            Lit::Float => !matches!(p, "float" | "double"),
            Lit::Double => p != "double",
            Lit::Decimal => p != "decimal",
        },
        Arg::Type(t) => {
            let t = t.trim_end_matches('?');
            let tn = matches!(t, "int" | "long" | "short" | "byte" | "uint" | "ulong" | "ushort" | "sbyte" | "float" | "double" | "decimal" | "string" | "bool" | "char");
            if !tn {
                // Un tipo del progetto non va in un parametro di tipo predefinito; un parametro di tipo (`T`) sì.
                let type_param = t.len() <= 2 || t.starts_with('T') && t[1..].starts_with(char::is_uppercase);
                !type_param && t != "object" && t != "dynamic"
            } else {
                t != p && !(numeric(t) && numeric(p) && widen(t, p))
            }
        }
        Arg::Unknown => false,
    }
}

/// Conversioni implicite tra tipi numerici.
fn widen(from: &str, to: &str) -> bool {
    let order = ["sbyte", "byte", "short", "ushort", "int", "uint", "long", "ulong", "float", "double"];
    let a = order.iter().position(|x| *x == from);
    let b = order.iter().position(|x| *x == to);
    matches!((a, b), (Some(a), Some(b)) if a < b) || to == "decimal" && from != "float" && from != "double"
}
