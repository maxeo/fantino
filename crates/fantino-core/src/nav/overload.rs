//! Scelta tra overload e costruttori in base agli argomenti (REQ-540, REQ-556).
use super::ctx::{Ctx, mismatch};
use super::lookup::{D, Found, R_ARGS, R_IF, R_MANY, R_OVERLOAD, Scope, Ty};
use super::syntax::{Kind, pf};

impl Ctx<'_, '_> {
    /// Metodi che accettano `n` argomenti (REQ-540); `ext` salta il parametro `this` di un'estensione chiamata col punto.
    pub(super) fn accepts(&self, d: D, n: usize, ext: bool) -> bool {
        let x = self.r.decl(d);
        let f = &self.r.idx.files[d.0 as usize];
        let ps = &f.params[x.params as usize..x.params as usize + x.nparams as usize];
        let ps = if ext && ps.first().is_some_and(|p| p.flags & pf::THIS != 0) { &ps[1..] } else { ps };
        let required = ps.iter().filter(|p| p.flags & (pf::DEFAULT | pf::PARAMS) == 0).count();
        let params = ps.last().is_some_and(|p| p.flags & pf::PARAMS != 0);
        n >= required && (n <= ps.len() || params)
    }

    /// Filtra i candidati per una chiamata con `(` in `open` (REQ-540). Il motivo c'è quando il risultato non può essere
    /// certo: overload non distinti, o nessun metodo che accetti quel numero di argomenti (allora restano tutti).
    pub fn filter_call(&self, cands: Vec<D>, open: Option<usize>, ext: bool) -> (Vec<D>, Option<&'static str>) {
        let Some(open) = open else { return (cands, None) };
        let args = self.args(open);
        let callable = |d: &D| matches!(self.r.decl(*d).kind, Kind::Method | Kind::Constructor | Kind::Delegate | Kind::LocalFunction);
        let methods: Vec<D> = cands.iter().copied().filter(callable).collect();
        if methods.is_empty() {
            return (cands, None);
        }
        let by_count: Vec<D> = methods.iter().copied().filter(|&d| self.accepts(d, args.len(), ext)).collect();
        if by_count.is_empty() {
            return (methods, Some(R_ARGS));
        }
        if by_count.len() == 1 {
            return (by_count, None);
        }
        let kinds: Vec<_> = args.iter().map(|&a| self.arg(a)).collect();
        let typed: Vec<D> = by_count
            .iter()
            .copied()
            .filter(|&d| {
                let x = self.r.decl(d);
                let f = &self.r.idx.files[d.0 as usize];
                let mut ps = &f.params[x.params as usize..x.params as usize + x.nparams as usize];
                if ext && ps.first().is_some_and(|p| p.flags & pf::THIS != 0) {
                    ps = &ps[1..];
                }
                let scope = self.r.scope_of(d);
                !kinds.iter().zip(ps).any(|(a, p)| p.flags & pf::PARAMS == 0 && (mismatch(a, self.r.s(p.ty)) || self.literal_to_class(a, self.r.s(p.ty), &scope)))
            })
            .collect();
        let out = if typed.is_empty() { by_count } else { typed };
        let distinct = out.len() > 1;
        (out, distinct.then_some(R_OVERLOAD))
    }

    /// Un letterale non va in un parametro che è una classe, una struct o un record del progetto (REQ-540).
    pub(super) fn literal_to_class(&self, a: &super::ctx::Arg, ty: &str, scope: &Scope) -> bool {
        use super::ctx::Arg;
        if !matches!(a, Arg::Lit(_) | Arg::Str | Arg::Bool | Arg::Char) || ty.ends_with('?') {
            return false;
        }
        match self.r.resolve_text(ty, scope) {
            Ty::Types(v, true) => v.iter().all(|&d| matches!(self.r.decl(d).kind, Kind::Class | Kind::Struct | Kind::Record | Kind::Component)),
            _ => false,
        }
    }

    /// Candidati trovati tra i membri: certi se resta un solo simbolo (REQ-559), possibili con il motivo.
    pub fn conclude(&self, cands: Vec<D>, certain: bool, open: Option<usize>, ext: bool) -> Found {
        let (cands, args) = self.filter_call(cands, open, ext);
        if cands.is_empty() {
            return Found::default();
        }
        // Rami diversi dello stesso `#if` (REQ-554).
        let conds: Vec<u32> = cands.iter().map(|&d| self.r.decl(d).cond).collect();
        let branches = conds.iter().any(|&a| a != 0 && conds.iter().any(|&b| b != a && b >> 8 == a >> 8));
        let mut f = self.r.group(cands, self.file);
        if branches {
            f.certain = false;
            f.reason = Some(R_IF.into());
        } else if !f.certain && f.cands.iter().all(|&d| self.r.decl(d).kind == Kind::Method) {
            f.reason = Some(R_OVERLOAD.into());
        }
        if args == Some(R_ARGS) {
            f.certain = false;
            f.reason = Some(R_ARGS.into());
        } else if !certain && f.certain {
            f.certain = false;
            f.reason = Some(R_MANY.into());
        }
        f
    }
}
