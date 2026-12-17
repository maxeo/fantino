//! Indice del progetto attivo in memoria (REQ-524, REQ-534): dichiarazioni, `using` e nomi usati di ogni file, in forma
//! compatta con stringhe internate, più i progetti .NET e la loro visibilità.
use super::file::{Lang, Parsed, State};
use super::intern::{Interner, Sym};
use super::project::{ProjectFile, dir_of};
use super::syntax::{Kind, NONE, UsingKind};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IDecl {
    pub name: Sym,
    pub ns: Sym,
    pub ty: Sym,
    pub pos: u32,
    pub parent: u32,
    pub end: u32,
    pub cond: u32,
    pub mods: u32,
    pub params: u32,
    pub nparams: u16,
    pub nbases: u8,
    pub arity: u8,
    pub bases: u32,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IParam {
    pub name: Sym,
    pub ty: Sym,
    pub pos: u32,
    pub flags: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IUsing {
    pub kind: UsingKind,
    pub global: bool,
    pub alias: Sym,
    pub target: Sym,
}

#[derive(Debug, Clone)]
pub(crate) struct IFile {
    pub path: Box<str>,
    pub size: u64,
    pub mtime: u64,
    pub hash: u64,
    pub lang: Lang,
    pub state: State,
    pub decls: Box<[IDecl]>,
    pub params: Box<[IParam]>,
    pub bases: Box<[Sym]>,
    pub usings: Box<[IUsing]>,
    pub namespaces: Box<[Sym]>,
    pub uses: Box<[u32]>,
    pub razor_ns: Sym,
    pub project: Option<Box<ProjectFile>>,
    /// Progetto .NET del file, calcolato dal collegamento; `NONE` se è fuori da ogni progetto.
    pub proj: u32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Project {
    pub file: u32,
    pub dir: String,
    pub name: String,
    pub root_ns: String,
    /// Progetti visibili, compreso se stesso (REQ-552), ordinati.
    pub visible: Vec<u32>,
    /// `global using` dei file C# e elementi `Using` del progetto e dei `Directory.Build.props`.
    pub usings: Vec<IUsing>,
}

/// Indice di un progetto aperto.
#[derive(Debug, Clone, Default)]
pub struct Index {
    pub(crate) root: PathBuf,
    pub(crate) strs: Interner,
    pub(crate) files: Vec<IFile>,
    pub(crate) by_path: HashMap<Box<str>, u32>,
    pub(crate) projects: Vec<Project>,
    /// (nome, file, dichiarazione) ordinati per nome.
    pub(crate) by_name: Vec<(Sym, u32, u32)>,
    /// Tutti i namespace del progetto, anche quelli dei soli componenti Razor e i loro prefissi, ordinati.
    pub(crate) all_ns: Vec<Sym>,
    /// Momento del salvataggio in nanosecondi: i file cambiati vicino a questo momento si ricontrollano (REQ-529).
    pub(crate) saved_at: u64,
}

/// Numeri dell'indice, per le misure (REQ-587 - REQ-595).
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub files: usize,
    pub decls: usize,
    pub strings: usize,
    pub projects: usize,
    /// Byte occupati in memoria dalle strutture dell'indice.
    pub heap: usize,
}

impl Index {
    pub fn new(root: impl Into<PathBuf>) -> Index {
        Index { root: root.into(), ..Default::default() }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    pub(crate) fn file(&self, rel: &str) -> Option<u32> {
        self.by_path.get(rel).copied()
    }

    /// Inserisce o sostituisce un file letto.
    pub(crate) fn insert(&mut self, rel: &str, meta: (u64, u64, u64), lang: Lang, state: State, p: Parsed) {
        let s = &mut self.strs;
        let mut params = vec![];
        let mut bases = vec![];
        let decls = p
            .decls
            .iter()
            .map(|d| {
                let start = params.len() as u32;
                params.extend(d.params.iter().map(|q| IParam { name: s.intern(&q.name), ty: s.intern(&q.ty), pos: q.pos, flags: q.flags }));
                let b = bases.len() as u32;
                bases.extend(d.bases.iter().take(255).map(|x| s.intern(x)));
                IDecl {
                    name: s.intern(&d.name),
                    ns: s.intern(&d.ns),
                    ty: s.intern(&d.ty),
                    pos: d.pos,
                    parent: d.parent,
                    end: d.end,
                    cond: d.cond,
                    mods: d.mods,
                    params: start,
                    nparams: d.params.len().min(u16::MAX as usize) as u16,
                    nbases: d.bases.len().min(255) as u8,
                    arity: d.arity,
                    bases: b,
                    kind: d.kind,
                }
            })
            .collect::<Vec<_>>();
        let usings = p
            .usings
            .iter()
            .map(|u| IUsing { kind: u.kind, global: u.global, alias: s.intern(&u.alias), target: s.intern(&u.target) })
            .collect::<Vec<_>>();
        let namespaces = p.namespaces.iter().map(|n| s.intern(n)).collect::<Vec<_>>();
        let f = IFile {
            path: rel.into(),
            size: meta.0,
            mtime: meta.1,
            hash: meta.2,
            lang,
            state,
            decls: decls.into(),
            params: params.into(),
            bases: bases.into(),
            usings: usings.into(),
            namespaces: namespaces.into(),
            uses: p.uses.into(),
            razor_ns: p.razor_ns.map_or(0, |n| s.intern(&n)),
            project: p.project.map(Box::new),
            proj: NONE,
        };
        match self.by_path.get(rel) {
            Some(&i) => self.files[i as usize] = f,
            None => {
                self.by_path.insert(rel.into(), self.files.len() as u32);
                self.files.push(f);
            }
        }
    }

    pub(crate) fn remove(&mut self, rel: &str) -> bool {
        let Some(i) = self.by_path.remove(rel) else { return false };
        self.files.swap_remove(i as usize);
        if let Some(moved) = self.files.get(i as usize) {
            self.by_path.insert(moved.path.clone(), i);
        }
        true
    }

    /// Ricalcola ciò che dipende da più file: progetti, visibilità, namespace dei componenti, elenco per nome.
    pub(crate) fn link(&mut self) {
        self.link_projects();
        self.link_razor();
        let mut by_name = Vec::with_capacity(self.by_name.len());
        for (fi, f) in self.files.iter().enumerate() {
            for (di, d) in f.decls.iter().enumerate() {
                if d.name != 0 {
                    by_name.push((d.name, fi as u32, di as u32));
                }
            }
        }
        by_name.sort_unstable();
        self.by_name = by_name;
        // Le stringhe crescono a blocchi durante la lettura: la capacità in più è memoria persa.
        self.strs.shrink();
        let mut names: Vec<String> = vec![];
        let mut seen = std::collections::HashSet::new();
        for f in &self.files {
            for &s in f.namespaces.iter().chain(f.decls.iter().map(|d| &d.ns)) {
                if s != 0 && seen.insert(s) {
                    names.push(self.strs.get(s).to_string());
                }
            }
        }
        let mut all = std::collections::BTreeSet::new();
        for n in names {
            let mut acc = n.as_str();
            loop {
                all.insert(self.strs.intern(acc));
                match acc.rsplit_once('.') {
                    Some((a, _)) => acc = a,
                    None => break,
                }
            }
        }
        self.all_ns = all.into_iter().collect();
    }

    fn link_projects(&mut self) {
        let mut projects: Vec<Project> = vec![];
        let mut raw = vec![];
        for (i, f) in self.files.iter().enumerate() {
            if f.lang != Lang::Project {
                continue;
            }
            let p = f.project.as_deref().cloned().unwrap_or_default();
            let file_name = f.path.rsplit('/').next().unwrap_or(&f.path);
            let name = file_name.rsplit_once('.').map_or(file_name, |x| x.0).to_string();
            let dir = dir_of(&f.path).to_string();
            // Proprietà dei Directory.Build.props della cartella e di quelle superiori, la più vicina vince.
            let mut root_ns = p.root_ns.clone().filter(|r| !r.contains("$("));
            let mut usings: Vec<(String, String, bool)> = p.usings.clone();
            let mut implicit = p.implicit;
            let mut d = Some(dir.as_str());
            while let Some(cur) = d {
                let props = if cur.is_empty() { "Directory.Build.props".to_string() } else { format!("{cur}/Directory.Build.props") };
                if let Some(pp) = self.by_path.get(props.as_str()).and_then(|&k| self.files[k as usize].project.as_deref()) {
                    root_ns = root_ns.or(pp.root_ns.clone().filter(|r| !r.contains("$(")));
                    implicit |= pp.implicit;
                    usings.extend(pp.usings.iter().cloned());
                }
                d = if cur.is_empty() { None } else { Some(dir_of(cur)) };
            }
            if implicit {
                usings.extend(super::project::implicit_usings(&p.sdk).into_iter().map(|n| (n.to_string(), String::new(), false)));
            }
            raw.push(usings);
            projects.push(Project { file: i as u32, root_ns: root_ns.unwrap_or_else(|| name.clone()), name, dir, visible: vec![], usings: vec![] });
        }
        for (p, raw) in projects.iter_mut().zip(raw) {
            for (t, a, st) in raw {
                let kind = if !a.is_empty() { UsingKind::Alias } else if st { UsingKind::Static } else { UsingKind::Namespace };
                p.usings.push(IUsing { kind, global: true, alias: self.strs.intern(&a), target: self.strs.intern(&t) });
            }
        }
        projects.sort_by(|a, b| a.dir.len().cmp(&b.dir.len()).then(a.dir.cmp(&b.dir)));
        // Progetto di ogni file: quello con la cartella più interna che lo contiene.
        let inside = |dir: &str, path: &str| dir.is_empty() || path.len() > dir.len() && path.starts_with(dir) && path.as_bytes()[dir.len()] == b'/';
        for f in &mut self.files {
            f.proj = projects.iter().rposition(|p| inside(&p.dir, &f.path)).map_or(NONE, |p| p as u32);
        }
        // Riferimenti diretti, poi la chiusura (REQ-552).
        let direct: Vec<Vec<u32>> = projects
            .iter()
            .map(|p| {
                let refs = &self.files[p.file as usize].project.as_deref().map(|x| x.refs.clone()).unwrap_or_default();
                refs.iter().filter_map(|r| projects.iter().position(|q| *self.files[q.file as usize].path == **r).map(|x| x as u32)).collect()
            })
            .collect();
        for i in 0..projects.len() {
            let mut seen = vec![i as u32];
            let mut k = 0;
            while k < seen.len() {
                for &r in &direct[seen[k] as usize] {
                    if !seen.contains(&r) {
                        seen.push(r);
                    }
                }
                k += 1;
            }
            seen.sort_unstable();
            projects[i].visible = seen;
        }
        // `global using` dei file C#: valgono per tutto il progetto del file.
        for f in &self.files {
            if f.proj == NONE {
                continue;
            }
            let globals: Vec<IUsing> = f.usings.iter().filter(|u| u.global).copied().collect();
            projects[f.proj as usize].usings.extend(globals);
        }
        self.projects = projects;
    }

    /// Namespace dei componenti Razor (REQ-542): `@namespace` del file, del `_Imports.razor` più vicino seguito dalle
    /// cartelle, o `RootNamespace` del progetto seguito dalle cartelle.
    fn link_razor(&mut self) {
        let mut updates = vec![];
        for (fi, f) in self.files.iter().enumerate() {
            if f.lang != Lang::Razor || f.decls.is_empty() {
                continue;
            }
            let ns = if f.razor_ns != 0 && !f.path.ends_with("_Imports.razor") {
                self.strs.get(f.razor_ns).to_string()
            } else {
                self.razor_namespace(&f.path, f.proj)
            };
            updates.push((fi, ns));
        }
        for (fi, ns) in updates {
            let sym = self.strs.intern(&ns);
            let f = &mut self.files[fi];
            let mut decls = f.decls.to_vec();
            for d in &mut decls {
                d.ns = sym;
            }
            f.decls = decls.into();
        }
    }

    fn razor_namespace(&self, path: &str, proj: u32) -> String {
        let proj_dir = self.projects.get(proj as usize).map_or("", |p| p.dir.as_str());
        let dir = dir_of(path);
        let mut cur = dir;
        loop {
            let imports = if cur.is_empty() { "_Imports.razor".to_string() } else { format!("{cur}/_Imports.razor") };
            if let Some(&k) = self.by_path.get(imports.as_str()) {
                let ns = self.files[k as usize].razor_ns;
                if ns != 0 {
                    return join_folders(self.strs.get(ns), &dir[cur.len()..]);
                }
            }
            if cur.len() <= proj_dir.len() || cur.is_empty() {
                break;
            }
            cur = dir_of(cur);
        }
        let base = self.projects.get(proj as usize).map_or("", |p| p.root_ns.as_str());
        let rest = if proj_dir.is_empty() { dir } else { dir.get(proj_dir.len()..).unwrap_or("") };
        join_folders(base, rest)
    }

    /// Dichiarazioni con un nome.
    pub(crate) fn named(&self, name: &str) -> &[(Sym, u32, u32)] {
        let Some(sym) = self.strs.find(name) else { return &[] };
        let a = self.by_name.partition_point(|x| x.0 < sym);
        let b = self.by_name.partition_point(|x| x.0 <= sym);
        &self.by_name[a..b]
    }

    pub fn stats(&self) -> Stats {
        let mut heap = self.strs.heap() + self.by_name.capacity() * 12 + self.files.capacity() * size_of::<IFile>();
        heap += self.by_path.capacity() * (size_of::<Box<str>>() + 8);
        let mut decls = 0;
        for f in &self.files {
            decls += f.decls.len();
            heap += f.path.len() * 2 + f.decls.len() * size_of::<IDecl>() + f.params.len() * size_of::<IParam>() + f.bases.len() * 4;
            heap += f.usings.len() * size_of::<IUsing>() + f.namespaces.len() * 4 + f.uses.len() * 4;
            heap += f.project.as_ref().map_or(0, |_| 256);
        }
        heap += self.projects.iter().map(|p| 128 + p.usings.len() * size_of::<IUsing>() + p.visible.len() * 4).sum::<usize>();
        Stats { files: self.files.len(), decls, strings: self.strs.len(), projects: self.projects.len(), heap }
    }
}

/// `Base` seguito dalle cartelle `a/b` come `Base.a.b`; i caratteri non validi diventano `_`.
fn join_folders(base: &str, folders: &str) -> String {
    let mut out = base.to_string();
    for part in folders.split('/').filter(|p| !p.is_empty()) {
        if !out.is_empty() {
            out.push('.');
        }
        out.extend(part.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }));
    }
    out
}
