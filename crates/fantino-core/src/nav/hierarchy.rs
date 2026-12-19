//! Tipi da cui eredita e derivate, per i tipi e per i membri (REQ-571 - REQ-573). I tipi da cui eredita si
//! risolvono come in REQ-550; le derivate si cercano tra i tipi che scrivono il nome tra le basi.
use super::api::{CANCELLED, NOT_CODE, Unsaved};
use super::build::Cancel;
use super::ctx::Ctx;
use super::eval::Hit;
use super::index::Index;
use super::lookup::{D, Resolver, Scope, Ty};
use super::resolve::At;
use super::result::{Lookup, Target, Texts};
use super::syntax::{Kind, UsingKind, m};

const R_BASE: &str = "tipo da cui eredita risolto in modo possibile";

impl Index {
    /// Ctrl+U: tipi del progetto da cui eredita il tipo, o membro sovrascritto o implementato (REQ-571). Con `cancel`
    /// vero l'esito è `CANCELLED`, anche mentre si leggono i file non salvati.
    pub fn bases(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved, cancel: Cancel) -> Lookup {
        self.hierarchy_at(path, line, column, unsaved, false, cancel)
    }

    /// Ctrl+Alt+B: tipi derivati, diretti prima degli indiretti, o override e implementazioni (REQ-572).
    pub fn derived(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved, cancel: Cancel) -> Lookup {
        self.hierarchy_at(path, line, column, unsaved, true, cancel)
    }

    fn hierarchy_at(&self, path: &str, line: u32, column: u32, unsaved: &Unsaved, down: bool, cancel: Cancel) -> Lookup {
        let Some(view) = self.view_until(unsaved, path, cancel) else { return Lookup::none(CANCELLED) };
        view.with_file_until(path, line, column, unsaved, cancel, |cx, texts, off| cx.hierarchy(texts, off, down, cancel))
    }
}

impl Ctx<'_, '_> {
    fn hierarchy(&self, texts: &Texts, off: u32, down: bool, cancel: Cancel) -> Lookup {
        let r = self.r;
        let Some((at, name, _)) = self.what(off) else { return Lookup::none(NOT_CODE) };
        let (cands, certain) = match at {
            At::Decl(d) => (vec![d], true),
            At::Hit(Hit::Decls(f)) if !f.cands.is_empty() => (f.cands, f.certain),
            At::Hit(Hit::None(msg)) => return Lookup::none(msg),
            _ => return Lookup::none("Classe madre e derivate valgono per i tipi e i loro membri"),
        };
        // `new Tipo()` porta al costruttore: qui vale il tipo.
        let mut syms: Vec<D> = cands.iter().map(|&c| if r.decl(c).kind == Kind::Constructor { (c.0, r.decl(c).parent) } else { c }).collect();
        syms.sort_unstable();
        syms.dedup();
        // Un solo simbolo per tipo `partial`.
        let mut seen: Vec<D> = vec![];
        syms.retain(|&s| {
            let fresh = !seen.contains(&s);
            seen.extend(r.parts(s));
            fresh
        });
        let types = syms.iter().all(|&s| r.decl(s).kind.is_type() || r.decl(s).kind == Kind::Component);
        let found: Vec<(D, usize, bool)> = if types {
            if down { derived_types(r, &syms, certain, cancel) } else { syms.iter().flat_map(|&s| base_list(r, s, certain)).collect() }
        } else if syms.iter().all(|&s| matches!(r.decl(s).kind, Kind::Method | Kind::Property | Kind::Indexer | Kind::Event)) {
            if down { self.derived_members(&syms, certain, cancel) } else { syms.iter().flat_map(|&s| base_members(r, s, certain)).collect() }
        } else {
            return Lookup::none("Classe madre e derivate valgono per i tipi e i loro membri");
        };
        // Dopo l'annullamento i risultati parziali non si elaborano.
        if cancel() {
            return Lookup::none(CANCELLED);
        }
        if found.is_empty() {
            return Lookup::none(empty_message(r, &syms, &name, types, down));
        }
        let mut list: Vec<(Target, usize)> = vec![];
        for (d, depth, c) in found {
            if cancel() {
                return Lookup::none(CANCELLED);
            }
            let reason = (!c).then(|| R_BASE.to_string());
            // Di un tipo con più parti si mostra la prima nell'ordine di REQ-561.
            let ds = r.parts(d);
            let mut parts: Vec<Target> = ds.iter().map(|&p| r.target_of(texts, p, c, reason.clone())).collect();
            r.sort_targets(self.file, &mut parts, &r.part_keys(&ds));
            let t = parts.swap_remove(0);
            // Più dichiarazioni sulla stessa riga restano distinte: conta anche la colonna.
            if !list.iter().any(|(x, _)| x.path == t.path && x.line == t.line && x.column == t.column) {
                list.push((t, depth));
            }
        }
        // Verso l'alto vale l'ordine in cui le basi sono scritte (prima la classe madre); verso il basso il percorso.
        if down {
            list.sort_by(|(a, da), (b, db)| (!a.certain, *da, &a.path, a.line, a.column).cmp(&(!b.certain, *db, &b.path, b.line, b.column)));
        } else {
            list.sort_by_key(|(t, d)| (!t.certain, *d));
        }
        let all = list.iter().all(|(t, _)| t.certain);
        let targets: Vec<Target> = list.into_iter().map(|(t, _)| t).collect();
        Lookup::Found { name, certain: all, reason: (!all).then(|| R_BASE.to_string()), targets }
    }

