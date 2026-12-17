//! Tipi dedotti per le espressioni prima di un punto (REQ-539): membri, variabili locali, `var`, parametri delle
//! lambda e indizi dai metodi generici esterni.
use super::ctx::Ctx;
use super::eval::{Hit, RETURN_TYPES};
use super::lookup::{D, Scope, Ty};
use super::syntax::Kind;
use super::typ::{generic_in_expr, parse_type, text};

impl Ctx<'_, '_> {
    /// Tipo di una dichiarazione dell'indice usata come valore: campo, proprietà, parametro, metodo chiamato, tipo.
    pub fn member_type(&self, d: D) -> Ty {
        let r = self.r;
        let x = r.decl(d);
        match x.kind {
            Kind::Field | Kind::Property | Kind::Event | Kind::Parameter | Kind::Indexer => r.resolve_text(r.s(x.ty), &r.scope_of(d)),
            Kind::Method if RETURN_TYPES => r.resolve_text(r.s(x.ty), &r.scope_of(d)),
            Kind::EnumMember => Ty::Types(r.parent(d).into_iter().collect(), true),
            k if k.is_type() && k != Kind::Delegate => Ty::Types(vec![d], true),
            _ => Ty::Unknown,
        }
    }

    pub(super) fn local_type(&self, tok: u32) -> Ty {
        let Some(l) = self.locals.iter().find(|l| l.tok == tok) else { return Ty::Unknown };
        match (&l.ty, l.kind) {
            (None, Kind::Parameter) => self.lambda_hint(tok as usize),
            (None, Kind::Local) if l.init.is_some() && self.depth.get() < 4 => {
                let (a, b) = l.init.unwrap();
                self.depth.set(self.depth.get() + 1);
                let v = self.eval(a as usize, b as usize, &self.scope_at(a as usize));
                self.depth.set(self.depth.get() - 1);
                // Un solo tipo: con più strade il tipo resta da scegliere al passo dopo.
                match v.as_slice() {
                    [Ty::External(_)] => Ty::Unknown,
                    [t] => t.clone(),
                    _ => v.into_iter().find(|t| matches!(t, Ty::Types(..))).map_or(Ty::Unknown, |t| if let Ty::Types(v, _) = t { Ty::Types(v, false) } else { t }),
                }
            }
            (_, Kind::TypeParameter) | (None, _) => Ty::Unknown,
            (_, Kind::LocalFunction) if !RETURN_TYPES => Ty::Unknown,
            (Some(t), _) => self.r.resolve_text(t, &self.scope_at(tok as usize)),
        }
    }

    /// Parametro di lambda senza tipo: se la lambda sta negli argomenti di un metodo generico
    /// (`Render<T>(p => p.X)`), i tipi tra `<>` sono un indizio possibile; altrimenti sconosciuto.
    pub(super) fn lambda_hint(&self, tok: usize) -> Ty {
        let toks = &self.s.toks;
        let mut i = tok;
        while let Some(p) = self.enclosing(i, "(", ")") {
            if p >= 2 && toks[p - 1].is(">") {
                let mut depth = 0;
                let mut q = p - 1;
                while q > 0 {
                    if toks[q].is(">") {
                        depth += 1;
                    } else if toks[q].is("<") {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    } else if !(toks[q].ident() || toks[q].is(",") || toks[q].is(".") || toks[q].is("?") || toks[q].is("[") || toks[q].is("]")) {
                        break;
                    }
                    q -= 1;
                }
                if depth == 0 && q > 0 && self.ident(q - 1) && generic_in_expr(toks, q) == Some(p) {
                    let hints: Vec<Ty> = self.type_arg_hints(q - 1, &self.scope_at(tok)).into_iter().filter(|t| matches!(t, Ty::Types(..))).collect();
                    if let Some(h) = hints.into_iter().next() {
                        return h;
                    }
                }
            }
            i = p;
        }
        Ty::Unknown
    }

    /// Metodo generico esterno (`GetService<T>()`, `Render<T>()`): il risultato è spesso legato
    /// ai tipi tra `<>`, che diventano un indizio possibile accanto al tipo sconosciuto.
    pub(super) fn type_arg_hints(&self, i: usize, scope: &Scope) -> Vec<Ty> {
        let toks = &self.s.toks;
        let mut out = vec![];
        let mut k = i + 2;
        while let Some(e) = parse_type(toks, k) {
            if let Ty::Types(v, _) = self.r.resolve_text(&text(toks, k, e), scope) {
                out.push(Ty::Types(v, false));
            }
            if !self.is(e, ",") {
                break;
            }
            k = e + 1;
        }
        out.push(Ty::Unknown);
        out
    }

    /// Tipi di un membro trovato solo come possibile: il membro vero può essere un altro,
    /// quindi resta aperta anche la strada del tipo sconosciuto e un tipo esterno non chiude la catena.
    pub(super) fn uncertain(&self, v: Vec<Ty>, certain: bool) -> Vec<Ty> {
        let mut v: Vec<Ty> = if certain {
            v
        } else {
            v.into_iter()
                .filter_map(|t| match t {
                    Ty::Types(v, _) => Some(Ty::Types(v, false)),
                    Ty::External(_) | Ty::Unknown => None,
                    t => Some(t),
                })
                .chain([Ty::Unknown])
                .collect()
        };
        v.dedup();
        if v.is_empty() { vec![Ty::Unknown] } else { v }
    }

    /// Tipo restituito da una chiamata.
    pub(super) fn called(&self, hit: Hit) -> Vec<Ty> {
        match hit {
            Hit::Decls(f) if RETURN_TYPES => self.uncertain(f.cands.iter().map(|&d| self.member_type(d)).collect(), f.certain),
            Hit::Local(tok) if RETURN_TYPES => vec![self.local_type(tok)],
            _ => vec![Ty::Unknown],
        }
    }
}
