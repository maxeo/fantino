//! Salvataggio dell'indice nella cartella dei dati di Fantino (REQ-527, REQ-533, REQ-534). Il formato è binario e
//! compatto, con versione e somma di controllo in fondo: un file scritto a metà o di un'altra versione non si legge e
//! l'indice si ricostruisce. Si scrive su un file temporaneo e poi lo si rinomina, così non resta mai a metà.
use super::file::{Lang, State};
use super::index::{IDecl, IFile, IParam, IUsing, Index};
use super::project::ProjectFile;
use super::syntax::{Kind, NONE, UsingKind};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAGIC: &[u8; 8] = b"FNTNAV\0\x01";
/// Cambia a ogni modifica del formato o delle regole di lettura: un indice di un'altra versione si ricostruisce.
const VERSION: u32 = 5;
const NAME: &str = "indice.bin";

/// Perché un indice salvato non si è letto (REQ-533).
#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    Missing,
    /// Rovinato, scritto a metà o di un'altra versione: va ricostruito, con «Indice ricostruito».
    Invalid,
}

/// Cartella dell'indice di un progetto dentro la cartella dei dati: una per progetto aperto (REQ-527, REQ-534).
pub fn store_dir(data_dir: &Path, root: &Path) -> PathBuf {
    data_dir.join("indici").join(format!("{:016x}", root_key(root)))
}

fn root_key(root: &Path) -> u64 {
    let s = root.to_string_lossy();
    let s = if cfg!(windows) { s.to_lowercase().replace('\\', "/") } else { s.into_owned() };
    super::file::content_hash(s.trim_end_matches('/').as_bytes())
}

/// Cancella gli indici dei progetti non più tra i recenti (REQ-527, REQ-482). Restituisce quanti ne ha tolti.
pub fn prune(data_dir: &Path, keep: &[PathBuf]) -> usize {
    let keep: Vec<String> = keep.iter().map(|r| format!("{:016x}", root_key(r))).collect();
    let Ok(dir) = std::fs::read_dir(data_dir.join("indici")) else { return 0 };
    let mut n = 0;
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !keep.contains(&name) && e.path().is_dir() && std::fs::remove_dir_all(e.path()).is_ok() {
            n += 1;
        }
    }
    n
}

struct W(Vec<u8>);

impl W {
    fn u(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.0.push(b);
                return;
            }
            self.0.push(b | 0x80);
        }
    }
    fn s(&mut self, s: &str) {
        self.u(s.len() as u64);
        self.0.extend_from_slice(s.as_bytes());
    }
    /// `NONE` diventa 0 e gli altri valori n + 1, così occupano un byte.
    fn opt(&mut self, v: u32) {
        self.u(if v == NONE { 0 } else { v as u64 + 1 });
    }
}

struct R<'a>(&'a [u8], usize);

impl R<'_> {
    fn u(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *self.0.get(self.1)?;
            self.1 += 1;
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    fn u32(&mut self) -> Option<u32> {
        u32::try_from(self.u()?).ok()
    }
    fn s(&mut self) -> Option<&str> {
        let n = self.u()? as usize;
        let b = self.0.get(self.1..self.1.checked_add(n)?)?;
        self.1 += n;
        std::str::from_utf8(b).ok()
    }
    fn opt(&mut self) -> Option<u32> {
        Some(match self.u()? {
            0 => NONE,
            v => u32::try_from(v - 1).ok()?,
        })
    }
}

fn now_nanos() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64)
}