    /// Override e implementazioni di un membro nei tipi derivati: stesso nome, genere e numero di parametri, e il
    /// membro di partenza tra quelli che sovrascrivono o implementano, anche attraverso altri `override`.
    fn derived_members(&self, syms: &[D], certain: bool, cancel: Cancel) -> Vec<(D, usize, bool)> {
        let r = self.r;
        let mut out = vec![];
        for &s in syms {
            let x = r.decl(s);
            let owner = (s.0, x.parent);
            let iface = r.decl(owner).kind == Kind::Interface;
            if !iface && x.mods & (m::VIRTUAL | m::ABSTRACT | m::OVERRIDE) == 0 {
                continue;
            }
            for (t, depth, c) in derived_types(r, &r.parts(owner), certain, cancel) {
                if cancel() {
                    return out;
                }
                for p in r.parts(t) {
                    for k in r.children(p).filter(|&k| same_member(r, k, s)) {
                        // Un membro implementa quello dell'interfaccia più vicina che lo dichiara; un `override` vale se
                        // la sua catena arriva al membro di partenza.
                        let hit = if iface { base_members(r, k, true).iter().find(|&&(b, _, _)| b == s).map(|&(_, _, sure)| sure) } else { overrides(r, k, s) };
                        if let Some(sure) = hit {
                            out.push((k, depth, c && sure));
                        }
                    }
                }
            }
        }
        out
    }
}

/// Se `k` sovrascrive `s`, direttamente o attraverso altri `override`: `Some` con la certezza di ogni passo. Ogni passo è
/// il membro sovrascritto scelto con nome, numero e tipi dei parametri; un membro senza `override`, per esempio
/// `new virtual`, interrompe la catena (REQ-572).
fn overrides(r: &Resolver, k: D, s: D) -> Option<bool> {
    let mut cur = k;
    let mut sure = true;
    for _ in 0..16 {
        if r.decl(cur).mods & m::OVERRIDE == 0 {
            return None;
        }
        let up: Vec<(D, bool)> = base_members(r, cur, true)
            .into_iter()
            .filter(|&(b, _, _)| r.decl((b.0, r.decl(b).parent)).kind != Kind::Interface)
            .map(|(b, _, c)| (b, c))
            .collect();
        if let Some(&(_, c)) = up.iter().find(|&&(b, _)| b == s) {
            return Some(sure && c);
        }
        let &[(next, c)] = up.as_slice() else { return None };
        sure &= c;
        cur = next;
    }
    None
}

