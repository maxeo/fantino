//! Variabili locali, parametri, funzioni locali e variabili delle lambda, dei pattern e delle query, con il tratto di
//! codice in cui sono visibili (REQ-537, passo 1). Si leggono solo per il file su cui si lavora.
use super::build::{Cancel, STOP_EVERY};
use super::lex::{K, Tok, matching};
use super::syntax::{Kind, NONE, Syntax};
use super::typ::{parse_type, text};

#[derive(Debug, Clone)]
pub(crate) struct Local {
    pub tok: u32,
    pub kind: Kind,
    /// Tipo scritto o dedotto da `new`, da un cast o da `as` (REQ-539).
    pub ty: Option<String>,
    /// Token in cui il nome è visibile.
    pub scope: (u32, u32),
    /// Visibile anche prima della dichiarazione: funzioni locali, parametri e parametri di tipo.
    pub anywhere: bool,
    /// Inizializzatore di un `var` senza tipo evidente, valutato solo se serve.
    pub init: Option<(u32, u32)>,
}

struct Scan<'s, 'a> {
    toks: &'s [Tok<'a>],
    out: Vec<Local>,
    /// Annullamento, controllato ogni `STOP_EVERY` passi; quando è vero la lettura smette (REQ-570).
    stop: Option<Cancel<'s>>,
    steps: u32,
    stopped: bool,
}

/// Locali di tutti i corpi del file.
pub(crate) fn locals(s: &Syntax) -> Vec<Local> {
    locals_until(s, None).expect("senza annullamento la lettura finisce")
}

/// Come `locals`; `None` se `stop` diventa vero durante la lettura.
pub(crate) fn locals_until<'s>(s: &'s Syntax, stop: Option<Cancel<'s>>) -> Option<Vec<Local>> {
    let mut sc = Scan { toks: &s.toks, out: vec![], stop, steps: 0, stopped: false };
    for b in &s.bodies {
        if sc.stopped {
            return None;
        }
        let (from, to) = (b.from as usize, (b.to as usize).min(s.toks.len()));
        if b.owner != NONE {
            let d = &s.decls[b.owner as usize];
            let whole = (d.span.0, to as u32);
            // Nei membri di un blocco `extension(Tipo nome)` vale anche il parametro del blocco (REQ-551).
            let ext = (d.parent != NONE).then(|| &s.decls[d.parent as usize]).filter(|e| e.kind == Kind::Extension);
            for p in d.params.iter().chain(ext.into_iter().flat_map(|e| e.params.iter())) {
                sc.out.push(Local { tok: p.tok, kind: Kind::Parameter, ty: Some(p.ty.clone()), scope: whole, anywhere: true, init: None });
            }
            for c in &s.decls[b.owner as usize + 1..d.end as usize] {
                if c.parent == b.owner && c.kind == Kind::TypeParameter {
                    sc.out.push(Local { tok: c.tok, kind: Kind::TypeParameter, ty: None, scope: whole, anywhere: true, init: None });
                }
            }
        }
        sc.block(from, to);
    }
    (!sc.stopped).then_some(sc.out)
}

