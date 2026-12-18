//! Utilizzi di un simbolo (REQ-567 - REQ-570): si parte dai file che usano il nome (hash dei nomi usati
//! nell'indice) e ogni uso si risolve come Ctrl+clic; l'uso è certo, possibile o di un altro simbolo.
use super::api::{CANCELLED, NOT_CODE, Unsaved};
use super::build::Cancel;
use super::ctx::Ctx;
use super::eval::Hit;
use super::file::{self, Lang, State};
use super::index::Index;
use super::intern::hash;
use super::lex::K;
use super::lookup::{D, Resolver};
use super::resolve::At;
use super::result::{Lookup, Target, Texts, target};
use super::syntax::{Kind, NONE};
use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Esito della ricerca degli utilizzi.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usages {
    pub name: String,
    /// Prima i certi, poi i possibili; ognuno dei due per progetto .NET, percorso e riga (REQ-569).
    pub targets: Vec<Target>,
    pub certain: usize,
    pub possible: usize,
    /// Falso se la ricerca è stata fermata (REQ-570).
    pub complete: bool,
}

impl Usages {
    /// Titolo della tabella o messaggio della barra di stato (REQ-569).
    pub fn title(&self) -> String {
        match (self.certain, self.possible) {
            (0, 0) => format!("Nessun utilizzo di {} nel progetto", self.name),
            (n, 0) => format!("Utilizzi di {}: {n}", self.name),
            (n, m) => format!("Utilizzi di {}: {n} + {m} possibili", self.name),
        }
    }
}

/// Punto di partenza: utilizzi già trovati e mandati (variabile locale), dichiarazioni da cercare, oppure un esito da
/// mostrare.
enum Start {
    Done(Usages),
    Search(Vec<D>),
    Fail(Lookup),
}

impl From<Lookup> for Start {
    fn from(l: Lookup) -> Self {
        Start::Fail(l)
    }
}

impl Index {
    /// Utilizzi del simbolo in riga e colonna (REQ-567). Su un uso si cerca prima la dichiarazione: se non è certa
    /// si restituisce `Err` con le dichiarazioni possibili, e la ricerca riparte da quella scelta.
    /// `found` riceve un elenco vuoto quando la ricerca comincia, poi le righe man mano, file per file (REQ-570).
    /// `cancel` ferma la ricerca: si controlla nella lettura di ogni file, ogni `STOP_EVERY` token, dopo il suo
    /// contesto, nella raccolta delle occorrenze e ogni `CHECK` occorrenze; fermata durante la lettura del file di
    /// partenza, la ricerca dà `CANCELLED`.
    pub fn usages(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved, cancel: Cancel, found: &(dyn Fn(&[Target]) + Sync)) -> Result<Usages, Lookup> {
        // Il testo non salvato di un file grande si rilegge qui: anche questa lettura si ferma con `cancel`.
        let Some(view) = self.view_until(unsaved, path, cancel) else { return Err(Lookup::none(CANCELLED)) };
        let start = view.with_file_until(path, line, column, unsaved, cancel, |cx, texts, off| cx.start(texts, off, cancel, found));
        let sym = match start {
            Start::Done(u) => return Ok(u),
            Start::Fail(l) => return Err(l),
            Start::Search(sym) => sym,
        };
        Ok(view.search(&sym, unsaved, cancel, found))
    }

