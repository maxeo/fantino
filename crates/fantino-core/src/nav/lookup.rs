//! Ricerca di tipi e membri nell'indice (REQ-538, REQ-539, REQ-549, REQ-550, REQ-552, REQ-553): namespace, `using`,
//! tipi annidati ed ereditati, parti `partial` e progetti visibili.
use super::file::Lang;
use super::index::{IDecl, IUsing, Index};
use super::syntax::{Kind, NONE, UsingKind, m};
use super::typ::parse_text;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Una dichiarazione dell'indice: file e posizione nell'elenco del file.
pub(crate) type D = (u32, u32);

/// Dove si trova un nome: file, namespace e tipi che lo contengono, dal più interno.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scope {
    pub file: u32,
    pub ns: String,
    pub chain: Vec<D>,
    /// Membro che contiene il nome, per i suoi parametri di tipo.
    pub member: Option<D>,
}

/// Tipo di un'espressione o di un tipo scritto.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ty {
    /// Tipi del progetto: più di uno se il nome è ambiguo; `certain` se trovato con regole certe.
    Types(Vec<D>, bool),
    /// Tipo fuori dal progetto, noto solo per nome (REQ-550).
    External(String),
    Namespace(String),
    Unknown,
}

/// Esito di una ricerca: candidati, se certo e perché no.
#[derive(Debug, Clone, Default)]
pub(crate) struct Found {
    pub cands: Vec<D>,
    pub certain: bool,
    pub reason: Option<String>,
}

impl Found {
    pub fn certain(cands: Vec<D>) -> Found {
        Found { cands, certain: true, reason: None }
    }
    pub fn possible(cands: Vec<D>, reason: impl Into<String>) -> Found {
        Found { cands, certain: false, reason: Some(reason.into()) }
    }
    pub fn is_empty(&self) -> bool {
        self.cands.is_empty()
    }
}

pub(crate) const R_UNKNOWN: &str = "tipo prima del punto non noto";
pub(crate) const R_MANY: &str = "più simboli con questo nome";
pub(crate) const R_OVERLOAD: &str = "overload non distinti";
pub(crate) const R_IMPORT: &str = "namespace non importato nel file";
pub(crate) const R_EXT: &str = "metodo di estensione non certo";
pub(crate) const R_IF: &str = "Dichiarato in più rami di #if";

pub(crate) struct Resolver<'i> {
    pub idx: &'i Index,
    usings: RefCell<HashMap<u32, Rc<Vec<IUsing>>>>,
}

impl<'i> Resolver<'i> {
    pub fn new(idx: &'i Index) -> Self {
        Resolver { idx, usings: RefCell::default() }
    }

