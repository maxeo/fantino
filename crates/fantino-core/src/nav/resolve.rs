//! Cosa c'è sotto il cursore: dichiarazione, uso in un contesto (REQ-536) e sua risoluzione con le regole di
//! REQ-537 - REQ-558.
use super::ctx::Ctx;
use super::eval::Hit;
use super::lookup::{D, Found, Ty};
use super::syntax::{Kind, NONE};
use super::typ::{generic_in_expr, parse_type, text, type_args};

/// Esito per un token.
#[derive(Debug, Clone)]
pub(crate) enum At {
    /// Il nome è una dichiarazione dell'indice.
    Decl(D),
    /// Il nome è la dichiarazione di una variabile locale o di un parametro: token.
    LocalDecl(u32),
    Hit(Hit),
    /// Parametri di un metodo per un argomento con nome: (metodo, parametro), certo.
    Params(Vec<(D, u16)>, bool),
}

/// Parole che dopo un tipo non sono il nome di una dichiarazione.
const NOT_NAMES: [&str; 18] =
    ["descending", "ascending", "on", "equals", "by", "into", "select", "where", "orderby", "group", "join", "let", "in", "when", "and", "or", "not", "with"];

impl Ctx<'_, '_> {
    /// Indice della `(` della chiamata del nome in `i`, se c'è (REQ-536).
    pub fn call_paren(&self, i: usize) -> Option<usize> {
        if self.is(i + 1, "(") {
            return Some(i + 1);
        }
        if self.is(i + 1, "<") {
            let e = generic_in_expr(&self.s.toks, i + 1)?;
            return self.is(e, "(").then_some(e);
        }
        None
    }