/// Tra i membri di un tipo con lo stesso nome e numero di parametri si scartano quelli con un parametro di tipo
/// certamente diverso, anche se è uno solo; tra i restanti vale quello con gli stessi tipi scritti, e se non si
/// distinguono restano tutti, come possibili.
fn pick(r: &Resolver, hits: Vec<D>, s: D, sure: bool) -> Vec<(D, bool)> {
    let fit: Vec<(D, bool)> = hits.into_iter().filter_map(|h| same_params(r, h, s).map(|exact| (h, exact))).collect();
    if fit.len() <= 1 {
        return fit.into_iter().map(|(h, _)| (h, sure)).collect();
    }
    let exact: Vec<D> = fit.iter().filter(|f| f.1).map(|f| f.0).collect();
    if exact.len() == 1 { vec![(exact[0], sure)] } else { fit.into_iter().map(|(h, _)| (h, false)).collect() }
}

/// Tipi scritti dei parametri di due membri: `Some(true)` se uguali, `Some(false)` se non si sa (un parametro di tipo
/// generico, un nome scritto con o senza namespace), `None` se almeno uno è certamente diverso.
fn same_params(r: &Resolver, a: D, b: D) -> Option<bool> {
    let (pa, pb) = (param_types(r, a), param_types(r, b));
    let mut exact = true;
    for (ta, tb) in pa.iter().zip(&pb) {
        if ta == tb {
            continue;
        }
        exact = false;
        if !generic(r, a, ta) && !generic(r, b, tb) && simple_name(ta) != simple_name(tb) {
            return None;
        }
    }
    Some(exact)
}

/// Vero se il tipo scritto contiene un parametro di tipo visibile nel membro, per esempio `T` di `Base<T>`, che nel
/// tipo derivato si scrive con il tipo vero.
fn generic(r: &Resolver, member: D, ty: &str) -> bool {
    let scope = r.scope_of(member);
    ty.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| !w.is_empty() && r.type_param(w, &scope).is_some())
}

/// Tipi scritti dei parametri, senza spazi, `global::`, `?` finale e `System.` davanti, con le parole chiave al posto dei
/// nomi di .NET (`String` come `string`).
fn param_types(r: &Resolver, d: D) -> Vec<String> {
    let x = r.decl(d);
    let f = &r.idx.files[d.0 as usize];
    f.params[x.params as usize..x.params as usize + x.nparams as usize].iter().map(|p| normal_type(r.s(p.ty))).collect()
}

fn normal_type(text: &str) -> String {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.replace("global::", "");
    let t = t.trim_end_matches('?');
    let t = t.strip_prefix("System.").filter(|r| !r.contains('.')).unwrap_or(t);
    const ALIASES: [(&str, &str); 15] = [
        ("String", "string"), ("Int32", "int"), ("Int64", "long"), ("Int16", "short"), ("Byte", "byte"), ("Boolean", "bool"),
        ("Double", "double"), ("Single", "float"), ("Decimal", "decimal"), ("Char", "char"), ("Object", "object"),
        ("UInt32", "uint"), ("UInt64", "ulong"), ("UInt16", "ushort"), ("SByte", "sbyte"),
    ];
    ALIASES.iter().find(|a| a.0 == t).map_or(t, |a| a.1).to_string()
}

/// Vero se `owner`, in una delle sue parti, implementa esplicitamente il membro di `iface` con lo stesso nome e numero
/// di parametri di `s`: quel membro non lo implementa un membro pubblico con lo stesso nome (REQ-571). Se il tipo scrive
/// l'interfaccia più volte con argomenti diversi (`IConv<bool>, IConv<bool?>`) non si sa quale sia implementata
/// esplicitamente, e il membro pubblico resta.
fn explicitly_implemented(r: &Resolver, owner: D, iface: D, s: D) -> bool {
    let target = r.parts(iface);
    let written = r.base_types(owner).iter().filter(|(v, _)| v.iter().any(|b| target.contains(b))).count();
    written <= 1 && r.parts(owner).into_iter().flat_map(|p| r.children(p).collect::<Vec<_>>()).any(|k| {
        k != s && r.decl(k).mods & m::EXPLICIT != 0 && same_member(r, k, s) && r.base_types(k).iter().any(|(v, _)| v.iter().any(|b| target.contains(b)))
    })
}

/// Stesso nome, stesso genere e, per metodi e indicizzatori, stesso numero di parametri (REQ-571).
fn same_member(r: &Resolver, a: D, b: D) -> bool {
    let (x, y) = (r.decl(a), r.decl(b));
    x.kind == y.kind && r.s(x.name) == r.s(y.name) && (!matches!(x.kind, Kind::Method | Kind::Indexer) || x.nparams == y.nparams)
}

