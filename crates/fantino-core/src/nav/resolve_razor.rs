//! Tag e attributi dei componenti Razor (REQ-543 - REQ-546).
use super::ctx::Ctx;
use super::eval::Hit;
use super::lookup::{D, Found, Ty};
use super::razor::RazorInfo;
use super::resolve::At;
use super::syntax::{Kind, NONE, UsingKind, m};
use std::collections::HashMap;

/// Classi da cui eredita un componente scritto in C# (REQ-543).
const COMPONENT_BASES: [&str; 4] = ["ComponentBase", "LayoutComponentBase", "OwningComponentBase", "IComponent"];
pub(crate) const R_COMPONENT: &str = "componente fuori dai namespace visibili";

/// Nome di un tipo scritto senza namespace e senza argomenti generici.
fn bare(text: &str) -> &str {
    let t = text.split('<').next().unwrap_or(text);
    t.rsplit('.').next().unwrap_or(t)
}

/// Tipo `RenderFragment` o `RenderFragment<T>`, anche con il namespace o `?`: non `RenderFragmentNota`.
fn fragment(ty: &str) -> bool {
    bare(ty.trim_end_matches('?')) == "RenderFragment"
}

impl Ctx<'_, '_> {
    /// Vero per i componenti: file `.razor` o classi che ereditano da `ComponentBase` o simili (REQ-543).
    pub fn is_component(&self, d: D) -> bool {
        let r = self.r;
        let mut level = vec![d];
        for _ in 0..10 {
            let mut next = vec![];
            for &t in &level {
                if r.parts(t).iter().any(|&p| r.decl(p).kind == Kind::Component) {
                    return true;
                }
                for (text, ty) in r.bases(t) {
                    if COMPONENT_BASES.contains(&bare(&text)) {
                        return true;
                    }
                    if let Ty::Types(v, _) = ty {
                        next.extend(v);
                    }
                }
            }
            if next.is_empty() {
                return false;
            }
            level = next;
        }
        false
    }

    /// Componenti con il nome di un tag (REQ-543): certi nel namespace del file, nei namespace di `@using` o con il
    /// nome completo; possibili se solo in altri namespace.
    pub fn components(&self, tag: &str) -> Found {
        let r = self.r;
        let (qual, name) = match tag.rsplit_once('.') {
            Some((q, n)) => (Some(q), n),
            None => (None, tag),
        };
        let all: Vec<D> = r.types_named(name, None).into_iter().filter(|&d| self.is_component(d)).collect();
        if all.is_empty() {
            return Found::default();
        }
        let here = self.r.s(self.r.decl((self.file, 0)).ns).to_string();
        let usings = r.usings(self.file);
        // Un tag qualificato è certo solo se il namespace si raggiunge: nome completo, relativo al namespace del file o a
        // un `@using` del file e dei `_Imports.razor`.
        let ok_ns = |ns: &str| match qual {
            Some(q) => ns == q || ns == format!("{here}.{q}") || usings.iter().any(|u| u.kind == UsingKind::Namespace && format!("{}.{q}", r.s(u.target)) == ns),
            None => ns == here || usings.iter().any(|u| u.kind == UsingKind::Namespace && r.s(u.target) == ns),
        };
        let top: Vec<D> = all.iter().copied().filter(|&d| r.decl(d).parent == NONE).collect();
        let good: Vec<D> = top.iter().copied().filter(|&d| ok_ns(r.s(r.decl(d).ns)) && r.is_visible(self.file, d)).collect();
        if !good.is_empty() {
            return self.razor_parts(r.group(good, self.file));
        }
        let rest: Vec<D> = if top.is_empty() { all } else { top };
        let mut f = r.group(rest, self.file);
        if f.certain {
            f.certain = false;
            f.reason = Some(R_COMPONENT.into());
        }
        self.razor_parts(f)
    }

    /// Per un componente con file `.razor` si va solo al file `.razor` (REQ-546).
    fn razor_parts(&self, mut f: Found) -> Found {
        let r = self.r;
        let razor: Vec<D> = f.cands.iter().copied().filter(|&d| r.decl(d).kind == Kind::Component).collect();
        if !razor.is_empty() {
            let others: Vec<D> = f.cands.iter().copied().filter(|&d| r.decl(d).kind != Kind::Component && !razor.iter().any(|&z| r.parts(z).contains(&d))).collect();
            f.cands = razor.into_iter().chain(others).collect();
        }
        f
    }