    /// Parentesi aperta, non chiusa, che contiene `i`.
    pub(super) fn enclosing(&self, i: usize, open: &str, close: &str) -> Option<usize> {
        let mut depth = 0i32;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let t = &self.s.toks[j];
            if t.is(close) {
                depth += 1;
            } else if t.is(open) {
                if depth == 0 {
                    return Some(j);
                }
                depth -= 1;
            } else if t.is(";") && open != "{" || (t.is("{") || t.is("}")) && open != "{" {
                return None;
            }
        }
        None
    }

    /// Nome in posizione di tipo (REQ-536): dichiarazioni, `new`, `is`, `as`, `typeof`, cast, generici, basi e vincoli.
    pub fn type_position(&self, i: usize) -> bool {
        let prev = i.checked_sub(1).and_then(|p| self.t(p));
        if prev.is_some_and(|p| p.is(".") || p.is("?.")) {
            return false;
        }
        if let Some(info) = self.razor {
            if info.type_toks.iter().any(|&(a, b)| a as usize <= i && i < b as usize) {
                return true;
            }
        }
        if prev.is_some_and(|p| p.is("is") || p.is("as") || p.is("new") || p.is("case")) {
            return true;
        }
        if prev.is_some_and(|p| p.is("(")) && i >= 2 && (self.is(i - 2, "typeof") || self.is(i - 2, "sizeof") || self.is(i - 2, "default")) {
            return true;
        }
        // Dentro `<...>` di un generico.
        if prev.is_some_and(|p| p.is("<") || p.is(",")) {
            if let Some(o) = self.enclosing(i, "<", ">") {
                if o > 0 && self.ident(o - 1) && type_args(&self.s.toks, o).is_some() {
                    return true;
                }
            }
        }
        // Intestazione di un tipo: basi e vincoli.
        let iu = i as u32;
        if self.s.decls.iter().any(|d| d.kind.is_type() && d.tok != NONE && d.tok < iu && d.body.0 != NONE && iu < d.body.0 && self.after_colon(d.tok as usize, i)) {
            return true;
        }
        // Vincoli `where T : Tipo` di un metodo.
        for k in (i.saturating_sub(24)..i).rev() {
            let t = &self.s.toks[k];
            if t.is("where") {
                return (k..i).any(|x| self.is(x, ":"));
            }
            if t.is("{") || t.is(";") || t.is("}") || t.is("(") || t.is(")") || t.is("=") || t.is("=>") {
                break;
            }
        }
        let Some(e) = parse_type(&self.s.toks, i) else { return false };
        let next = self.t(e);
        // `Tipo nome`: dichiarazione di variabile, campo, proprietà, parametro o tipo restituito. Dopo il nome viene ciò che
        // segue una dichiarazione: così `a ? b : c` e `a * b` restano espressioni.
        let written = text(&self.s.toks, i, e);
        let after_name = self.t(e + 1).map_or("", |t| t.t);
        let decl_end = matches!(after_name, "=" | ";" | "," | ")" | "{" | "=>" | "(" | "in" | "<" | "]");
        let pointer_ok = !written.contains('*') || prev.is_none_or(|p| p.is("{") || p.is(";") || p.is("}"));
        if next.is_some_and(|n| n.ident() && !NOT_NAMES.contains(&n.t)) && decl_end && pointer_ok || next.is_some_and(|n| n.is("this") && self.is(e + 1, "[") || n.is("operator")) {
            return true;
        }
        // Cast `(Tipo)espressione`.
        if prev.is_some_and(|p| p.is("(")) && next.is_some_and(|n| n.is(")")) {
            if let Some(a) = self.t(e + 1) {
                return super::typ::cast_operand(a);
            }
        }
        false
    }

    fn after_colon(&self, from: usize, to: usize) -> bool {
        (from..to).any(|k| self.is(k, ":") || self.is(k, "where"))
    }

    /// Posizione di un attributo `[Nome]` o `[Nome(...)]` (REQ-547).
    fn attribute(&self, i: usize) -> bool {
        let Some(o) = self.enclosing(i, "[", "]") else { return false };
        let before = o.checked_sub(1).and_then(|p| self.t(p));
        let section = before.is_none_or(|b| ["{", "}", ";", "]", "(", ",", ")"].contains(&b.t) && b.k == super::lex::K::Punct) && !before.is_some_and(|b| b.is(")"));
        // Dopo `(` o `,` un attributo precede il parametro che decora; `F([a, b])` è un'espressione di raccolta.
        let close = super::lex::matching(&self.s.toks, o);
        let section = section && (before.is_none_or(|b| !b.is("(") && !b.is(",")) || self.t(close + 1).is_none_or(|t| t.k != super::lex::K::Punct || t.is("[")));
        let head = self.is(i - 1, "[") || self.is(i - 1, ",") && self.enclosing(i, "(", ")").is_none_or(|p| p < o) || self.is(i - 1, ":") && i >= 3 && self.is(i - 3, "[");
        section && head && (self.is(i + 1, "]") || self.is(i + 1, "(") || self.is(i + 1, ","))
    }

    /// Tipo del nuovo oggetto di un inizializzatore `{ ... }` aperto in `brace`, per `new T { Nome = ... }`.
    fn initializer_type(&self, brace: usize) -> Option<Vec<Ty>> {
        let scope = self.scope_at(brace);
        let p = brace.checked_sub(1)?;
        if self.is(p, ")") {
            let o = self.open_paren(p)?;
            // `new T(...) {` o `new() {`.
            let start = (0..o).rev().take(12).find(|&k| self.is(k, "new"))?;
            if start + 1 == o {
                return self.target_type(start, &scope);
            }
            let e = parse_type(&self.s.toks, start + 1)?;
            return (e == o).then(|| vec![self.r.resolve_text(&text(&self.s.toks, start + 1, e), &scope)]);
        }
        if self.is(p, "with") {
            let a = self.chain_start(p);
            return Some(self.eval(a, p, &scope));
        }
        // `new T {`.
        let start = (0..brace).rev().take(12).find(|&k| self.is(k, "new"))?;
        let e = parse_type(&self.s.toks, start + 1)?;
        (e == brace).then(|| vec![self.r.resolve_text(&text(&self.s.toks, start + 1, e), &scope)])
    }

    fn open_paren(&self, close: usize) -> Option<usize> {
        let mut depth = 0i32;
        for k in (0..=close).rev() {
            if self.is(k, ")") {
                depth += 1;
            } else if self.is(k, "(") {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
        }
        None
    }

    /// Tipo di `new()` senza tipo: quello scritto nella dichiarazione a sinistra (REQ-556).
    pub(super) fn target_type(&self, new: usize, scope: &super::lookup::Scope) -> Option<Vec<Ty>> {
        if new >= 2 && self.is(new - 1, "=") && self.ident(new - 2) {
            let name = self.s.toks[new - 2].t;
            if let Some(l) = self.local(new - 2, name).filter(|l| l.tok as usize == new - 2) {
                return l.ty.as_ref().map(|t| vec![self.r.resolve_text(t, scope)]);
            }
            if let Some(d) = self.s.decls.iter().position(|d| d.tok as usize == new - 2) {
                return Some(vec![self.member_type((self.file, d as u32))]);
            }
        }
        None
    }

    /// Risolve il nome nel token `i`. Nella parte destra di una direttiva alias gli alias del file non valgono, come
    /// quando l'alias si espande (REQ-538).
    pub fn at(&self, i: usize) -> At {
        let alias_target = self.s.usings.iter().any(|u| {
            let from = u.tok as usize;
            u.kind == super::syntax::UsingKind::Alias && from <= i && (from..self.s.toks.len()).find(|&k| self.is(k, ";")).is_some_and(|e| i < e)
        });
        if alias_target { self.r.without_aliases(|| self.at_name(i)) } else { self.at_name(i) }
    }

    fn at_name(&self, i: usize) -> At {
        let iu = i as u32;
        // Il valore di un parametro `string` non è codice, nemmeno dopo un punto o dove sembra una dichiarazione:
        // `Titolo="testo.Length"`, `Titolo="ciao.mondo prova"`.
        if let Some(info) = self.razor {
            if let Some(hit) = self.attribute_value(info, i) {
                return hit;
            }
        }
        if let Some(d) = self.s.decls.iter().position(|d| d.tok == iu) {
            return At::Decl((self.file, d as u32));
        }
        if self.locals.iter().any(|l| l.tok == iu) {
            return At::LocalDecl(iu);
        }
        let name = self.s.toks[i].t;
        let scope = self.scope_at(i);
        let open = self.call_paren(i);
        let prev = i.checked_sub(1).and_then(|p| self.t(p)).copied();
        // In `using A.B.C;` ogni parte è un namespace, anche dopo un punto e fuori dal progetto (REQ-558).
        if self.in_namespace_name(i) {
            return At::Hit(Hit::None(format!("{name} è un namespace")));
        }
        // Dopo un punto (REQ-539).
        if prev.is_some_and(|p| p.is(".") || p.is("?.") || p.is("::")) {
            let dot = i - 1;
            let a = self.chain_start(dot);
            if a < dot && self.is(a, "global") && self.is(a + 1, "::") {
                return At::Hit(Hit::Decls(self.r.find_types(name, self.generic_arity(i), &super::lookup::Scope { file: self.file, ..Default::default() })));
            }
            // `new A.B.Tipo(...)`: il nome qualificato è un tipo, poi il costruttore.
            if self.is(a, "new") {
                if let Some(e) = parse_type(&self.s.toks, a + 1).filter(|&e| e > i) {
                    let ty = self.r.resolve_text(&text(&self.s.toks, a + 1, e), &scope);
                    let hit = match ty {
                        Ty::Types(v, c) => Hit::Decls(Found { cands: v, certain: c, reason: (!c).then(|| super::lookup::R_MANY.into()) }),
                        _ => Hit::absent(name),
                    };
                    return At::Hit(self.constructor(hit, open.or_else(|| self.is(e, "(").then_some(e))));
                }
            }
            let tys = self.eval(a, dot, &scope);
            if let Some(Ty::Namespace(ns)) = tys.first() {
                let full = format!("{ns}.{name}");
                if self.r.is_namespace(&full) && self.r.types_named(name, None).iter().all(|&d| self.r.s(self.r.decl(d).ns) != ns) {
                    return At::Hit(Hit::None(format!("{name} è un namespace")));
                }
            }
            let hit = if self.attribute_qualified(i) { self.on_types(&tys, &format!("{name}Attribute"), None, &scope) } else { self.on_types(&tys, name, open, &scope) };
            // `new A.B.Tipo(...)`: costruttore.
            if a > 0 && self.is(a - 1, "new") {
                return At::Hit(self.constructor(hit, open));
            }
            return At::Hit(hit);
        }
        if prev.is_some_and(|p| p.is("new")) {
            let f = self.r.find_types(name, self.generic_arity(i), &scope);
            return At::Hit(self.constructor(Hit::Decls(f), open.or_else(|| self.after_type_paren(i))));
        }
        if self.attribute(i) {
            return At::Hit(Hit::Decls(self.attribute_types(name, &scope)));
        }
        // Argomento con nome: `Calcola(totale: 1)` (parametro) o `[Attributo(Nome = 1)]` (proprietà, REQ-547).
        if self.is(i + 1, ":") && prev.is_some_and(|p| p.is("(") || p.is(",")) {
            if let Some(o) = self.enclosing(i, "(", ")") {
                if let Some(at) = self.named_argument(o, name) {
                    return at;
                }
            }
        }
        if self.is(i + 1, "=") && prev.is_some_and(|p| p.is("(") || p.is(",")) {
            if let Some(o) = self.enclosing(i, "(", ")") {
                if let Some(b) = self.enclosing(o, "[", "]") {
                    if self.attribute(b + 1) || self.attribute(o.saturating_sub(1)) {
                        let attr = self.attribute_types(self.s.toks[o - 1].t, &scope);
                        return At::Hit(self.on_types(&[Ty::Types(attr.cands, attr.certain)], name, None, &scope));
                    }
                }
            }
        }
        // Membro in un inizializzatore `new T { Nome = ... }` o in un pattern `{ Nome: ... }`.
        if prev.is_some_and(|p| p.is("{") || p.is(",")) && self.is(i + 1, ".") {
            // Pattern esteso `{ Marca.Nome: ... }`.
            if let Some(tys) = self.enclosing(i, "{", "}").and_then(|b| self.pattern_type(b, true)) {
                return At::Hit(self.on_types(&tys, name, None, &scope));
            }
        }
        if prev.is_some_and(|p| p.is("{") || p.is(",")) && (self.is(i + 1, "=") || self.is(i + 1, ":")) {
            if let Some(b) = self.enclosing(i, "{", "}") {
                if let Some(tys) = self.initializer_type(b).or_else(|| self.pattern_type(b, false)) {
                    return At::Hit(self.on_types(&tys, name, None, &scope));
                }
            }
        }
        if self.type_position(i) {
            if let Some(tp) = self.r.type_param(name, &scope) {
                return At::Hit(Hit::Decls(Found::certain(vec![tp])));
            }
            if let Some(l) = self.local(i, name).filter(|l| l.kind == Kind::TypeParameter) {
                return At::Hit(Hit::Local(l.tok));
            }
            let f = self.r.find_types(name, self.generic_arity(i), &scope);
            return At::Hit(if f.is_empty() { Hit::absent(name) } else { Hit::Decls(f) });
        }
        let hit = self.simple(i, name, open, &scope);
        At::Hit(self.color_color(i, name, hit, &scope))
    }

    /// Proprietà e tipo con lo stesso nome davanti a un punto (REQ-557): `OrderStatus.Pagato` è il tipo se il membro
    /// dopo il punto è statico, una costante, un valore di enum o un tipo annidato; altrimenti la proprietà.
    fn color_color(&self, i: usize, name: &str, hit: Hit, scope: &super::lookup::Scope) -> Hit {
        let Hit::Decls(f) = &hit else { return hit };
        if !(self.is(i + 1, ".") && self.ident(i + 2)) || f.cands.iter().any(|&d| self.r.decl(d).kind.is_type()) {
            return hit;
        }
        let types = self.r.find_types(name, 0, scope);
        if types.is_empty() {
            return hit;
        }
        let (after, _) = self.r.members(&types.cands, self.s.toks[i + 2].t);
        let fixed = |d: &D| {
            let x = self.r.decl(*d);
            x.mods & (super::syntax::m::STATIC | super::syntax::m::CONST) != 0 || x.kind == Kind::EnumMember || x.kind.is_type()
        };
        if !after.is_empty() && after.iter().all(fixed) {
            return Hit::Decls(types);
        }
        hit
    }

    /// `new Tipo` senza parentesi subito dopo il nome, ma con argomenti generici.
    fn after_type_paren(&self, i: usize) -> Option<usize> {
        let e = parse_type(&self.s.toks, i)?;
        self.is(e, "(").then_some(e)
    }

    /// Costruttore da `new Tipo(...)` scelto come in REQ-540; senza costruttori dichiarati vale il tipo (REQ-556).
    pub fn constructor(&self, hit: Hit, open: Option<usize>) -> Hit {
        let Hit::Decls(f) = hit else { return hit };
        let r = self.r;
        let ctors: Vec<D> = f.cands.iter().filter(|&&d| r.decl(d).kind.is_type()).flat_map(|&t| r.parts(t)).flat_map(|p| r.children(p).collect::<Vec<_>>()).filter(|&c| r.decl(c).kind == Kind::Constructor).collect();
        if ctors.is_empty() {
            return Hit::Decls(f);
        }
        let mut g = self.conclude(ctors, f.certain, open.or(Some(usize::MAX)).filter(|&o| o != usize::MAX), false);
        if open.is_none() {
            // `new T { ... }` senza parentesi: costruttore senza argomenti.
            g.cands.retain(|&d| r.decl(d).nparams == 0);
            if g.cands.is_empty() {
                return Hit::Decls(f);
            }
            if g.cands.len() == 1 {
                g.certain = true;
                g.reason = None;
            }
        }
        if !f.certain {
            g.certain = false;
            g.reason = f.reason.clone();
        }
        Hit::Decls(g)
    }

    /// Tipi di un attributo `[Nome]`: `Nome` e `NomeAttribute` (REQ-547).
    fn attribute_types(&self, name: &str, scope: &super::lookup::Scope) -> Found {
        let mut f = self.r.find_types(name, 0, scope);
        if !name.ends_with("Attribute") {
            let g = self.r.find_types(&format!("{name}Attribute"), 0, scope);
            if f.is_empty() {
                return g;
            }
            if !g.is_empty() {
                f.cands.extend(g.cands);
                f.certain = false;
                f.reason = Some(super::lookup::R_MANY.into());
            }
        }
        f
    }

    fn attribute_qualified(&self, i: usize) -> bool {
        let a = self.chain_start(i - 1);
        self.attribute(a) && self.r.types_named(self.s.toks[i].t, None).is_empty()
    }

    /// Argomento con nome nella chiamata con `(` in `o`.
    fn named_argument(&self, o: usize, name: &str) -> Option<At> {
        let callee = o.checked_sub(1)?;
        let callee = if self.is(callee, ">") { self.chain_start(callee + 1).max(0) } else { callee };
        if !self.ident(callee) {
            return None;
        }
        let hit = match self.at(callee) {
            At::Hit(h) => h,
            _ => return None,
        };
        let hit = if callee > 0 && self.is(callee - 1, "new") { self.constructor(hit, Some(o)) } else { hit };
        let Hit::Decls(f) = hit else { return None };
        let r = self.r;
        let mut out = vec![];
        for &d in &f.cands {
            let x = r.decl(d);
            let ps = &r.idx.files[d.0 as usize].params[x.params as usize..x.params as usize + x.nparams as usize];
            if let Some(k) = ps.iter().position(|p| r.s(p.name) == name) {
                out.push((d, k as u16));
            }
        }
        if out.is_empty() {
            return None;
        }
        let certain = f.certain && out.len() == 1;
        Some(At::Params(out, certain))
    }

    /// Tipo di un pattern `{ Nome: ... }`: `x is Tipo { ... }` o `x is { ... }`.
    /// Con `strict` vale solo dopo `is`, `case` o un tipo: un blocco di una lambda non è un pattern.
    fn pattern_type(&self, brace: usize, strict: bool) -> Option<Vec<Ty>> {
        let p = brace.checked_sub(1)?;
        let scope = self.scope_at(brace);
        if self.is(p, "is") {
            let a = self.chain_start(p);
            return Some(self.eval(a, p, &scope));
        }
        if self.ident(p) || self.is(p, ">") {
            // Tipo scritto prima della graffa, preceduto da `is` o `case`.
            for s in (p.saturating_sub(8)..=p).rev() {
                if parse_type(&self.s.toks, s) == Some(brace) && s > 0 && (self.is(s - 1, "is") || self.is(s - 1, "case") || self.is(s - 1, "(") || self.is(s - 1, ",")) {
                    return Some(vec![self.r.resolve_text(&text(&self.s.toks, s, brace), &scope)]);
                }
            }
        }
        if self.is(p, "case") || !strict && (self.is(p, ",") || self.is(p, "(") || self.is(p, "=>")) {
            return Some(vec![Ty::Unknown]);
        }
        None
    }

    /// Nome dentro `using X.Y;` o `namespace X.Y` (REQ-558), salvo gli alias di tipi.
    fn in_namespace_name(&self, i: usize) -> bool {
        let iu = i as u32;
        let in_using = self.s.usings.iter().any(|u| {
            u.tok <= iu && u.kind == super::syntax::UsingKind::Namespace && (u.tok as usize..self.s.toks.len()).find(|&k| self.is(k, ";")).is_some_and(|e| i < e)
        });
        let in_ns = (i.saturating_sub(16)..i).rev().take_while(|&k| self.ident(k) || self.is(k, ".") || self.is(k, "namespace")).any(|k| self.is(k, "namespace"));
        // Righe `@using` e `@namespace`, salvo gli alias e `@using static`.
        let razor = self.razor.is_some_and(|r| {
            r.ns_toks.iter().any(|&(a, b)| a <= iu && iu < b && !self.s.usings.iter().any(|u| u.kind != super::syntax::UsingKind::Namespace && a <= u.tok && u.tok < b))
        });
        in_using || in_ns || razor
    }

    /// Token dentro il valore di un attributo di componente senza `@`: è codice solo se il parametro non è `string`
    /// (REQ-541); per un parametro di tipo generico il valore è un tipo.
    fn attribute_value(&self, info: &super::razor::RazorInfo, i: usize) -> Option<At> {
        let pos = self.s.toks[i].s;
        for (ti, tag) in info.tags.iter().enumerate() {
            for a in &tag.attrs {
                let Some((vs, ve)) = a.value else { continue };
                if pos < vs || pos >= ve {
                    continue;
                }
                let param = self.tag_attribute(info, ti, &a.name);
                let msg = || At::Hit(Hit::None("La navigazione vale solo per il codice C# e Razor".into()));
                let Hit::Decls(f) = param else { return Some(msg()) };
                let r = self.r;
                if f.cands.iter().any(|&d| r.decl(d).kind == Kind::TypeParameter) {
                    // `TItem="Spazio.Tipo"`: dopo il punto il tipo qualificato si risolve come gli altri.
                    if i > 0 && self.is(i - 1, ".") {
                        return None;
                    }
                    let scope = self.scope_at(i);
                    let found = r.find_types(self.s.toks[i].t, self.generic_arity(i), &scope);
                    return Some(At::Hit(if found.is_empty() { Hit::absent(self.s.toks[i].t) } else { Hit::Decls(found) }));
                }
                let text = |d: D| {
                    let ty = r.s(r.decl(d).ty).trim_end_matches('?');
                    matches!(ty.strip_prefix("global::").unwrap_or(ty), "string" | "System.String")
                };
                if f.cands.iter().all(|&d| text(d)) {
                    return Some(msg());
                }
                return None;
            }
        }
        None
    }
}

