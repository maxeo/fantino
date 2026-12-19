//! Comandi di navigazione sull'indice: dichiarazione (REQ-560), con il testo delle schede non salvate (REQ-515).
use super::build::Cancel;
use super::ctx::Ctx;
use super::eval::Hit;
use super::file::{self, Lang, State};
use super::index::Index;
use super::lookup::{D, Found, R_MANY, Resolver, Ty};
use super::resolve::At;
use super::result::{Lookup, Target, Texts, offset, target};
use super::syntax::{Kind, m};
use std::borrow::Cow;
use std::collections::HashMap;

/// Testo delle schede aperte con modifiche non salvate, per percorso relativo alla root (REQ-515).
pub type Unsaved = HashMap<String, String>;

pub(crate) const NOT_CODE: &str = "La navigazione vale solo per il codice C# e Razor";
/// Esito di una richiesta fermata: lo stesso testo dell'app, che l'interfaccia non mostra (REQ-570).
pub(crate) const CANCELLED: &str = "Richiesta annullata";
/// Parole chiave contestuali di C#: sono nomi solo dove qualcosa le dichiara (REQ-523).
const CONTEXTUAL: &[&str] = &[
    "add", "allows", "alias", "and", "args", "ascending", "async", "await", "by", "descending", "dynamic", "equals",
    "extension", "field", "file", "from", "get", "global", "group", "init", "into", "join", "let", "managed", "nameof",
    "nint", "not", "notnull", "nuint", "on", "or", "orderby", "partial", "record", "remove", "required", "scoped",
    "select", "set", "unmanaged", "value", "var", "when", "where", "with", "yield",
];

impl Index {
    /// Stato del file su disco con la regola dell'indice (REQ-535): un file escluso per dimensione o codifica resta
    /// escluso anche quando il suo testo arriva da una scheda.
    pub(crate) fn disk_state(&self, path: &str) -> State {
        match self.file(path) {
            Some(i) => self.files[i as usize].state,
            None => std::fs::read(self.root.join(path)).map_or(State::Ok, |b| file::decode(&b).err().unwrap_or(State::Ok)),
        }
    }

    /// Indice con i file non salvati al posto di quelli su disco; senza differenze è l'indice stesso.
    pub(crate) fn view<'a>(&'a self, unsaved: &Unsaved, current: &str) -> Cow<'a, Index> {
        self.view_until(unsaved, current, &|| false).expect("senza annullamento la vista si prepara")
    }

    /// Come `view`; `None` se `cancel` diventa vero mentre si leggono i file non salvati (REQ-570).
    pub(crate) fn view_until<'a>(&'a self, unsaved: &Unsaved, current: &str, cancel: Cancel) -> Option<Cow<'a, Index>> {
        let navigable = |p: &str| matches!(Lang::of(p), Some(Lang::Cs | Lang::Razor | Lang::Cshtml));
        let mut need: Vec<(String, Result<String, State>)> = vec![];
        for (p, t) in unsaved.iter().filter(|(p, _)| navigable(p)) {
            let state = self.disk_state(p);
            let same = self.file(p).is_some_and(|i| {
                let f = &self.files[i as usize];
                f.state == state && (state != State::Ok || f.hash == file::text_hash(t))
            });
            if !same {
                need.push((p.clone(), if state == State::Ok { Ok(file::lf(t.clone())) } else { Err(state) }));
            }
        }
        if navigable(current) && self.file(current).is_none() && !unsaved.contains_key(current) {
            if let Some(t) = std::fs::read(self.root.join(current)).ok().and_then(|b| file::decode(&b).ok()) {
                need.push((current.to_string(), Ok(t)));
            }
        }
        if need.is_empty() {
            return Some(Cow::Borrowed(self));
        }
        let mut v = self.clone();
        for (p, t) in need {
            let lang = Lang::of(&p).unwrap_or(Lang::Cs);
            match t {
                Ok(t) => v.insert(&p, (t.len() as u64, 0, file::text_hash(&t)), lang, State::Ok, file::parse_until(&p, lang, &t, cancel)?),
                Err(state) => v.insert(&p, (0, 0, 0), lang, state, file::Parsed::default()),
            }
        }
        if cancel() {
            return None;
        }
        v.link();
        Some(Cow::Owned(v))
    }

    /// Dichiarazione del nome in riga e colonna (da 1, colonna in unità UTF-16) del file `path` (REQ-511, REQ-560).
    /// Se il nome è già una dichiarazione restituisce `Lookup::Declaration`, da cui partono gli utilizzi.
    pub fn declaration(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved) -> Lookup {
        let view = self.view(unsaved, path);
        view.with_file(path, line, column, unsaved, |cx, texts, off| cx.lookup(texts, off))
    }

    /// Prepara il contesto del file e chiama `f` con il byte della posizione.
    pub(crate) fn with_file<R>(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved, f: impl FnOnce(&Ctx, &Texts, u32) -> R) -> R
    where
        R: From<Lookup>,
    {
        self.with_file_until(path, line, column, unsaved, &|| false, f)
    }

    /// Come `with_file`; se `cancel` diventa vero mentre si legge il file l'esito è `CANCELLED` (REQ-570).
    pub(crate) fn with_file_until<R>(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved, cancel: Cancel, f: impl FnOnce(&Ctx, &Texts, u32) -> R) -> R
    where
        R: From<Lookup>,
    {
        let Some(lang) = Lang::of(path).filter(|l| matches!(l, Lang::Cs | Lang::Razor | Lang::Cshtml)) else { return Lookup::none(NOT_CODE).into() };
        let Some(fi) = self.file(path) else { return Lookup::none(NOT_CODE).into() };
        match self.files[fi as usize].state {
            State::TooBig => return Lookup::none("File troppo grande per la navigazione").into(),
            State::Unreadable => return Lookup::none("File non leggibile per la navigazione").into(),
            State::Ok => {}
        }
        let texts = Texts::new(self, unsaved);
        let Some(text) = texts.get(path) else { return Lookup::none("File non leggibile per la navigazione").into() };
        let Some(off) = offset(&text, line, column) else { return Lookup::none(NOT_CODE).into() };
        let Some((syntax, info)) = file::syntax_until(path, lang, &text, cancel) else { return Lookup::none(CANCELLED).into() };
        let r = Resolver::new(self);
        let Some(cx) = Ctx::new(&r, fi, &text, &syntax, info.as_ref(), Some(cancel)).filter(|_| !cancel()) else { return Lookup::none(CANCELLED).into() };
        f(&cx, &texts, off as u32)
    }
}