    fn search(&self, sym: &[D], unsaved: &Unsaved, cancel: Cancel, found: &(dyn Fn(&[Target]) + Sync)) -> Usages {
        let r = Resolver::new(self);
        let x = r.decl(sym[0]);
        // Il nome della dichiarazione, non quello scritto nel punto di partenza: da `[Obsoleto]` si cerca anche
        // `ObsoletoAttribute` (REQ-547).
        let name = r.name(sym[0]).to_string();
        let mut names = vec![name.clone()];
        // Un attributo si usa anche senza il suffisso (REQ-547).
        if x.kind.is_type() && let Some(short) = name.strip_suffix("Attribute").filter(|s| !s.is_empty()) {
            names.push(short.to_string());
        }
        let hashes: Vec<u32> = names.iter().map(|n| hash(n)).collect();
        let files: Vec<u32> = (0..self.files.len() as u32)
            .filter(|&f| {
                let fl = &self.files[f as usize];
                fl.state == State::Ok && matches!(fl.lang, Lang::Cs | Lang::Razor | Lang::Cshtml) && hashes.iter().any(|h| fl.uses.binary_search(h).is_ok())
            })
            .collect();
        found(&[]);
        let next = AtomicUsize::new(0);
        let out = Mutex::new(vec![]);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8).min(files.len().div_ceil(4)).max(1);
        std::thread::scope(|sc| {
            for _ in 0..threads {
                sc.spawn(|| {
                    let r = Resolver::new(self);
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= files.len() || cancel() {
                            break;
                        }
                        let v = self.in_file(&r, files[i], sym, &names, unsaved, cancel);
                        if !v.is_empty() {
                            found(&v);
                            out.lock().unwrap().extend(v);
                        }
                    }
                });
            }
        });
        let mut targets = out.into_inner().unwrap();
        let complete = !cancel();
        targets.sort_by(|a, b| (!a.certain, &a.project, &a.path, a.line, a.column).cmp(&(!b.certain, &b.project, &b.path, b.line, b.column)));
        let certain = targets.iter().filter(|t| t.certain).count();
        Usages { name, possible: targets.len() - certain, certain, targets, complete }
    }

    /// Utilizzi in un file: ogni token o tag con il nome si risolve come Ctrl+clic. L'annullamento si controlla
    /// anche qui, ogni `CHECK` occorrenze, perché un file può contenere il nome migliaia di volte.
    fn in_file(&self, r: &Resolver, fi: u32, sym: &[D], names: &[String], unsaved: &Unsaved, cancel: Cancel) -> Vec<Target> {
        let f = &self.files[fi as usize];
        let texts = Texts::new(self, unsaved);
        let Some(text) = texts.get(&f.path) else { return vec![] };
        let Some((syntax, info)) = file::syntax_until(&f.path, f.lang, &text, cancel) else { return vec![] };
        let Some(cx) = Ctx::new(r, fi, &text, &syntax, info.as_ref(), Some(cancel)).filter(|_| !cancel()) else { return vec![] };
        let is = |s: &str| names.iter().any(|n| n == s);
        let mut offs: Vec<u32> = vec![];
        for (k, t) in syntax.toks.iter().enumerate() {
            if k % SCAN == SCAN - 1 && cancel() {
                return vec![];
            }
            if t.k == K::Ident && !t.synth() && is(t.t.trim_start_matches('@')) {
                offs.push(t.s);
            }
        }
        if let Some(info) = &info {
            for tag in &info.tags {
                let last = tag.name.rsplit('.').next().unwrap_or("");
                if is(last) {
                    let shift = (tag.name.len() - last.len()) as u32;
                    offs.extend([tag.pos, tag.close].into_iter().filter(|&p| p != NONE).map(|p| p + shift));
                }
                offs.extend(tag.attrs.iter().filter(|a| is(&a.name)).map(|a| a.pos));
            }
        }
        offs.sort_unstable();
        offs.dedup();
        let mut out = vec![];
        for (k, off) in offs.into_iter().enumerate() {
            if k % CHECK == CHECK - 1 && cancel() {
                break;
            }
            let Some((At::Hit(Hit::Decls(found)), name, start)) = cx.what(off) else { continue };
            let Some(&hit) = found.cands.iter().find(|&&c| belongs(r, c, sym)) else { continue };
            let reason = (!found.certain).then(|| found.reason.clone()).flatten();
            let container = cx.container_at(start);
            let kind = r.decl(hit).kind;
            out.push(target(&texts, &f.path, start, name.len(), kind, found.certain, reason, r.project_name(fi), container));
        }
        out
    }
}

/// Ogni quante occorrenze di un file si controlla l'annullamento e, per una variabile locale, si mandano le righe
/// trovate (REQ-570).
const CHECK: usize = 64;
/// Ogni quanti token si controlla l'annullamento mentre si cercano le occorrenze.
const SCAN: usize = 65_536;