    /// Componente di un tag, o parametro `RenderFragment` del componente che lo contiene (REQ-545). Gli antenati si
    /// risolvono dal più esterno, senza ricorsione: i tag annidati possono essere migliaia.
    pub fn tag_component(&self, info: &RazorInfo, ti: usize) -> Hit {
        let mut chain = vec![ti];
        while let Some(&k) = chain.last() {
            match info.tags[k].parent {
                NONE => break,
                p => chain.push(p as usize),
            }
        }
        let mut known: HashMap<&str, Found> = HashMap::new();
        let mut hit: Option<Hit> = None;
        for &k in chain.iter().rev() {
            hit = Some(self.tag_hit(&info.tags[k].name, hit.as_ref(), &mut known));
        }
        hit.unwrap_or_else(|| Hit::absent(&info.tags[ti].name))
    }

    /// Esito di un tag dato quello del tag che lo contiene; `known` ricorda i componenti già cercati per nome.
    fn tag_hit<'n>(&self, name: &'n str, parent: Option<&Hit>, known: &mut HashMap<&'n str, Found>) -> Hit {
        let r = self.r;
        if let Some(Hit::Decls(parent)) = parent {
            let types: Vec<D> = parent.cands.iter().copied().filter(|&d| r.decl(d).kind.is_type()).collect();
            let (params, certain) = r.members(&types, name);
            let frag: Vec<D> = params.into_iter().filter(|&d| r.decl(d).mods & m::PARAMETER != 0 && fragment(r.s(r.decl(d).ty))).collect();
            if !frag.is_empty() {
                let mut f = r.group(frag, self.file);
                f.certain &= certain && parent.certain;
                return Hit::Decls(f);
            }
        }
        let f = known.entry(name).or_insert_with(|| self.components(name)).clone();
        if f.is_empty() { Hit::absent(name) } else { Hit::Decls(f) }
    }

    /// Parametro di un componente per un attributo del suo tag (REQ-544), o parametro di tipo per `TItem="..."`.
    pub fn tag_attribute(&self, info: &RazorInfo, ti: usize, name: &str) -> Hit {
        let tag = &info.tags[ti];
        let Hit::Decls(comp) = self.tag_component(info, ti) else { return Hit::absent(&tag.name) };
        let r = self.r;
        let types: Vec<D> = comp.cands.iter().copied().filter(|&d| r.decl(d).kind.is_type()).collect();
        if types.is_empty() {
            return Hit::None(format!("Nessun parametro {name} in {}", tag.name));
        }
        let tp: Vec<D> = types.iter().flat_map(|&t| r.parts(t)).flat_map(|p| r.children(p).collect::<Vec<_>>()).filter(|&c| r.decl(c).kind == Kind::TypeParameter && r.name(c) == name).collect();
        if !tp.is_empty() {
            return Hit::Decls(Found { cands: tp, certain: comp.certain, reason: comp.reason.clone() });
        }
        let (found, certain) = r.members(&types, name);
        let params: Vec<D> = found.into_iter().filter(|&d| r.decl(d).mods & m::PARAMETER != 0).collect();
        if params.is_empty() {
            // `ValoreChanged` e simili si trovano come ogni parametro; senza parametro non c'è dichiarazione.
            return Hit::None(format!("Nessun parametro {name} in {}", tag.name));
        }
        let mut f = r.group(params, self.file);
        if !(certain && comp.certain) && f.certain {
            f.certain = false;
            f.reason = comp.reason.clone().or(Some(super::lookup::R_MANY.into()));
        }
        Hit::Decls(f)
    }

    /// Nome di tag o di attributo di componente nel byte `off`, se c'è.
    pub fn at_razor(&self, off: u32) -> Option<(At, String, u32)> {
        let info = self.razor?;
        for (ti, tag) in info.tags.iter().enumerate() {
            let len = tag.name.len() as u32;
            let on = |p: u32| p != NONE && p <= off && off <= p + len;
            if on(tag.pos) || on(tag.close) {
                let start = if on(tag.pos) { tag.pos } else { tag.close };
                return Some((At::Hit(self.tag_component(info, ti)), tag.name.clone(), start));
            }
            for a in &tag.attrs {
                if a.pos <= off && off <= a.pos + a.name.len() as u32 {
                    return Some((At::Hit(self.tag_attribute(info, ti, &a.name)), a.name.clone(), a.pos));
                }
            }
        }
        None
    }
}
