//! Risoluzione dei nomi semplici (REQ-537), del tipo delle espressioni prima di un punto (REQ-539), dei membri dopo
//! un punto, degli overload (REQ-540) e dei metodi di estensione (REQ-551).
use super::ctx::Ctx;
use super::lex::{K, is_predefined, matching};
use super::lookup::{D, Found, R_EXT, R_UNKNOWN, Scope, Ty};
use super::syntax::{Kind, NONE, UsingKind, m};
use super::typ::{generic_in_expr, parse_type, text};

/// Deduzione del tipo restituito dai metodi del progetto (scelta 2 dei requisiti, REQ-539).
pub(crate) const RETURN_TYPES: bool = true;

/// Esito della ricerca di un nome.
#[derive(Debug, Clone)]
pub(crate) enum Hit {
    Decls(Found),
    /// Variabile locale, parametro o parametro di tipo del file (REQ-563): token della dichiarazione.
    Local(u32),
    /// Funzione locale chiamata con un numero di argomenti che non accetta: risultato possibile (REQ-540).
    LocalArgs(u32),
    /// Nessuna dichiarazione: messaggio per la barra di stato (REQ-562).
    None(String),
}

impl Hit {
    pub fn absent(name: &str) -> Hit {
        Hit::None(format!("Nessuna dichiarazione di {name} nel progetto: può venire da .NET o da un pacchetto"))
    }
}

impl Ctx<'_, '_> {
    /// Una funzione locale dichiarata in `tok` accetta `n` argomenti (REQ-540), come `accepts` per i metodi.
    fn local_accepts(&self, tok: usize, n: usize) -> bool {
        let mut open = tok + 1;
        if self.is(open, "<") {
            let Some(end) = generic_in_expr(&self.s.toks, open) else { return true };
            open = end;
        }
        if !self.is(open, "(") {
            return true;
        }
        let ps = self.args(open);
        let has = |&(s, e): &(usize, usize), word: &str| self.s.toks[s..e].iter().any(|t| t.is(word));
        let required = ps.iter().filter(|p| !has(p, "=") && !has(p, "params")).count();
        let params = ps.last().is_some_and(|p| has(p, "params"));
        n >= required && (n <= ps.len() || params)
    }

    /// Nome semplice in `i` (REQ-537). `open` è la `(` di una chiamata.
    pub fn simple(&self, i: usize, name: &str, open: Option<usize>, scope: &Scope) -> Hit {
        if let Some(l) = self.local(i, name) {
            if l.kind == Kind::LocalFunction && open.is_some_and(|o| !self.local_accepts(l.tok as usize, self.args(o).len())) {
                return Hit::LocalArgs(l.tok);
            }
            return Hit::Local(l.tok);
        }
        let r = self.r;
        if let Some(tp) = r.type_param(name, scope) {
            return Hit::Decls(Found::certain(vec![tp]));
        }
        for &t in &scope.chain {
            let (found, certain) = r.members(&[t], name);
            let found: Vec<D> = found.into_iter().filter(|&d| !r.decl(d).kind.is_type()).collect();
            if !found.is_empty() {
                return Hit::Decls(self.conclude(found, certain, open, false));
            }
        }
        for &t in &scope.chain {
            let p: Vec<D> = r.parts(t).into_iter().flat_map(|p| r.children(p).collect::<Vec<_>>()).filter(|&c| r.decl(c).kind == Kind::Parameter && r.name(c) == name).collect();
            if !p.is_empty() {
                return Hit::Decls(Found::certain(p));
            }
        }
        let arity = self.generic_arity(i);
        let types = r.find_types(name, arity, scope);
        if !types.is_empty() {
            return Hit::Decls(types);
        }
        let statics = self.using_static(name, scope);
        if !statics.is_empty() {
            return Hit::Decls(self.conclude(statics, true, open, false));
        }
        Hit::absent(name)
    }