impl Ctx<'_, '_> {
    /// Cosa c'è nel byte `off`: (esito, nome, inizio del nome).
    pub(crate) fn what(&self, off: u32) -> Option<(At, String, u32)> {
        if let Some(x) = self.at_razor(off) {
            return Some(x);
        }
        if let Some(x) = self.constructor_keyword(off) {
            return Some(x);
        }
        let i = self.token_at(off as usize)?;
        let t = self.s.toks[i];
        Some((self.at(i), t.t.to_string(), t.s))
    }

    /// `new(...)` senza tipo: il costruttore del tipo scritto a sinistra; `: this(...)` e `: base(...)`: il
    /// costruttore del tipo o della classe madre (REQ-556).
    fn constructor_keyword(&self, off: u32) -> Option<(At, String, u32)> {
        let i = self.token_near(off, |t| (t.is("new") || t.is("this") || t.is("base")) && t.s <= off && off < t.e)?;
        let t = self.s.toks[i];
        if !self.is(i + 1, "(") || !t.is("new") && (i == 0 || !self.is(i - 1, ":")) {
            return None;
        }
        let found = if t.is("new") {
            match self.target_type(i, &self.scope_at(i)).unwrap_or_default().as_slice() {
                [Ty::Types(v, c)] => Found { cands: v.clone(), certain: *c, reason: (!*c).then(|| R_MANY.to_string()) },
                _ => return Some((At::Hit(Hit::None("Tipo di new() non riconosciuto".into())), t.t.to_string(), t.s)),
            }
        } else {
            let owner = *self.scope_at(i).chain.first()?;
            if t.is("this") {
                Found::certain(self.r.parts(owner))
            } else {
                let (v, c) = self.r.base_types(owner).into_iter().next()?;
                let sure = c && self.r.one_symbol(&v);
                Found { cands: v, certain: sure, reason: (!sure).then(|| R_MANY.to_string()) }
            }
        };
        Some((At::Hit(self.constructor(Hit::Decls(found), Some(i + 1))), t.t.to_string(), t.s))
    }