impl Index {
    /// Salva l'indice in `dir`. Un errore vuol dire che l'indice resta solo in memoria (REQ-533).
    pub fn save(&mut self, dir: &Path) -> io::Result<()> {
        self.saved_at = now_nanos();
        let mut w = W(Vec::with_capacity(1 << 20));
        w.0.extend_from_slice(MAGIC);
        w.u(VERSION as u64);
        w.s(&self.root.to_string_lossy());
        w.u(self.saved_at);
        w.u(self.strs.len() as u64);
        for s in self.strs.strings() {
            w.s(s);
        }
        w.u(self.files.len() as u64);
        for f in &self.files {
            write_file(&mut w, f);
        }
        let sum = super::file::content_hash(&w.0);
        w.0.extend_from_slice(&sum.to_le_bytes());
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{NAME}.{}.tmp", std::process::id()));
        std::fs::write(&tmp, &w.0)?;
        std::fs::rename(&tmp, dir.join(NAME)).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    /// Legge l'indice salvato per `root`; un indice rovinato si cancella (REQ-533).
    pub fn load(dir: &Path, root: &Path) -> Result<Index, LoadError> {
        let path = dir.join(NAME);
        let bytes = std::fs::read(&path).map_err(|_| LoadError::Missing)?;
        match read(&bytes, root) {
            Some(mut idx) => {
                idx.link();
                Ok(idx)
            }
            None => {
                let _ = std::fs::remove_file(&path);
                Err(LoadError::Invalid)
            }
        }
    }
}

fn write_file(w: &mut W, f: &IFile) {
    w.s(&f.path);
    w.u(f.size);
    w.u(f.mtime);
    w.u(f.hash);
    w.u(f.lang as u64);
    w.u(f.state as u64);
    w.u(f.decls.len() as u64);
    for d in f.decls.iter() {
        w.u(d.kind as u64);
        for v in [d.name, d.ns, d.ty, d.pos, d.end, d.cond, d.mods, d.params] {
            w.u(v as u64);
        }
        w.opt(d.parent);
        w.u(d.nparams as u64);
        w.u(d.nbases as u64);
        w.u(d.arity as u64);
        w.u(d.bases as u64);
    }
    w.u(f.params.len() as u64);
    for p in f.params.iter() {
        for v in [p.name, p.ty, p.pos, p.flags as u32] {
            w.u(v as u64);
        }
    }
    w.u(f.bases.len() as u64);
    f.bases.iter().for_each(|&b| w.u(b as u64));
    w.u(f.usings.len() as u64);
    for u in f.usings.iter() {
        w.u(u.kind as u64);
        w.u(u.global as u64);
        w.u(u.alias as u64);
        w.u(u.target as u64);
    }
    w.u(f.namespaces.len() as u64);
    f.namespaces.iter().for_each(|&n| w.u(n as u64));
    // Hash ordinati: si salvano le differenze, più corte.
    w.u(f.uses.len() as u64);
    let mut prev = 0u32;
    for &h in f.uses.iter() {
        w.u((h - prev) as u64);
        prev = h;
    }
    w.u(f.razor_ns as u64);
    match &f.project {
        None => w.u(0),
        Some(p) => {
            w.u(1);
            w.s(p.root_ns.as_deref().unwrap_or("\0"));
            w.s(p.assembly.as_deref().unwrap_or("\0"));
            w.u(p.implicit as u64);
            w.s(&p.sdk);
            w.u(p.refs.len() as u64);
            p.refs.iter().for_each(|r| w.s(r));
            w.u(p.usings.len() as u64);
            for (t, a, st) in &p.usings {
                w.s(t);
                w.s(a);
                w.u(*st as u64);
            }
        }
    }
}

fn read(bytes: &[u8], root: &Path) -> Option<Index> {
    let body = bytes.len().checked_sub(8)?;
    let sum = u64::from_le_bytes(bytes[body..].try_into().ok()?);
    if !bytes.starts_with(MAGIC) || super::file::content_hash(&bytes[..body]) != sum {
        return None;
    }
    let mut r = R(&bytes[..body], MAGIC.len());
    if r.u()? != VERSION as u64 || r.s()? != root.to_string_lossy() {
        return None;
    }
    let mut idx = Index::new(root);
    idx.saved_at = r.u()?;
    let n = r.u()? as usize;
    for i in 0..n {
        let s = r.s()?.to_string();
        if idx.strs.intern(&s) as usize != i {
            return None;
        }
    }
    let nfiles = r.u()? as usize;
    for i in 0..nfiles {
        let f = read_file(&mut r, idx.strs.len() as u32)?;
        idx.by_path.insert(f.path.clone(), i as u32);
        idx.files.push(f);
    }
    (r.1 == body).then_some(idx)
}

fn read_file(r: &mut R, nstr: u32) -> Option<IFile> {
    let sym = |v: u32| (v < nstr).then_some(v);
    let path: Box<str> = r.s()?.into();
    let (size, mtime, hash) = (r.u()?, r.u()?, r.u()?);
    let lang = Lang::from_u8(r.u()? as u8)?;
    let state = [State::Ok, State::TooBig, State::Unreadable].get(r.u()? as usize).copied()?;
    let mut decls = Vec::with_capacity(r.u()? as usize);
    for _ in 0..decls.capacity() {
        let kind = Kind::from_u8(r.u()? as u8)?;
        let (name, ns, ty) = (sym(r.u32()?)?, sym(r.u32()?)?, sym(r.u32()?)?);
        let (pos, end, cond, mods, params) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let parent = r.opt()?;
        let nparams = u16::try_from(r.u()?).ok()?;
        let nbases = u8::try_from(r.u()?).ok()?;
        let arity = u8::try_from(r.u()?).ok()?;
        let bases = r.u32()?;
        decls.push(IDecl { name, ns, ty, pos, parent, end, cond, mods, params, nparams, nbases, arity, bases, kind });
    }
    let mut params = Vec::with_capacity(r.u()? as usize);
    for _ in 0..params.capacity() {
        params.push(IParam { name: sym(r.u32()?)?, ty: sym(r.u32()?)?, pos: r.u32()?, flags: r.u()? as u8 });
    }
    let mut bases = Vec::with_capacity(r.u()? as usize);
    for _ in 0..bases.capacity() {
        bases.push(sym(r.u32()?)?);
    }
    let mut usings = Vec::with_capacity(r.u()? as usize);
    for _ in 0..usings.capacity() {
        let kind = [UsingKind::Namespace, UsingKind::Static, UsingKind::Alias].get(r.u()? as usize).copied()?;
        usings.push(IUsing { kind, global: r.u()? != 0, alias: sym(r.u32()?)?, target: sym(r.u32()?)? });
    }
    let mut namespaces = Vec::with_capacity(r.u()? as usize);
    for _ in 0..namespaces.capacity() {
        namespaces.push(sym(r.u32()?)?);
    }
    let mut uses = Vec::with_capacity(r.u()? as usize);
    let mut prev = 0u32;
    for _ in 0..uses.capacity() {
        prev = prev.checked_add(r.u32()?)?;
        uses.push(prev);
    }
    let razor_ns = sym(r.u32()?)?;
    let project = match r.u()? {
        0 => None,
        _ => {
            let opt = |s: &str| (s != "\0").then(|| s.to_string());
            let root_ns = opt(r.s()?);
            let assembly = opt(r.s()?);
            let implicit = r.u()? != 0;
            let sdk = r.s()?.to_string();
            let refs = (0..r.u()?).map(|_| r.s().map(String::from)).collect::<Option<Vec<_>>>()?;
            let mut usings = vec![];
            for _ in 0..r.u()? {
                usings.push((r.s()?.to_string(), r.s()?.to_string(), r.u()? != 0));
            }
            Some(Box::new(ProjectFile { root_ns, assembly, refs, usings, implicit, sdk }))
        }
    };
    // Controlli di coerenza: indici dentro i limiti.
    for d in &decls {
        if d.params as usize + d.nparams as usize > params.len() || d.bases as usize + d.nbases as usize > bases.len() {
            return None;
        }
        if d.parent != NONE && d.parent as usize >= decls.len() || d.end as usize > decls.len() {
            return None;
        }
    }
    Some(IFile {
        path,
        size,
        mtime,
        hash,
        lang,
        state,
        decls: decls.into(),
        params: params.into(),
        bases: bases.into(),
        usings: usings.into(),
        namespaces: namespaces.into(),
        uses: uses.into(),
        razor_ns,
        project,
        proj: NONE,
    })
}