    /// Numero di parametri di tipo scritti dopo il nome in `i`.
    pub fn generic_arity(&self, i: usize) -> usize {
        if !self.is(i + 1, "<") {
            return 0;
        }
        let Some(e) = generic_in_expr(&self.s.toks, i + 1).or_else(|| super::typ::type_args(&self.s.toks, i + 1)) else { return 0 };
        let mut n = 1;
        let mut k = i + 2;
        while k < e - 1 {
            let t = &self.s.toks[k];
            if t.is("<") || t.is("(") || t.is("[") {
                k = super::typ::type_args(&self.s.toks, k).map_or_else(|| matching(&self.s.toks, k) + 1, |x| x);
                continue;
            }
            if t.is(",") {
                n += 1;
            }
            k += 1;
        }
        n
    }

    /// Membri dei tipi indicati da `using static` (REQ-537, passo 5).
    fn using_static(&self, name: &str, scope: &Scope) -> Vec<D> {
        let r = self.r;
        let mut out = vec![];
        for u in r.usings(scope.file).iter().filter(|u| u.kind == UsingKind::Static) {
            if let Ty::Types(v, _) = r.resolve_text(r.s(u.target), &Scope { file: scope.file, ..Default::default() }) {
                out.extend(r.members(&v, name).0);
            }
        }
        out
    }

    /// Tipi possibili del nome semplice in `i` usato come valore prima di un punto (REQ-539, REQ-557).
    fn value(&self, i: usize, name: &str, scope: &Scope) -> Vec<Ty> {
        match self.simple(i, name, None, scope) {
            Hit::Local(tok) | Hit::LocalArgs(tok) => self.uncertain(vec![self.local_type(tok)], !matches!(self.local_type(tok), Ty::Types(_, false))),
            Hit::Decls(f) => {
                let mut out: Vec<Ty> = f.cands.iter().map(|&d| self.member_type(d)).collect();
                if !f.certain {
                    out = out.into_iter().map(|t| if let Ty::Types(v, _) = t { Ty::Types(v, false) } else { t }).collect();
                }
                // Un membro con lo stesso nome di un tipo vale per entrambi (REQ-557).
                if f.cands.iter().all(|&d| !self.r.decl(d).kind.is_type()) {
                    let t = self.r.find_types(name, 0, scope);
                    if !t.is_empty() {
                        out.push(Ty::Types(t.cands, t.certain));
                    }
                }
                out.dedup();
                out
            }
            Hit::None(_) if self.r.relative_namespace(name, scope).is_some() => vec![Ty::Namespace(self.r.relative_namespace(name, scope).unwrap_or_default())],
            Hit::None(_) if name == "Model" && self.razor.is_some_and(|r| r.model.is_some()) => {
                vec![self.r.resolve_text(self.razor.and_then(|r| r.model.as_deref()).unwrap_or(""), scope)]
            }
            Hit::None(_) if name.starts_with(char::is_uppercase) && name != "Model" => vec![Ty::External(name.to_string())],
            Hit::None(_) => vec![Ty::Unknown],
        }
    }