    pub(crate) fn lookup(&self, texts: &Texts, off: u32) -> Lookup {
        let Some((at, name, _)) = self.what(off) else { return Lookup::none(NOT_CODE) };
        let found = self.to_lookup(texts, at, &name).checked(|| self.absent_message(&name));
        // Una parola chiave contestuale senza dichiarazione è usata come parola chiave, quindi non è un nome (REQ-523).
        match &found {
            Lookup::None { message } if CONTEXTUAL.contains(&name.as_str()) && message.starts_with("Nessuna dichiarazione di ") => Lookup::none(NOT_CODE),
            _ => found,
        }
    }

    pub(crate) fn local_target(&self, texts: &Texts, tok: u32, certain: bool) -> Target {
        let r = self.r;
        let l = self.local_of(tok);
        let kind = l.map_or(Kind::Local, |l| l.kind);
        let t = self.s.toks[tok as usize];
        let path = &r.idx.files[self.file as usize].path;
        let container = self.scope_at(tok as usize).member.map(|m| r.name(m).to_string()).unwrap_or_default();
        target(texts, path, t.s, t.t.len(), kind, certain, None, r.project_name(self.file), container)
    }

    pub(crate) fn targets(&self, texts: &Texts, cands: &[D], certain: bool, reason: Option<String>) -> Vec<Target> {
        let mut v: Vec<Target> = cands.iter().map(|&d| self.r.target_of(texts, d, certain, reason.clone())).collect();
        self.r.sort_targets(self.file, &mut v, &self.r.part_keys(cands));
        v
    }

    pub(crate) fn to_lookup(&self, texts: &Texts, at: At, name: &str) -> Lookup {
        let r = self.r;
        match at {
            At::Decl(d) => Lookup::Declaration { name: name.to_string(), target: r.target_of(texts, d, true, None) },
            At::LocalDecl(tok) => Lookup::Declaration { name: name.to_string(), target: self.local_target(texts, tok, true) },
            At::Hit(Hit::Local(tok)) => Lookup::Found { name: name.to_string(), certain: true, reason: None, targets: vec![self.local_target(texts, tok, true)] },
            At::Hit(Hit::LocalArgs(tok)) => {
                let reason = Some(super::lookup::R_ARGS.to_string());
                Lookup::Found { name: name.to_string(), certain: false, reason, targets: vec![self.local_target(texts, tok, false)] }
            }
            At::Hit(Hit::Decls(f)) if !f.cands.is_empty() => {
                let targets = self.targets(texts, &f.cands, f.certain, f.reason.clone());
                Lookup::Found { name: name.to_string(), certain: f.certain, reason: f.reason, targets }
            }
            At::Hit(Hit::Decls(_)) => Lookup::none(self.absent_message(name)),
            At::Hit(Hit::None(msg)) if msg == Hit::absent(name).message() => Lookup::none(self.absent_message(name)),
            At::Hit(Hit::None(msg)) => Lookup::none(msg),
            At::Params(list, certain) => {
                let reason = (!certain).then(|| super::lookup::R_OVERLOAD.to_string());
                let mut targets: Vec<Target> = list
                    .iter()
                    .map(|&(d, k)| {
                        let x = r.decl(d);
                        let p = &r.idx.files[d.0 as usize].params[x.params as usize + k as usize];
                        target(texts, &r.idx.files[d.0 as usize].path, p.pos, r.s(p.name).len(), Kind::Parameter, certain, reason.clone(), r.project_name(d.0), r.name(d).to_string())
                    })
                    .collect();
                r.sort_targets(self.file, &mut targets, &[]);
                Lookup::Found { name: name.to_string(), certain, reason, targets }
            }
        }
    }

    /// Messaggio per un nome senza dichiarazione (REQ-562), con il cenno ai generatori nei tipi `partial`. La classe di
    /// un file Razor è `partial` senza che sia scritto: conta solo se ha un'altra parte, per esempio il `.razor.cs`.
    fn absent_message(&self, name: &str) -> String {
        let base = Hit::absent(name).message();
        let partial = self.s.decls.iter().enumerate().any(|(i, d)| {
            d.kind.is_type() && d.mods & m::PARTIAL != 0 && (i != 0 || self.razor.is_none() || self.r.parts((self.file, 0)).len() > 1)
        });
        if partial { format!("{base} o essere generato durante la compilazione") } else { base }
    }
}

impl Hit {
    pub(crate) fn message(&self) -> String {
        match self {
            Hit::None(m) => m.clone(),
            _ => String::new(),
        }
    }
}