/// Tipi del progetto da cui eredita direttamente `t`, con la certezza della risoluzione (REQ-550, REQ-573).
fn base_list(r: &Resolver, t: D, certain: bool) -> Vec<(D, usize, bool)> {
    let mut out = vec![];
    for (v, c) in r.base_types(t) {
        let sure = certain && c && r.one_symbol(&v);
        out.extend(v.into_iter().map(|b| (b, 1, sure)));
    }
    out
}

/// Membro sovrascritto o implementato: nei tipi da cui eredita, dal più vicino; per un `override` la prima classe
/// che lo dichiara, per le interfacce quelle del livello più vicino che lo dichiarano, senza le implementazioni
/// esplicite che stanno nelle interfacce stesse (REQ-571).
fn base_members(r: &Resolver, s: D, certain: bool) -> Vec<(D, usize, bool)> {
    let x = r.decl(s);
    let owner = (s.0, x.parent);
    let mut out = vec![];
    // Un'implementazione esplicita implementa solo il membro dell'interfaccia scritta davanti al nome.
    if x.mods & m::EXPLICIT != 0 {
        for (v, c) in r.base_types(s) {
            let sure = certain && c && r.one_symbol(&v);
            for b in v {
                let hits: Vec<D> = r.parts(b).into_iter().flat_map(|p| r.children(p).collect::<Vec<_>>()).filter(|&k| same_member(r, k, s) && r.decl(k).mods & m::EXPLICIT == 0).collect();
                out.extend(pick(r, hits, s, sure).into_iter().map(|(k, c)| (k, 1, c)));
            }
        }
        return out;
    }
    // In un'interfaccia solo un'implementazione esplicita implementa un membro di un'altra interfaccia.
    if r.decl(owner).kind == Kind::Interface && x.mods & m::EXPLICIT == 0 {
        return out;
    }
    // Un `override` implementa solo le interfacce scritte sul suo tipo; quelle ereditate le implementa il membro
    // sovrascritto.
    let over = x.mods & m::OVERRIDE != 0;
    let mut class_done = !over;
    let mut iface_done = false;
    let mut level: Vec<(D, bool)> = vec![(owner, certain)];
    let mut seen: Vec<D> = r.parts(owner);
    for depth in 1..16 {
        let mut next = vec![];
        for &(t, c) in &level {
            for (b, _, sure) in base_list(r, t, c) {
                if seen.contains(&b) {
                    continue;
                }
                seen.extend(r.parts(b));
                next.push((b, sure));
            }
        }
        if next.is_empty() {
            break;
        }
        let mut iface_hit = false;
        for &(b, sure) in &next {
            let iface = r.decl(b).kind == Kind::Interface;
            if if iface { iface_done || over && depth > 1 || explicitly_implemented(r, owner, b, s) } else { class_done } {
                continue;
            }
            let hits: Vec<D> = r.parts(b).into_iter().flat_map(|p| r.children(p).collect::<Vec<_>>()).filter(|&k| same_member(r, k, s) && r.decl(k).mods & m::EXPLICIT == 0).collect();
            // Un livello con soli membri dai parametri certamente diversi non ferma la salita.
            let picked = pick(r, hits, s, sure);
            if !picked.is_empty() {
                if iface { iface_hit = true } else { class_done = true }
            }
            out.extend(picked.into_iter().map(|(k, c)| (k, depth, c)));
        }
        iface_done |= iface_hit;
        level = next;
    }
    out
}

