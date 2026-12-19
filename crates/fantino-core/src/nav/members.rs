//! Membri di un tipo: metodi, costruttori, proprietà, indicizzatori, campi, eventi e blocchi `extension`.
use super::lex::{K, matching};
use super::syntax::{Body, Kind, NONE, Parser, m, pf};
use super::typ::{parse_type, text, type_args};

impl Parser<'_> {
    /// Fine di un'espressione: prima di `,` (se `comma`) o di `;` a profondità zero, saltando parentesi e generici.
    pub(crate) fn expr_end(&self, mut i: usize, end: usize, comma: bool) -> usize {
        while i < end {
            let t = &self.s.toks[i];
            if t.k == K::Punct {
                match t.t {
                    ";" => return i,
                    "," if comma => return i,
                    "(" | "[" | "{" => {
                        i = matching(&self.s.toks, i) + 1;
                        continue;
                    }
                    "<" => {
                        if let Some(e) = type_args(&self.s.toks, i) {
                            i = e;
                            continue;
                        }
                    }
                    ")" | "]" | "}" => return i,
                    _ => {}
                }
            }
            i += 1;
        }
        end
    }

    /// Corpo di un metodo o di un accessore: blocco, `=> espressione;` o `;`.
    fn body_end(&self, k: usize, end: usize) -> usize {
        if self.s.toks.get(k).is_some_and(|t| t.is("{")) {
            matching(&self.s.toks, k).min(end) + 1
        } else if self.s.toks.get(k).is_some_and(|t| t.is("=>")) {
            (self.expr_end(k + 1, end, false) + 1).min(end)
        } else {
            self.skip_statement(k, end)
        }
    }

    fn body(&mut self, owner: u32, from: usize, to: usize) {
        if from < to {
            self.s.bodies.push(Body { owner, from: from as u32, to: to as u32 });
        }
    }

    /// Membro che inizia in `start`, con nome o tipo in `j`; restituisce la fine.
    pub(crate) fn member(&mut self, start: usize, j: usize, mods: u32, parent: u32, ns: &str, end: usize) -> usize {
        let toks_len = self.s.toks.len();
        let t = |p: &Self, i: usize| p.s.toks.get(i).copied();
        let is = |p: &Self, i: usize, s: &str| p.s.toks.get(i).is_some_and(|x| x.is(s));
        let ident = |p: &Self, i: usize| p.s.toks.get(i).is_some_and(|x| x.ident());
        if j >= end || j >= toks_len {
            return end;
        }
        let owner_name = (parent != NONE).then(|| self.s.decls[parent as usize].name.clone());
        // Blocco `extension(Tipo ricevente) { ... }` (REQ-551).
        if is(self, j, "extension") && (is(self, j + 1, "(") || is(self, j + 1, "<")) {
            let mut k = j + 1;
            if is(self, k, "<") {
                k = type_args(&self.s.toks, k).unwrap_or(k + 1);
            }
            if !is(self, k, "(") {
                return self.skip_statement(j, end);
            }
            let (after, params) = self.params(k);
            let mut d = self.decl(j, Kind::Extension, parent, ns, m::STATIC | m::EXTENSION, start);
            d.name = String::new();
            d.ty = params.first().map(|p| p.ty.clone()).unwrap_or_default();
            d.params = params;
            let id = self.push_decl(d);
            let mut k = after;
            while k < end && !is(self, k, "{") {
                k += 1;
            }
            let close = matching(&self.s.toks, k).min(end);
            self.s.decls[id as usize].body = (k as u32, close as u32);
            self.members_of(k + 1, close, id, ns);
            let n = self.s.decls.len() as u32;
            let d = &mut self.s.decls[id as usize];
            d.end = n;
            d.span.1 = (close + 1) as u32;
            return close + 1;
        }
        if is(self, j, "~") || is(self, j, "implicit") || is(self, j, "explicit") {
            return self.member_end(j, end);
        }
        if is(self, j, "event") {
            let Some(te) = parse_type(&self.s.toks, j + 1) else { return self.skip_statement(j, end) };
            let ty = text(&self.s.toks, j + 1, te);
            // `event Action IA.Cambiato { add { } remove { } }`: implementazione esplicita, come per gli altri membri.
            let mut k = self.qualified_name(te);
            let mods = if k != te { mods | m::EXPLICIT } else { mods };
            let qualifier: Vec<String> = if k != te { vec![text(&self.s.toks, te, k - 1)] } else { vec![] };
            loop {
                if !ident(self, k) {
                    return self.skip_statement(k, end);
                }
                let mut d = self.decl(k, Kind::Event, parent, ns, mods, start);
                d.ty = ty.clone();
                d.bases = qualifier.clone();
                let id = self.push_decl(d);
                k += 1;
                if is(self, k, "{") {
                    let stop = matching(&self.s.toks, k).min(end) + 1;
                    self.finish(id, start, stop);
                    return stop;
                }
                let stop = self.expr_end(k, end, true);
                self.finish(id, start, stop + 1);
                if is(self, stop, ",") {
                    k = stop + 1;
                    continue;
                }
                return stop + 1;
            }
        }
        // Costruttore: il nome del tipo seguito da `(`.
        if ident(self, j) && owner_name.as_deref() == t(self, j).map(|x| x.t) && is(self, j + 1, "(") {
            let (after, params) = self.params(j + 1);
            let mut d = self.decl(j, Kind::Constructor, parent, ns, mods, start);
            d.params = params;
            let id = self.push_decl(d);
            let mut k = after;
            // `: base(...)` o `: this(...)` fanno parte del corpo, con i parametri visibili.
            while k < end && !is(self, k, "{") && !is(self, k, "=>") && !is(self, k, ";") {
                k = if is(self, k, "(") { matching(&self.s.toks, k) + 1 } else { k + 1 };
            }
            let stop = self.body_end(k, end);
            self.body(id, after, stop);
            self.finish(id, start, stop);
            return stop;
        }
        let Some(te) = parse_type(&self.s.toks, j) else { return self.member_end(j, end) };
        let ty = text(&self.s.toks, j, te);
        if is(self, te, "operator") || (is(self, te, "checked") && is(self, te + 1, "operator")) {
            return self.member_end(te, end);
        }
        let k = self.qualified_name(te);
        let mods = if k != te { mods | m::EXPLICIT } else { mods };
        // L'interfaccia scritta davanti al nome resta tra le basi del membro, per Ctrl+U e Ctrl+Alt+B (REQ-571).
        let qualifier: Vec<String> = if k != te { vec![text(&self.s.toks, te, k - 1)] } else { vec![] };
        if is(self, k, "this") && is(self, k + 1, "[") {
            let close = matching(&self.s.toks, k + 1);
            let (_, params) = self.params_in(k + 1, close);
            let mut d = self.decl(k, Kind::Indexer, parent, ns, mods, start);
            d.ty = ty;
            d.bases = qualifier;
            d.params = params;
            let id = self.push_decl(d);
            let stop = self.property_end(close + 1, end);
            self.body(id, close + 1, stop);
            self.finish(id, start, stop);
            return stop;
        }
        if !ident(self, k) {
            return self.member_end(j, end);
        }
        let name = k;
        let mut d = self.decl(name, Kind::Field, parent, ns, mods, start);
        d.ty = ty.clone();
        d.bases = qualifier;
        if is(self, name + 1, "(") || (is(self, name + 1, "<") && type_args(&self.s.toks, name + 1).is_some_and(|e| is(self, e, "("))) {
            d.kind = Kind::Method;
            let id = self.push_decl(d);
            let (p, arity) = self.method_type_params(name + 1, id, ns);
            let (after, params) = self.params(p);
            let mut mods = mods;
            if params.first().is_some_and(|p| p.flags & pf::THIS != 0) {
                mods |= m::EXTENSION;
            }
            let mut k = after;
            while k < end && !is(self, k, "{") && !is(self, k, "=>") && !is(self, k, ";") {
                k += 1;
            }
            let stop = self.body_end(k, end);
            self.body(id, after, stop);
            let d = &mut self.s.decls[id as usize];
            (d.arity, d.params, d.mods) = (arity, params, mods);
            self.finish(id, start, stop);
            return stop;
        }
        if is(self, name + 1, "{") || is(self, name + 1, "=>") {
            d.kind = Kind::Property;
            let id = self.push_decl(d);
            let stop = self.property_end(name + 1, end);
            self.body(id, name + 1, stop);
            self.finish(id, start, stop);
            return stop;
        }
        // Campi, anche più di uno: `int a = 1, b;`.
        let mut k = name;
        loop {
            if !ident(self, k) {
                return self.skip_statement(k, end);
            }
            let mut d = self.decl(k, Kind::Field, parent, ns, mods, start);
            d.ty = ty.clone();
            let id = self.push_decl(d);
            let stop = self.expr_end(k + 1, end, true);
            self.body(id, k + 1, stop);
            self.finish(id, start, stop + 1);
            if is(self, stop, ",") {
                k = stop + 1;
            } else {
                return (stop + 1).min(end);
            }
        }
    }

    /// Fine del nome di un membro da `k`, anche con l'interfaccia davanti: `IServizio.Salva`, `IElenco<T>.this`. Se il
    /// risultato è diverso da `k`, il membro è un'implementazione esplicita e l'interfaccia va da `k` al punto.
    fn qualified_name(&self, mut k: usize) -> usize {
        let is = |p: &Self, i: usize, s: &str| p.s.toks.get(i).is_some_and(|x| x.is(s));
        let ident = |p: &Self, i: usize| p.s.toks.get(i).is_some_and(|x| x.ident());
        loop {
            if ident(self, k) && is(self, k + 1, ".") && (ident(self, k + 2) || is(self, k + 2, "this")) {
                k += 2;
            } else if ident(self, k) && is(self, k + 1, "<") {
                match type_args(&self.s.toks, k + 1) {
                    Some(e) if is(self, e, ".") => k = e + 1,
                    _ => return k,
                }
            } else {
                return k;
            }
        }
    }

    fn method_type_params(&mut self, i: usize, owner: u32, ns: &str) -> (usize, u8) {
        if !self.s.toks.get(i).is_some_and(|t| t.is("<")) {
            return (i, 0);
        }
        let close = type_args(&self.s.toks, i).map_or(i + 1, |e| e - 1);
        let mut n = 0;
        for j in i + 1..close {
            let t = self.s.toks[j];
            if t.ident() && self.s.toks.get(j + 1).is_some_and(|x| x.is(",") || x.is(">")) {
                let d = self.decl(j, Kind::TypeParameter, owner, ns, 0, j);
                self.push_decl(d);
                n += 1;
            }
        }
        (close + 1, n)
    }

    /// Parametri tra `[` e `]` di un indicizzatore.
    fn params_in(&self, open: usize, close: usize) -> (usize, Vec<super::syntax::Param>) {
        // Le parentesi quadre si leggono come tonde: stessa forma dei parametri.
        let _ = close;
        self.params(open)
    }

    /// Fine di una proprietà: accessori `{ ... }` con inizializzatore facoltativo, o `=> espressione;`.
    fn property_end(&self, k: usize, end: usize) -> usize {
        let toks = &self.s.toks;
        if toks.get(k).is_some_and(|t| t.is("=>")) {
            return (self.expr_end(k + 1, end, false) + 1).min(end);
        }
        if !toks.get(k).is_some_and(|t| t.is("{")) {
            return self.skip_statement(k, end);
        }
        let close = matching(toks, k).min(end);
        if toks.get(close + 1).is_some_and(|t| t.is("=")) {
            return (self.expr_end(close + 2, end, false) + 1).min(end);
        }
        close + 1
    }

    /// Fine di un membro non indicizzato (operatori, distruttori, testo non riconosciuto).
    fn member_end(&self, j: usize, end: usize) -> usize {
        let mut k = j;
        while k < end {
            let t = &self.s.toks[k];
            if t.is(";") {
                return k + 1;
            }
            if t.is("{") {
                return matching(&self.s.toks, k).min(end) + 1;
            }
            if t.is("=>") {
                return (self.expr_end(k + 1, end, false) + 1).min(end);
            }
            if t.is("(") || t.is("[") {
                k = matching(&self.s.toks, k) + 1;
                continue;
            }
            k += 1;
        }
        end
    }

    pub(crate) fn push_decl(&mut self, d: super::syntax::Decl) -> u32 {
        self.s.decls.push(d);
        (self.s.decls.len() - 1) as u32
    }

    fn finish(&mut self, id: u32, start: usize, stop: usize) {
        let n = self.s.decls.len() as u32;
        let d = &mut self.s.decls[id as usize];
        d.span = (start as u32, stop as u32);
        d.end = n;
    }

    /// Membri di un tipo o di un blocco, chiamati anche dal lettore Razor per i blocchi `@code`.
    pub(crate) fn members_of(&mut self, from: usize, to: usize, parent: u32, ns: &str) {
        self.type_members(from, to, parent, ns);
    }
}