    pub fn decl(&self, d: D) -> &'i IDecl {
        &self.idx.files[d.0 as usize].decls[d.1 as usize]
    }

    pub fn s(&self, sym: u32) -> &'i str {
        self.idx.strs.get(sym)
    }

    pub fn name(&self, d: D) -> &'i str {
        self.s(self.decl(d).name)
    }

    pub fn parent(&self, d: D) -> Option<D> {
        let p = self.decl(d).parent;
        (p != NONE).then_some((d.0, p))
    }

    /// Progetti visibili da un file; `None` vuol dire tutti (REQ-552).
    pub fn visible(&self, file: u32) -> Option<&'i [u32]> {
        let p = self.idx.files[file as usize].proj;
        (p != NONE).then(|| self.idx.projects[p as usize].visible.as_slice())
    }

    pub fn is_visible(&self, from: u32, d: D) -> bool {
        match self.visible(from) {
            None => true,
            Some(v) => {
                let p = self.idx.files[d.0 as usize].proj;
                p == NONE || v.binary_search(&p).is_ok()
            }
        }
    }

    pub fn project_name(&self, file: u32) -> &'i str {
        let p = self.idx.files[file as usize].proj;
        self.idx.projects.get(p as usize).map_or("", |p| p.name.as_str())
    }

    /// Nome completo con i tipi contenitori e il numero di parametri di tipo, per riconoscere le parti `partial`.
    pub fn full_name(&self, d: D) -> String {
        let mut parts = vec![];
        let mut cur = Some(d);
        while let Some(c) = cur {
            let x = self.decl(c);
            parts.push(format!("{}`{}", self.s(x.name), x.arity));
            cur = self.parent(c);
        }
        parts.push(self.s(self.decl(d).ns).to_string());
        parts.reverse();
        parts.join(".")
    }

    /// Parti di un tipo o di un metodo `partial`: stesso nome completo e stesso progetto (REQ-549).
    pub fn parts(&self, d: D) -> Vec<D> {
        let x = self.decl(d);
        if x.mods & m::PARTIAL == 0 {
            return vec![d];
        }
        let full = self.full_name(d);
        let proj = self.idx.files[d.0 as usize].proj;
        let mut out: Vec<D> = self
            .idx
            .named(self.s(x.name))
            .iter()
            .map(|&(_, f, i)| (f, i))
            .filter(|&o| {
                let y = self.decl(o);
                y.mods & m::PARTIAL != 0
                    && (y.kind == x.kind || y.kind.is_type() && x.kind.is_type())
                    && self.idx.files[o.0 as usize].proj == proj
                    && self.full_name(o) == full
                    && (x.kind != Kind::Method || y.nparams == x.nparams)
            })
            .collect();
        if !out.contains(&d) {
            out.push(d);
        }
        out.sort_unstable();
        out
    }

    /// Dichiarazioni contenute direttamente in `d`.
    pub fn children(&self, d: D) -> impl Iterator<Item = D> + '_ {
        let f = &self.idx.files[d.0 as usize];
        let x = &f.decls[d.1 as usize];
        (d.1 + 1..x.end.min(f.decls.len() as u32)).filter(move |&i| f.decls[i as usize].parent == d.1).map(move |i| (d.0, i))
    }

    /// `using` che valgono in un file: del file, globali del progetto, del file di progetto e, per i file Razor, degli
    /// `_Imports.razor` della cartella e di quelle superiori fino al progetto (REQ-538, REQ-542).
    pub fn usings(&self, file: u32) -> Rc<Vec<IUsing>> {
        if let Some(u) = self.usings.borrow().get(&file) {
            return u.clone();
        }
        let f = &self.idx.files[file as usize];
        let mut out: Vec<IUsing> = f.usings.to_vec();
        if let Some(p) = self.idx.projects.get(f.proj as usize) {
            out.extend(p.usings.iter().copied());
        } else {
            // Senza progetto valgono i `global using` di tutti i file (REQ-552).
            for g in &self.idx.files {
                out.extend(g.usings.iter().filter(|u| u.global));
            }
        }
        if matches!(f.lang, Lang::Razor | Lang::Cshtml) {
            let proj_dir = self.idx.projects.get(f.proj as usize).map_or("", |p| p.dir.as_str());
            let mut dir = super::project::dir_of(&f.path);
            loop {
                for name in ["_Imports.razor", "_ViewImports.cshtml"] {
                    let p = if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") };
                    if let Some(&k) = self.idx.by_path.get(p.as_str()) {
                        out.extend(self.idx.files[k as usize].usings.iter().copied());
                    }
                }
                if dir.is_empty() || dir.len() <= proj_dir.len() {
                    break;
                }
                dir = super::project::dir_of(dir);
            }
        }
        let rc = Rc::new(out);
        self.usings.borrow_mut().insert(file, rc.clone());
        rc
    }

    /// Ambito di una dichiarazione dell'indice: per risolvere i tipi scritti nella dichiarazione stessa.
    pub fn scope_of(&self, d: D) -> Scope {
        let mut chain = vec![];
        let mut member = None;
        let x = self.decl(d);
        let mut cur = if x.kind.is_type() { Some(d) } else { self.parent(d) };
        if !x.kind.is_type() {
            member = Some(d);
        }
        while let Some(c) = cur {
            if self.decl(c).kind.is_type() {
                chain.push(c);
            }
            cur = self.parent(c);
        }
        Scope { file: d.0, ns: self.s(x.ns).to_string(), chain, member }
    }

    /// Tipi da cui eredita un tipo, con tutte le sue parti, risolti nel contesto di ogni parte (REQ-550).
    pub fn bases(&self, t: D) -> Vec<(String, Ty)> {
        let mut out = vec![];
        for p in self.parts(t) {
            let x = self.decl(p);
            let f = &self.idx.files[p.0 as usize];
            let scope = Scope { chain: self.scope_of(p).chain.into_iter().skip(1).collect(), ..self.scope_of(p) };
            for &b in &f.bases[x.bases as usize..(x.bases + x.nbases as u32) as usize] {
                let text = self.s(b).to_string();
                let ty = self.resolve_text(&text, &scope);
                out.push((text, ty));
            }
        }
        out
    }

    /// Tipi del progetto da cui eredita un tipo, direttamente: (tipi, certo).
    pub fn base_types(&self, t: D) -> Vec<(Vec<D>, bool)> {
        self.bases(t)
            .into_iter()
            .filter_map(|(_, ty)| match ty {
                Ty::Types(v, c) => Some((v, c)),
                _ => None,
            })
            .collect()
    }

    /// Membri con un nome di un tipo, nelle sue parti e nei tipi da cui eredita dal più vicino; un livello che li
    /// dichiara nasconde i successivi (REQ-537, REQ-553). Restituisce anche se i tipi da cui eredita erano certi.
    pub fn members(&self, types: &[D], name: &str) -> (Vec<D>, bool) {
        let mut level: Vec<D> = types.iter().flat_map(|&t| self.parts(t)).collect();
        let mut seen: Vec<D> = vec![];
        let mut certain = true;
        let mut first = true;
        for _ in 0..16 {
            let mut found = vec![];
            for &t in &level {
                for c in self.children(t) {
                    let x = self.decl(c);
                    if self.s(x.name) == name && x.kind != Kind::TypeParameter && (first || x.mods & m::PRIVATE == 0 || x.kind == Kind::Parameter) {
                        // I parametri del costruttore primario si cercano a parte (REQ-537, passo 3).
                        if x.kind != Kind::Parameter {
                            found.push(c);
                        }
                    }
                }
            }
            if !found.is_empty() {
                found.sort_unstable();
                found.dedup();
                return (found, certain);
            }
            seen.extend(level.iter().copied());
            let mut next = vec![];
            for &t in &level {
                for (v, c) in self.base_types(t) {
                    certain &= c && v.len() == 1;
                    for b in v {
                        for p in self.parts(b) {
                            if !seen.contains(&p) && !next.contains(&p) {
                                next.push(p);
                            }
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
            first = false;
        }
        (vec![], certain)
    }

    /// Nomi dei tipi esterni da cui eredita un tipo, anche indirettamente (per i messaggi di REQ-562).
    pub fn external_bases(&self, types: &[D]) -> Vec<String> {
        let mut out = vec![];
        let mut level: Vec<D> = types.to_vec();
        for _ in 0..8 {
            let mut next = vec![];
            for &t in &level {
                for (text, ty) in self.bases(t) {
                    match ty {
                        Ty::External(_) => out.push(text),
                        Ty::Types(v, _) => next.extend(v),
                        _ => {}
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        out.dedup();
        out
    }

    /// Parametri di tipo visibili in un ambito: del membro e dei tipi che lo contengono.
    pub fn type_param(&self, name: &str, scope: &Scope) -> Option<D> {
        let owners = scope.member.into_iter().chain(scope.chain.iter().copied());
        for o in owners {
            for p in self.parts(o) {
                if let Some(c) = self.children(p).find(|&c| self.decl(c).kind == Kind::TypeParameter && self.name(c) == name) {
                    return Some(c);
                }
            }
        }
        None
    }

    /// Un tipo scritto, risolto in un ambito (REQ-538, REQ-539: `T?` vale come `T`).
    pub fn resolve_text(&self, text: &str, scope: &Scope) -> Ty {
        let Some(t) = parse_text(text) else { return Ty::Unknown };
        if t.opaque {
            return Ty::External(t.name);
        }
        if t.qualifier.is_empty() {
            if self.type_param(&t.name, scope).is_some() {
                return Ty::Unknown;
            }
            let f = self.find_types(&t.name, t.arity(), scope);
            if f.is_empty() {
                return Ty::External(t.name);
            }
            return Ty::Types(f.cands, f.certain);
        }
        let qual: Vec<&str> = t.qualifier.iter().map(|q| q.0.as_str()).collect();
        let f = self.qualified_type(&qual, &t.name, t.arity(), scope);
        if f.is_empty() { Ty::External(t.name) } else { Ty::Types(f.cands, f.certain) }
    }

    /// `A.B.Nome`: `A.B` è un namespace (anche relativo al namespace corrente o un alias) o un tipo.
    pub fn qualified_type(&self, qual: &[&str], name: &str, arity: usize, scope: &Scope) -> Found {
        let joined = qual.join(".");
        let all = self.types_named(name, Some(arity));
        let usings = self.usings(scope.file);
        let mut prefixes: Vec<String> = vec![joined.clone()];
        let mut ns = scope.ns.as_str();
        while !ns.is_empty() {
            prefixes.push(format!("{ns}.{joined}"));
            ns = ns.rsplit_once('.').map_or("", |x| x.0);
        }
        // Alias come prima parte: `Alias.Nome`.
        for u in usings.iter().filter(|u| u.kind == UsingKind::Alias && self.s(u.alias) == qual[0]) {
            let rest = qual[1..].join(".");
            let target = self.s(u.target);
            prefixes.push(if rest.is_empty() { target.to_string() } else { format!("{target}.{rest}") });
        }
        for p in &prefixes {
            let c: Vec<D> = all.iter().copied().filter(|&d| self.decl(d).parent == NONE && self.s(self.decl(d).ns) == p).collect();
            if !c.is_empty() {
                return self.group(c, scope.file);
            }
        }
        // Tipo annidato: la parte prima è un tipo.
        let outer = self.qualified_or_simple(qual, scope);
        let c: Vec<D> = all.iter().copied().filter(|&d| self.parent(d).is_some_and(|p| outer.cands.iter().any(|&o| self.parts(o).contains(&p)))).collect();
        if !c.is_empty() {
            let mut f = self.group(c, scope.file);
            f.certain &= outer.certain;
            return f;
        }
        Found::default()
    }

    fn qualified_or_simple(&self, qual: &[&str], scope: &Scope) -> Found {
        match qual {
            [] => Found::default(),
            [one] => self.find_types(one, 0, scope),
            [rest @ .., last] => self.qualified_type(rest, last, 0, scope),
        }
    }

    /// Tipi dell'indice con un nome e, se indicato, un numero di parametri di tipo.
    pub fn types_named(&self, name: &str, arity: Option<usize>) -> Vec<D> {
        self.idx
            .named(name)
            .iter()
            .map(|&(_, f, i)| (f, i))
            .filter(|&d| {
                let x = self.decl(d);
                x.kind.is_type() && arity.is_none_or(|a| a == x.arity as usize)
            })
            .collect()
    }

    /// Raggruppa candidati in simboli: certo se ne resta uno solo, anche con più parti (REQ-559).
    pub fn group(&self, mut c: Vec<D>, from: u32) -> Found {
        c.sort_unstable();
        c.dedup();
        let vis: Vec<D> = c.iter().copied().filter(|&d| self.is_visible(from, d)).collect();
        if vis.is_empty() {
            let proj = c.first().map(|&d| self.project_name(d.0)).unwrap_or("");
            return Found::possible(c, format!("In un progetto non referenziato: {proj}"));
        }
        let first = self.parts(vis[0]);
        if vis.iter().all(|d| first.contains(d)) {
            Found::certain(vis)
        } else {
            Found::possible(vis, R_MANY)
        }
    }

    /// Tipi con un nome visibili in un ambito, nell'ordine di REQ-538.
    pub fn find_types(&self, name: &str, arity: usize, scope: &Scope) -> Found {
        let all = self.types_named(name, Some(arity));
        if all.is_empty() {
            return self.alias(name, scope);
        }
        // 1. Tipi annidati nei tipi che contengono il nome, anche ereditati.
        for &t in &scope.chain {
            let (found, certain) = self.members(&[t], name);
            let types: Vec<D> = found.into_iter().filter(|&d| all.contains(&d)).collect();
            if !types.is_empty() {
                let mut f = self.group(types, scope.file);
                f.certain &= certain;
                return f;
            }
        }
        let top: Vec<D> = all.iter().copied().filter(|&d| self.decl(d).parent == NONE).collect();
        // 2. Namespace del file e quelli che lo contengono.
        let mut ns = scope.ns.as_str();
        loop {
            let c: Vec<D> = top.iter().copied().filter(|&d| self.s(self.decl(d).ns) == ns && self.is_visible(scope.file, d)).collect();
            if !c.is_empty() {
                return self.group(c, scope.file);
            }
            if ns.is_empty() {
                break;
            }
            ns = ns.rsplit_once('.').map_or("", |x| x.0);
        }
        let usings = self.usings(scope.file);
        // 3. Alias.
        let a = self.alias(name, scope);
        if !a.is_empty() {
            return a;
        }
        // 4. Namespace dei `using`.
        let c: Vec<D> = top
            .iter()
            .copied()
            .filter(|&d| {
                let ns = self.decl(d).ns;
                usings.iter().any(|u| u.kind == UsingKind::Namespace && u.target == ns) && self.is_visible(scope.file, d)
            })
            .collect();
        if !c.is_empty() {
            return self.group(c, scope.file);
        }
        // Progetti non referenziati, poi namespace non importati: risultati solo possibili (REQ-552).
        let hidden: Vec<D> = top.iter().copied().filter(|&d| !self.is_visible(scope.file, d)).collect();
        let seen: Vec<D> = top.iter().copied().filter(|&d| self.is_visible(scope.file, d)).collect();
        if !seen.is_empty() {
            return Found::possible(seen, R_IMPORT);
        }
        if !hidden.is_empty() {
            return self.group(hidden, scope.file);
        }
        Found::default()
    }

    /// Namespace scritto con un nome solo, cercato come i tipi (REQ-538, passo 2): dentro i namespace che contengono il
    /// file, dal più interno, poi come nome completo.
    pub fn relative_namespace(&self, name: &str, scope: &Scope) -> Option<String> {
        let mut ns = scope.ns.as_str();
        while !ns.is_empty() {
            let full = format!("{ns}.{name}");
            if self.is_namespace(&full) {
                return Some(full);
            }
            ns = ns.rsplit_once('.').map_or("", |x| x.0);
        }
        self.is_namespace(name).then(|| name.to_string())
    }

    /// Alias di `using` con quel nome (REQ-538, passo 3).
    fn alias(&self, name: &str, scope: &Scope) -> Found {
        for u in self.usings(scope.file).iter().filter(|u| u.kind == UsingKind::Alias && self.s(u.alias) == name) {
            if let Ty::Types(v, c) = self.resolve_text(self.s(u.target), &Scope { file: scope.file, ..Default::default() }) {
                return Found { cands: v, certain: c, reason: (!c).then(|| R_MANY.to_string()) };
            }
        }
        Found::default()
    }

    /// Vero se un namespace esiste nell'indice.
    pub fn is_namespace(&self, ns: &str) -> bool {
        self.idx.strs.find(ns).is_some_and(|sym| self.idx.all_ns.binary_search(&sym).is_ok())
    }
}