    /// Inizio dell'espressione che termina prima del token `dot`.
    pub fn chain_start(&self, dot: usize) -> usize {
        let mut j = dot;
        loop {
            if j == 0 {
                return 0;
            }
            let p = j - 1;
            let t = &self.s.toks[p];
            let start = if t.is(")") || t.is("]") {
                let mut depth = 0i32;
                let mut k = p;
                loop {
                    let x = &self.s.toks[k];
                    if x.is(")") || x.is("]") {
                        depth += 1;
                    } else if x.is("(") || x.is("[") {
                        depth -= 1;
                    }
                    if depth == 0 || k == 0 {
                        break;
                    }
                    k -= 1;
                }
                // `f(...)`, `a[...]`, `new T(...)`: si continua con ciò che sta prima delle parentesi.
                if k > 0 && (self.ident(k - 1) || self.is(k - 1, ">") || self.is(k - 1, "]") || self.is(k - 1, ")") || self.is(k - 1, "!")) {
                    j = k;
                    continue;
                }
                k
            } else if t.is(">") {
                // Generico: si risale fino alla `<`.
                let mut depth = 0i32;
                let mut k = p;
                while k > 0 {
                    if self.is(k, ">") {
                        depth += 1;
                    } else if self.is(k, "<") {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    k -= 1;
                }
                j = k;
                continue;
            } else if t.is("!") && p > 0 && (self.ident(p - 1) || self.is(p - 1, ")") || self.is(p - 1, "]")) {
                j = p;
                continue;
            } else if t.ident() || t.is("this") || t.is("base") || t.k == K::Kw && is_predefined(t.t) || t.k == K::Str {
                p
            } else {
                return j;
            };
            if start > 0 && (self.is(start - 1, ".") || self.is(start - 1, "?.") || self.is(start - 1, "::")) {
                j = start - 1;
                continue;
            }
            if start > 0 && self.is(start - 1, "new") {
                return start - 1;
            }
            return start;
        }
    }

    /// Tipi possibili dell'espressione `[a, b)` (REQ-539).
    pub fn eval(&self, a: usize, b: usize, scope: &Scope) -> Vec<Ty> {
        let r = self.r;
        if a >= b {
            return vec![Ty::Unknown];
        }
        let t = self.s.toks[a];
        let mut k;
        let mut tys: Vec<Ty>;
        if t.is("new") {
            let Some(e) = parse_type(&self.s.toks, a + 1) else { return vec![Ty::Unknown] };
            tys = vec![r.resolve_text(&text(&self.s.toks, a + 1, e), scope)];
            k = e;
            while self.is(k, "(") || self.is(k, "{") || self.is(k, "[") {
                k = matching(&self.s.toks, k) + 1;
            }
        } else if t.is("(") {
            let c = matching(&self.s.toks, a);
            if c + 1 == b {
                return self.eval(a + 1, c, scope);
            }
            match parse_type(&self.s.toks, a + 1) {
                Some(e) if e == c => return vec![r.resolve_text(&text(&self.s.toks, a + 1, e), scope)],
                _ => return vec![Ty::Unknown],
            }
        } else if t.is("this") {
            tys = vec![scope.chain.first().map_or(Ty::Unknown, |&c| Ty::Types(vec![c], true))];
            k = a + 1;
        } else if t.is("base") {
            let bases = scope.chain.first().map(|&c| r.base_types(c)).unwrap_or_default();
            tys = bases.into_iter().take(1).map(|(v, c)| Ty::Types(v, c)).collect();
            if tys.is_empty() {
                tys = vec![Ty::Unknown];
            }
            k = a + 1;
        } else if t.k == K::Kw && is_predefined(t.t) || t.k == K::Str {
            tys = vec![Ty::External(t.t.to_string())];
            k = a + 1;
        } else if t.ident() {
            if self.is(a + 1, "(") {
                tys = self.called(self.simple(a, t.t, Some(a + 1), scope));
                k = matching(&self.s.toks, a + 1) + 1;
            } else if let Some(e) = self.is(a + 1, "<").then(|| generic_in_expr(&self.s.toks, a + 1)).flatten() {
                if self.is(e, "(") {
                    tys = self.called(self.simple(a, t.t, Some(e), scope));
                    k = matching(&self.s.toks, e) + 1;
                } else {
                    let f = r.find_types(t.t, self.generic_arity(a), scope);
                    tys = vec![if f.is_empty() { Ty::External(t.t.to_string()) } else { Ty::Types(f.cands, f.certain) }];
                    k = e;
                }
            } else {
                tys = self.value(a, t.t, scope);
                k = a + 1;
            }
        } else {
            return vec![Ty::Unknown];
        }
        while k < b {
            let t = self.s.toks[k];
            if (t.is(".") || t.is("?.") || t.is("::")) && self.ident(k + 1) {
                let n = k + 1;
                let name = self.s.toks[n].t;
                let (open, next) = if self.is(n + 1, "(") {
                    (Some(n + 1), matching(&self.s.toks, n + 1) + 1)
                } else if let Some(e) = self.is(n + 1, "<").then(|| generic_in_expr(&self.s.toks, n + 1)).flatten() {
                    if self.is(e, "(") { (Some(e), matching(&self.s.toks, e) + 1) } else { (None, e) }
                } else {
                    (None, n + 1)
                };
                // Tipi del progetto noti solo come indizio: se il membro non è lì, restano validi
                // per il passo dopo (`comp.Instance.X` con `comp` da `Render<T>()`).
                let hints: Vec<Ty> = tys.iter().filter(|t| matches!(t, Ty::Types(v, false) if r.members(v, name).0.is_empty())).cloned().collect();
                let hit = self.on_types(&tys, name, open, scope);
                tys = match hit {
                    Hit::Decls(f) => self.uncertain(f.cands.iter().map(|&d| self.member_type(d)).collect(), f.certain),
                    _ => match tys.first() {
                        Some(Ty::Namespace(ns)) if open.is_none() => {
                            let full = format!("{ns}.{name}");
                            vec![if r.is_namespace(&full) { Ty::Namespace(full) } else { Ty::External(name.to_string()) }]
                        }
                        Some(Ty::External(_) | Ty::Unknown) if self.is(n + 1, "<") => self.type_arg_hints(n, scope),
                        // Membro di un tipo esterno: anche il suo tipo è esterno, ma senza nome noto.
                        Some(Ty::External(_)) => vec![Ty::External(String::new())],
                        _ => vec![Ty::Unknown],
                    },
                };
                if !hints.is_empty() && tys.contains(&Ty::Unknown) {
                    tys.extend(hints);
                    tys.dedup();
                }
                k = next;
            } else if t.is("[") {
                let c = matching(&self.s.toks, k);
                let hit = self.on_types(&tys, "this", None, scope);
                tys = match hit {
                    Hit::Decls(f) => self.uncertain(f.cands.iter().map(|&d| self.member_type(d)).collect(), f.certain),
                    _ => vec![Ty::Unknown],
                };
                k = c + 1;
            } else if t.is("!") {
                k += 1;
            } else {
                return vec![Ty::Unknown];
            }
            if tys.is_empty() {
                tys = vec![Ty::Unknown];
            }
        }
        tys
    }

    /// Membro `name` dei tipi `tys`, dopo un punto (REQ-539, REQ-551, REQ-553, REQ-557).
    pub fn on_types(&self, tys: &[Ty], name: &str, open: Option<usize>, scope: &Scope) -> Hit {
        let r = self.r;
        let mut cands: Vec<D> = vec![];
        let mut certain = true;
        let mut unknown = false;
        let mut externals = vec![];
        let mut receivers: Vec<D> = vec![];
        for ty in tys {
            match ty {
                Ty::Types(v, c) => {
                    receivers.extend(v.iter().copied());
                    let (found, bc) = r.members(v, name);
                    if !found.is_empty() {
                        certain &= c & bc && r.one_symbol(v);
                        cands.extend(found);
                    } else {
                        externals.extend(r.external_bases(v));
                    }
                }
                Ty::Namespace(ns) => {
                    let f: Vec<D> = r.types_named(name, Some(0)).into_iter().filter(|&d| r.decl(d).parent == NONE && r.s(r.decl(d).ns) == ns).collect();
                    cands.extend(f);
                }
                Ty::External(n) if !n.is_empty() => externals.push(n.clone()),
                Ty::External(_) => {}
                Ty::Unknown => unknown = true,
            }
        }
        // Le parti ereditate da più livelli si filtrano come per i nomi semplici.
        if !cands.is_empty() {
            let mut f = self.conclude(cands, certain, open, false);
            if unknown {
                f.certain = false;
                f.reason = Some(R_UNKNOWN.into());
            }
            return Hit::Decls(f);
        }
        if unknown {
            // Tipo sconosciuto: tutti i membri con quel nome dei progetti visibili (REQ-539).
            let all: Vec<D> = r
                .idx
                .named(name)
                .iter()
                .map(|&(_, f, i)| (f, i))
                .filter(|&d| {
                    let x = r.decl(d);
                    x.parent != NONE && !matches!(x.kind, Kind::TypeParameter | Kind::Parameter) && r.is_visible(self.file, d)
                })
                .collect();
            let ext = all_ext(&all, r);
            let (all, _) = self.filter_call(all, open, ext);
            if !all.is_empty() {
                return Hit::Decls(Found::possible(all, R_UNKNOWN));
            }
        }
        // Metodi di estensione (REQ-551).
        let ext = self.extensions(name, scope, &receivers);
        if !ext.is_empty() {
            let exact = ext.iter().all(|&(_, ok)| ok) && ext.len() == 1;
            let list: Vec<D> = ext.into_iter().map(|(d, _)| d).collect();
            let (list, doubt) = self.filter_call(list, open, true);
            if exact && doubt.is_none() && list.len() == 1 {
                return Hit::Decls(Found::certain(list));
            }
            return Hit::Decls(Found::possible(list, R_EXT));
        }
        if let Some(e) = externals.first() {
            return Hit::None(format!("{name} appartiene a {e}, che non è nel progetto"));
        }
        Hit::absent(name)
    }


    /// Metodi di estensione con quel nome il cui namespace è visibile: (metodo, ricevente noto e coincidente).
    fn extensions(&self, name: &str, scope: &Scope, receivers: &[D]) -> Vec<(D, bool)> {
        let r = self.r;
        let usings = r.usings(scope.file);
        let mut out = vec![];
        for &(_, f, i) in r.idx.named(name) {
            let d = (f, i);
            let x = r.decl(d);
            if x.mods & m::EXTENSION == 0 && !r.parent(d).is_some_and(|p| r.decl(p).kind == Kind::Extension) || !r.is_visible(self.file, d) {
                continue;
            }
            let ns = r.s(x.ns);
            let visible_ns = scope.ns == ns || scope.ns.starts_with(&format!("{ns}.")) || ns.is_empty() || usings.iter().any(|u| u.kind == UsingKind::Namespace && r.s(u.target) == ns);
            if !visible_ns {
                continue;
            }
            // Tipo del ricevente: primo parametro o tipo del blocco `extension`.
            let recv = if x.mods & m::EXTENSION != 0 && x.nparams > 0 {
                r.s(r.idx.files[f as usize].params[x.params as usize].ty).to_string()
            } else {
                r.parent(d).map(|p| r.s(r.decl(p).ty).to_string()).unwrap_or_default()
            };
            let ok = match r.resolve_text(&recv, &r.scope_of(d)) {
                Ty::Types(v, true) => receivers.iter().any(|&t| self.derives(t, &v)),
                _ => false,
            };
            out.push((d, ok));
        }
        out
    }

    /// Vero se il tipo `t` è uno di `targets` o eredita da uno di essi.
    pub fn derives(&self, t: D, targets: &[D]) -> bool {
        let r = self.r;
        let mut level = r.parts(t);
        for _ in 0..12 {
            if level.iter().any(|x| targets.iter().any(|y| r.parts(*y).contains(x))) {
                return true;
            }
            level = level.iter().flat_map(|&x| r.base_types(x)).flat_map(|(v, _)| v).flat_map(|b| r.parts(b)).collect();
            if level.is_empty() {
                return false;
            }
        }
        false
    }
}

fn all_ext(all: &[D], r: &super::lookup::Resolver) -> bool {
    !all.is_empty() && all.iter().all(|&d| r.decl(d).mods & m::EXTENSION != 0)
}