impl<'a> Scan<'_, 'a> {
    fn is(&self, i: usize, t: &str) -> bool {
        self.toks.get(i).is_some_and(|x| x.is(t))
    }
    fn ident(&self, i: usize) -> bool {
        self.toks.get(i).is_some_and(|x| x.ident() && !matches!(x.t, "when" | "and" | "or" | "not" | "in"))
    }

    fn add(&mut self, tok: usize, kind: Kind, ty: Option<String>, scope: (usize, usize), anywhere: bool) {
        if self.toks[tok].t == "_" {
            return;
        }
        self.out.push(Local { tok: tok as u32, kind, ty, scope: (scope.0 as u32, scope.1 as u32), anywhere, init: None });
    }

    /// Fine di un'istruzione che inizia in `k`, per la visibilità delle variabili dichiarate nell'intestazione.
    fn stmt_end(&self, k: usize, limit: usize) -> usize {
        let Some(t) = self.toks.get(k) else { return limit };
        if k >= limit {
            return limit;
        }
        match t.t {
            "{" if t.k == K::Punct => (matching(self.toks, k) + 1).min(limit),
            "if" => {
                let e = self.stmt_end(self.after_parens(k + 1), limit);
                if self.is(e, "else") { self.stmt_end(e + 1, limit) } else { e }
            }
            "for" | "foreach" | "while" | "lock" | "fixed" | "using" if self.is(k + 1, "(") => self.stmt_end(self.after_parens(k + 1), limit),
            "do" => {
                let e = self.stmt_end(k + 1, limit);
                let e = if self.is(e, "while") { self.after_parens(e + 1) } else { e };
                if self.is(e, ";") { e + 1 } else { e }
            }
            "try" => {
                let mut e = self.stmt_end(k + 1, limit);
                while self.is(e, "catch") || self.is(e, "finally") {
                    e += 1;
                    if self.is(e, "(") {
                        e = self.after_parens(e);
                    }
                    if self.is(e, "when") {
                        e = self.after_parens(e + 1);
                    }
                    e = self.stmt_end(e, limit);
                }
                e
            }
            _ => (self.expr_end(k, limit, false) + 1).min(limit),
        }
    }

    fn after_parens(&self, k: usize) -> usize {
        if self.is(k, "(") { matching(self.toks, k) + 1 } else { k }
    }

    /// Fine di un'espressione: `;` o una parentesi chiusa senza la sua aperta; con `comma` anche `,`. Le virgole degli
    /// argomenti di tipo di una chiamata, come in `Aggiungi<A, B>()`, non chiudono l'espressione: come per il
    /// compilatore, `<` dopo un nome apre argomenti di tipo se la `>` che lo chiude è seguita da `(`.
    fn expr_end(&self, mut i: usize, limit: usize, comma: bool) -> usize {
        while i < limit {
            let t = &self.toks[i];
            if t.k == K::Punct {
                match t.t {
                    ";" => return i,
                    "<" if i > 0 && self.ident(i - 1) => {
                        if let Some(e) = super::typ::type_args(self.toks, i).filter(|&e| e < limit && self.is(e, "(")) {
                            i = e;
                            continue;
                        }
                    }
                    "," if comma => return i,
                    "(" | "[" | "{" => {
                        i = matching(self.toks, i) + 1;
                        continue;
                    }
                    ")" | "]" | "}" => return i,
                    _ => {}
                }
            }
            i += 1;
        }
        limit
    }

    /// Tipo dedotto da un inizializzatore: `new T(...)`, `(T)x`, `x as T` (REQ-539).
    fn inferred(&self, eq: usize, limit: usize) -> Option<String> {
        let k = eq + 1;
        if self.is(k, "new") {
            let e = parse_type(self.toks, k + 1)?;
            return (self.is(e, "(") || self.is(e, "{")).then(|| text(self.toks, k + 1, e));
        }
        if self.is(k, "(") {
            let e = parse_type(self.toks, k + 1)?;
            let after = self.toks.get(e + 1)?;
            if self.is(e, ")") && super::typ::cast_operand(after) {
                return Some(text(self.toks, k + 1, e));
            }
        }
        let end = self.expr_end(k, limit, true);
        if end >= 2 {
            for j in (k..end).rev() {
                if self.is(j, "as") && parse_type(self.toks, j + 1) == Some(end) {
                    return Some(text(self.toks, j + 1, end));
                }
            }
        }
        None
    }

    /// Dichiarazioni in `[from, to)`: il tratto si percorre una volta, aprendo e chiudendo i blocchi.
    fn block(&mut self, from: usize, to: usize) {
        // Fine del blocco più interno e se è il corpo di uno `switch` espressione.
        let mut blocks: Vec<(usize, bool)> = vec![(to, false)];
        let mut i = from;
        let mut start = true;
        while i < to {
            self.steps += 1;
            if self.steps % STOP_EVERY == 0 && self.stop.is_some_and(|stop| stop()) {
                self.stopped = true;
            }
            if self.stopped {
                return;
            }
            while blocks.len() > 1 && i >= blocks.last().unwrap().0 {
                blocks.pop();
            }
            let (end, switch_expr) = *blocks.last().unwrap();
            let t = self.toks[i];
            if t.is("{") {
                let close = matching(self.toks, i).min(to);
                let sw = i > 0 && self.is(i - 1, "switch");
                blocks.push((close, sw));
                i += 1;
                start = true;
                continue;
            }
            if start && !switch_expr {
                if let Some(next) = self.declaration(i, end) {
                    i = next;
                    start = false;
                    continue;
                }
            }
            if switch_expr && (start || self.is(i - 1, ",")) {
                // Braccio di uno switch espressione: `Tipo x =>` dichiara x, `Nome =>` è un valore.
                if let Some(e) = parse_type(self.toks, i) {
                    if self.ident(e) && (self.is(e + 1, "=>") || self.is(e + 1, "when")) {
                        let arm = self.expr_end(e + 2, end, true);
                        self.add(e, Kind::Local, Some(text(self.toks, i, e)), (e, arm), false);
                    }
                }
                start = false;
                i = self.arm_skip(i, end);
                continue;
            }
            start = matches!(t.t, ";" | "}" | "else" | "do") && t.k != K::Str || (t.is(":") && self.label_colon(i));
            self.expression_vars(i, end, to);
            i += 1;
        }
    }

    /// Dopo il pattern di un braccio si continua normalmente, senza leggerlo come lambda.
    fn arm_skip(&self, i: usize, end: usize) -> usize {
        let mut j = i;
        while j < end && !self.is(j, "=>") {
            if self.is(j, "(") || self.is(j, "{") || self.is(j, "[") {
                j = matching(self.toks, j);
            }
            j += 1;
        }
        j + 1
    }

    /// `case X:` o `default:` di uno switch: dopo i due punti inizia un'istruzione.
    fn label_colon(&self, i: usize) -> bool {
        let mut j = i;
        while j > 0 {
            j -= 1;
            let t = &self.toks[j];
            if t.is("case") || t.is("default") {
                return true;
            }
            if t.is(";") || t.is("{") || t.is("}") || t.is("?") {
                return false;
            }
        }
        false
    }

    /// Istruzione di dichiarazione o funzione locale in `i`; restituisce dove riprendere.
    fn declaration(&mut self, i: usize, end: usize) -> Option<usize> {
        let mut j = i;
        while let Some(t) = self.toks.get(j) {
            if matches!(t.t, "const" | "static" | "async" | "unsafe" | "extern" | "await") && t.k != K::Str || (t.is("using") && !self.is(j + 1, "(")) {
                j += 1;
            } else {
                break;
            }
        }
        // `var (a, b) = ...` e `(var a, int b) = ...`.
        if self.is(j, "var") && self.is(j + 1, "(") {
            let close = matching(self.toks, j + 1);
            if self.is(close + 1, "=") {
                self.tuple_names(j + 1, close, end);
                return Some(close + 1);
            }
        }
        if self.is(j, "(") {
            let close = matching(self.toks, j);
            if self.is(close + 1, "=") && close < end {
                let mut k = j + 1;
                let mut any = false;
                while k < close {
                    if let Some(e) = parse_type(self.toks, k).filter(|&e| self.ident(e) && (self.is(e + 1, ",") || e + 1 == close)) {
                        self.add(e, Kind::Local, Some(text(self.toks, k, e)), (e, end), false);
                        any = true;
                        k = e + 2;
                    } else {
                        k = self.expr_end(k, close, true) + 1;
                    }
                }
                return any.then_some(close + 1);
            }
        }
        let te = parse_type(self.toks, j)?;
        if !self.ident(te) {
            return None;
        }
        let name = te;
        // Funzione locale: `Tipo Nome<T>(...)` seguito da corpo.
        let mut p = name + 1;
        if self.is(p, "<") {
            p = super::typ::type_args(self.toks, p)?;
        }
        if self.is(p, "(") && te > j {
            let close = matching(self.toks, p);
            let mut b = close + 1;
            while b < end && !self.is(b, "{") && !self.is(b, "=>") && !self.is(b, ";") {
                b += 1;
            }
            if self.is(b, "{") || self.is(b, "=>") {
                let body_end = if self.is(b, "{") { matching(self.toks, b) + 1 } else { self.expr_end(b + 1, end, false) + 1 };
                // Visibile in tutto il blocco, anche prima della dichiarazione.
                let block_start = self.block_start(i);
                self.add(name, Kind::LocalFunction, Some(text(self.toks, j, te)), (block_start, end), true);
                if self.is(name + 1, "<") {
                    let ta = super::typ::type_args(self.toks, name + 1).unwrap_or(name + 2);
                    for k in name + 2..ta - 1 {
                        if self.ident(k) && (self.is(k + 1, ",") || self.is(k + 1, ">")) {
                            self.add(k, Kind::TypeParameter, None, (j, body_end), true);
                        }
                    }
                }
                self.param_list(p, close, (j, body_end), Kind::Parameter);
                return Some(close + 1);
            }
            return None;
        }
        if !(self.is(name + 1, "=") || self.is(name + 1, ";") || self.is(name + 1, ",")) {
            return None;
        }
        let written = text(self.toks, j, te);
        let mut k = name;
        loop {
            let ty = if written == "var" && self.is(k + 1, "=") { self.inferred(k + 1, end) } else { Some(written.clone()) };
            let ty = ty.filter(|t| t != "var");
            let open = ty.is_none() && written == "var";
            self.add(k, Kind::Local, ty, (k, end), false);
            let e = if self.is(k + 1, "=") { self.expr_end(k + 2, end, true) } else { k + 1 };
            if open && e > k + 2 && let Some(l) = self.out.last_mut().filter(|l| l.tok as usize == k) {
                l.init = Some(((k + 2) as u32, e as u32));
            }
            if self.is(e, ",") && self.ident(e + 1) {
                k = e + 1;
            } else {
                // L'inizializzatore resta da leggere: può contenere lambda e altre dichiarazioni.
                return Some(name + 1);
            }
        }
    }

    fn block_start(&self, i: usize) -> usize {
        let mut depth = 0i32;
        let mut j = i;
        while j > 0 {
            j -= 1;
            let t = &self.toks[j];
            if t.is("}") {
                depth += 1;
            } else if t.is("{") {
                if depth == 0 {
                    return j;
                }
                depth -= 1;
            }
        }
        0
    }

    fn tuple_names(&mut self, open: usize, close: usize, end: usize) {
        for k in open + 1..close {
            if self.ident(k) && (self.is(k + 1, ",") || self.is(k + 1, ")")) {
                self.add(k, Kind::Local, None, (k, end), false);
            }
        }
    }

    /// Parametri di una lambda o di una funzione locale tra `open` e `close`.
    fn param_list(&mut self, open: usize, close: usize, scope: (usize, usize), kind: Kind) {
        let mut k = open + 1;
        while k < close {
            let e = self.expr_end(k, close, true);
            // L'ultimo nome prima della virgola o di `=` è il parametro; prima c'è il tipo, se scritto.
            let stop = (k..e).find(|&x| self.is(x, "=")).unwrap_or(e);
            if stop > k && self.ident(stop - 1) {
                let mut ts = k;
                while ts < stop - 1 && matches!(self.toks[ts].t, "ref" | "out" | "in" | "params" | "this" | "scoped" | "readonly") {
                    ts += 1;
                }
                let ty = (ts < stop - 1).then(|| text(self.toks, ts, stop - 1));
                self.add(stop - 1, kind, ty, scope, true);
            }
            k = e + 1;
        }
    }
}

#[path = "scope_expr.rs"]
mod expr;