/// Vero se il risultato `c` è il simbolo: una sua parte o, per un tipo, un suo costruttore (REQ-568).
fn belongs(r: &Resolver, c: D, sym: &[D]) -> bool {
    if sym.contains(&c) {
        return true;
    }
    let x = r.decl(c);
    x.kind == Kind::Constructor && r.decl(sym[0]).kind.is_type() && sym.contains(&(c.0, x.parent))
}

impl Ctx<'_, '_> {
    /// Simbolo da cui partono gli utilizzi; per una variabile locale gli utilizzi sono già qui, nel file.
    fn start(&self, texts: &Texts, off: u32, cancel: Cancel, found: &(dyn Fn(&[Target]) + Sync)) -> Start {
        let r = self.r;
        let Some((at, name, _)) = self.what(off) else { return Start::Fail(Lookup::none(NOT_CODE)) };
        match at {
            At::Decl(d) => Start::Search(r.symbol(d)),
            At::LocalDecl(tok) | At::Hit(Hit::Local(tok)) => Start::Done(self.local_usages(texts, tok, &name, cancel, found)),
            At::Hit(Hit::Decls(f)) if f.certain && !f.cands.is_empty() => {
                let sym = r.symbol(f.cands[0]);
                if f.cands.iter().all(|c| sym.contains(c)) { Start::Search(sym) } else { Start::Fail(self.to_lookup(texts, At::Hit(Hit::Decls(f)), &name)) }
            }
            at => Start::Fail(self.to_lookup(texts, at, &name)),
        }
    }

    /// Utilizzi di una variabile locale o di un parametro: solo nel file, sempre certi (REQ-563). Le righe vanno a
    /// `found` man mano, come per gli altri simboli.
    fn local_usages(&self, texts: &Texts, tok: u32, name: &str, cancel: Cancel, found: &(dyn Fn(&[Target]) + Sync)) -> Usages {
        found(&[]);
        let mut targets = vec![];
        let mut sent = 0;
        let mut seen = 0;
        let mut complete = true;
        for (i, t) in self.s.toks.iter().enumerate() {
            if i % SCAN == SCAN - 1 && cancel() {
                complete = false;
                break;
            }
            if t.k != K::Ident || t.synth() || t.t.trim_start_matches('@') != name.trim_start_matches('@') || i as u32 == tok {
                continue;
            }
            seen += 1;
            if seen % CHECK == 0 {
                if sent < targets.len() {
                    found(&targets[sent..]);
                    sent = targets.len();
                }
                if cancel() {
                    complete = false;
                    break;
                }
            }
            if let Some((At::Hit(Hit::Local(l)), n, start)) = self.what(t.s)
                && l == tok
            {
                let path = &self.r.idx.files[self.file as usize].path;
                let kind = self.local_of(tok).map_or(Kind::Local, |x| x.kind);
                targets.push(target(texts, path, start, n.len(), kind, true, None, self.r.project_name(self.file), self.container_at(start)));
            }
        }
        if sent < targets.len() {
            found(&targets[sent..]);
        }
        Usages { name: name.to_string(), certain: targets.len(), possible: 0, targets, complete }
    }

    /// Membro o tipo che contiene il byte `off`, in grigio nella tabella (REQ-564).
    pub(crate) fn container_at(&self, off: u32) -> String {
        let r = self.r;
        let i = self.token_at(off as usize).unwrap_or_else(|| self.s.toks.partition_point(|t| t.s < off).saturating_sub(1));
        let s = self.scope_at(i);
        s.member.or(s.chain.first().copied()).map(|d| r.name(d).to_string()).unwrap_or_default()
    }
}

impl Resolver<'_> {
    /// Dichiarazioni di un simbolo: tutte le parti di un tipo o di un metodo `partial` (REQ-549, REQ-568).
    pub fn symbol(&self, d: D) -> Vec<D> {
        self.parts(d)
    }

    /// Vero se i candidati sono un solo simbolo, anche con più parti (REQ-559).
    pub fn one_symbol(&self, v: &[D]) -> bool {
        v.first().is_some_and(|&a| v.len() == 1 || v.iter().all(|x| self.parts(a).contains(x)))
    }
}