/// Tipi che ereditano da uno dei tipi `syms`, direttamente o attraverso altri tipi del progetto (REQ-572, REQ-573).
/// Si leggono solo i tipi che scrivono tra le basi il nome di un tipo cercato, o un alias che lo indica, poi si risolve
/// la base.
fn derived_types(r: &Resolver, syms: &[D], certain: bool, cancel: Cancel) -> Vec<(D, usize, bool)> {
    let mut out: Vec<(D, usize, bool)> = vec![];
    let mut seen: Vec<D> = syms.iter().flat_map(|&s| r.parts(s)).collect();
    let mut level: Vec<(D, bool)> = syms.iter().map(|&s| (s, certain)).collect();
    // Alias di `using` dei file e dei progetti (anche `@using` Razor), con il nome semplice del tipo che indicano.
    let usings = r.idx.files.iter().flat_map(|f| f.usings.iter()).chain(r.idx.projects.iter().flat_map(|p| p.usings.iter()));
    let aliases: Vec<(String, String)> = usings.filter(|u| u.kind == UsingKind::Alias).map(|u| (r.s(u.alias).to_string(), simple_name(r.s(u.target)))).collect();
    for depth in 1..16 {
        let mut names: Vec<String> = level.iter().map(|&(t, _)| r.name(t).to_string()).collect();
        let extra: Vec<String> = aliases.iter().filter(|(_, target)| names.contains(target)).map(|(alias, _)| alias.clone()).collect();
        names.extend(extra);
        let mut next: Vec<(D, bool)> = vec![];
        for (fi, f) in r.idx.files.iter().enumerate() {
            if cancel() {
                return out;
            }
            for (di, x) in f.decls.iter().enumerate() {
                if x.nbases == 0 || !(x.kind.is_type() || x.kind == Kind::Component) {
                    continue;
                }
                let bases = &f.bases[x.bases as usize..(x.bases + x.nbases as u32) as usize];
                if !bases.iter().any(|&b| names.contains(&simple_name(r.s(b)))) {
                    continue;
                }
                let d = (fi as u32, di as u32);
                if seen.contains(&d) {
                    continue;
                }
                for (v, c) in r.base_types(d) {
                    let Some(&(_, pc)) = level.iter().find(|&&(t, _)| r.parts(t).iter().any(|p| v.contains(p))) else { continue };
                    let sure = pc && c && r.one_symbol(&v);
                    seen.extend(r.parts(d));
                    out.push((d, depth, sure));
                    next.push((d, sure));
                    break;
                }
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }
    out
}

/// Nome semplice di un tipo scritto: senza namespace, `global::` e argomenti di tipo, anche delle parti prima del punto
/// (`Esterno<int>.Base` dà `Base`).
fn simple_name(text: &str) -> String {
    let mut depth = 0usize;
    let mut plain = String::new();
    for c in text.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    plain.rsplit(['.', ':']).next().unwrap_or("").trim().to_string()
}

/// Messaggi della barra di stato senza risultati (REQ-571, REQ-572).
fn empty_message(r: &Resolver, syms: &[D], name: &str, types: bool, down: bool) -> String {
    match (types, down) {
        (true, true) => format!("Nessuna classe derivata da {name} nel progetto"),
        (false, true) => format!("Nessun override o implementazione di {name} nel progetto"),
        (false, false) => format!("{name} non sovrascrive né implementa membri del progetto"),
        (true, false) => {
            let mut ext: Vec<String> = syms.iter().flat_map(|&s| r.bases(s)).filter(|(_, ty)| !matches!(ty, Ty::Types(..))).map(|(t, _)| t).collect();
            ext.dedup();
            if ext.is_empty() { format!("{name} non ha tipi da cui eredita") } else { format!("{name} eredita solo da tipi fuori dal progetto: {}", ext.join(", ")) }
        }
    }
}

impl Resolver<'_> {
    /// Tipi da cui eredita un tipo, con tutte le sue parti, risolti nel contesto di ogni parte (REQ-550).
    pub fn bases(&self, t: D) -> Vec<(String, Ty)> {
        let mut out = vec![];
        for p in self.parts(t) {
            let x = self.decl(p);
            let f = &self.idx.files[p.0 as usize];
            // Le basi di un tipo si risolvono fuori dal tipo; il qualificatore di un membro esplicito dentro il suo tipo.
            let skip = usize::from(x.kind.is_type());
            let scope = Scope { chain: self.scope_of(p).chain.into_iter().skip(skip).collect(), ..self.scope_of(p) };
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
                for c in self.children_named(t, name) {
                    let x = self.decl(c);
                    if x.kind != Kind::TypeParameter && (first || x.mods & m::PRIVATE == 0 || x.kind == Kind::Parameter) {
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
                    certain &= c && self.one_symbol(&v);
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
}
