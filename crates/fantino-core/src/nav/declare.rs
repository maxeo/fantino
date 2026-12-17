//! Parti delle dichiarazioni lette dal parser: direttive `using`, parametri di tipo e membri di un `enum`.
use super::lex::{K, matching};
use super::syntax::{Kind, Parser, Using, UsingKind, m};
use super::typ::{parse_type, text, type_args};

impl<'a> Parser<'a> {
    pub(super) fn add_namespaces(&mut self, full: &str) {
        let mut acc = String::new();
        for part in full.split('.') {
            if !acc.is_empty() {
                acc.push('.');
            }
            acc.push_str(part);
            if !self.s.namespaces.contains(&acc) {
                self.s.namespaces.push(acc.clone());
            }
        }
    }

    pub(super) fn using(&mut self, i: usize, end: usize) -> Option<usize> {
        let global = self.is(i, "global");
        let mut j = i + 1 + usize::from(global);
        let mut kind = UsingKind::Namespace;
        let mut alias = String::new();
        if self.is(j, "static") {
            kind = UsingKind::Static;
            j += 1;
        } else if self.ident(j) && self.is(j + 1, "=") {
            kind = UsingKind::Alias;
            alias = self.s.toks[j].t.to_string();
            j += 2;
        }
        let tok = j as u32;
        let stop = self.s.toks[j..end].iter().position(|t| t.is(";"))? + j;
        let target = text(&self.s.toks, j, stop);
        self.s.usings.push(Using { kind, global, alias, target, tok });
        Some(stop + 1)
    }

    /// Parametri di tipo `<T, in U>` come dichiarazioni figlie; restituisce la fine.
    pub(super) fn type_params(&mut self, i: usize, owner: u32, ns: &str) -> (usize, u8) {
        if !self.is(i, "<") {
            return (i, 0);
        }
        let close = type_args(&self.s.toks, i).map_or_else(|| matching(&self.s.toks, i), |e| e - 1);
        let mut n = 0;
        for j in i + 1..close {
            if self.ident(j) && (self.is(j + 1, ",") || j + 1 == close) {
                let d = self.decl(j, Kind::TypeParameter, owner, ns, 0, j);
                self.push_decl(d);
                n += 1;
            }
        }
        (close + 1, n)
    }

    pub(super) fn param_end(&self, from: usize, close: usize) -> Option<usize> {
        let mut j = from;
        while j < close {
            let t = &self.s.toks[j];
            if t.is(",") {
                return Some(j);
            }
            j = if t.is("(") || t.is("[") || t.is("{") { matching(&self.s.toks, j) + 1 } else if t.is("<") { type_args(&self.s.toks, j).unwrap_or(j + 1) } else { j + 1 };
        }
        Some(close)
    }

    pub(super) fn enum_members(&mut self, mut i: usize, end: usize, parent: u32, ns: &str) {
        while i < end {
            let mut ignored = 0;
            i = self.attributes(i, &mut ignored);
            if self.ident(i) {
                let mut d = self.decl(i, Kind::EnumMember, parent, ns, m::STATIC | m::CONST, i);
                d.end = self.s.decls.len() as u32 + 1;
                self.push_decl(d);
            }
            while i < end && !self.is(i, ",") {
                i = if self.is(i, "(") { matching(&self.s.toks, i) + 1 } else { i + 1 };
            }
            i += 1;
        }
    }
}

impl<'a> Parser<'a> {
    /// Dichiarazione di tipo in `j` (dopo attributi e modificatori), se c'è.
    pub(super) fn type_decl(&mut self, start: usize, j: usize, mut mods: u32, parent: u32, ns: &str, end: usize) -> Option<usize> {
        let mut j = j;
        if self.is(j, "ref") || self.is(j, "readonly") {
            j += 1;
        }
        let t = self.t(j)?;
        let kind = match t.t {
            "class" if t.k == K::Kw => Kind::Class,
            "struct" if t.k == K::Kw => Kind::Struct,
            "interface" if t.k == K::Kw => Kind::Interface,
            "enum" if t.k == K::Kw => Kind::Enum,
            "delegate" if t.k == K::Kw && !self.is(j + 1, "(") && !self.is(j + 1, "{") => Kind::Delegate,
            "record" if t.ident() && (self.ident(j + 1) || self.is(j + 1, "class") || self.is(j + 1, "struct")) => {
                mods |= m::RECORD;
                if self.is(j + 1, "struct") {
                    mods |= m::VALUE;
                }
                if self.is(j + 1, "class") || self.is(j + 1, "struct") {
                    j += 1;
                }
                Kind::Record
            }
            _ => return None,
        };
        if kind == Kind::Struct {
            mods |= m::VALUE;
        }
        if kind == Kind::Delegate {
            let ty_end = parse_type(&self.s.toks, j + 1)?;
            let ty = text(&self.s.toks, j + 1, ty_end);
            if !self.ident(ty_end) {
                return None;
            }
            let mut d = self.decl(ty_end, Kind::Delegate, parent, ns, mods, start);
            d.ty = ty;
            let id = self.push_decl(d);
            let (k, arity) = self.type_params(ty_end + 1, id, ns);
            let (after, params) = if self.is(k, "(") { self.params(k) } else { (k, vec![]) };
            let stop = self.skip_statement(after, end);
            let n = self.s.decls.len() as u32;
            let d = &mut self.s.decls[id as usize];
            (d.arity, d.params, d.span.1) = (arity, params, stop as u32);
            d.end = n;
            return Some(stop);
        }
        if !self.ident(j + 1) {
            return None;
        }
        let name_tok = j + 1;
        let d = self.decl(name_tok, kind, parent, ns, mods, start);
        let id = self.push_decl(d);
        let (mut k, arity) = self.type_params(name_tok + 1, id, ns);
        self.s.decls[id as usize].arity = arity;
        if self.is(k, "(") {
            let (after, params) = self.params(k);
            for p in params {
                let record = kind == Kind::Record;
                let mut d = self.decl(p.tok as usize, if record { Kind::Property } else { Kind::Parameter }, id, ns, if record { m::RECORD_PARAM } else { 0 }, p.tok as usize);
                d.ty = p.ty.clone();
                self.push_decl(d);
            }
            k = after;
        }
        let mut bases = vec![];
        if self.is(k, ":") {
            k += 1;
            loop {
                let Some(e) = parse_type(&self.s.toks, k) else { break };
                bases.push(text(&self.s.toks, k, e));
                k = e;
                if self.is(k, "(") {
                    k = matching(&self.s.toks, k) + 1;
                }
                if self.is(k, ",") {
                    k += 1;
                } else {
                    break;
                }
            }
        }
        while k < end && !self.is(k, "{") && !self.is(k, ";") {
            k += 1;
        }
        let stop;
        if self.is(k, "{") {
            let close = matching(&self.s.toks, k).min(end);
            self.s.decls[id as usize].body = (k as u32, close as u32);
            if kind == Kind::Enum {
                self.enum_members(k + 1, close, id, ns);
            } else {
                self.members(k + 1, close, id, ns.to_string(), false);
            }
            stop = close + 1;
        } else {
            stop = k + 1;
        }
        let n = self.s.decls.len() as u32;
        let d = &mut self.s.decls[id as usize];
        d.bases = bases;
        d.span.1 = stop as u32;
        d.end = n;
        Some(stop)
    }
}
