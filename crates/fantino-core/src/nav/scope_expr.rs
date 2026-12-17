//! Variabili dichiarate dentro le istruzioni e le espressioni: intestazioni di `foreach`, `for`, `using`, `catch`,
//! `out var`, pattern, lambda e query LINQ (REQ-537, passo 1).
use super::super::lex::matching;
use super::super::syntax::Kind;
use super::super::typ::{parse_type, text};
use super::Scan;

impl Scan<'_, '_> {
    /// Variabili che nascono nel token `i`. `end` è la fine del blocco, `to` quella del corpo.
    pub(super) fn expression_vars(&mut self, i: usize, end: usize, to: usize) {
        let t = self.toks[i];
        match t.t {
            "foreach" if self.is(i + 1, "(") => {
                let close = matching(self.toks, i + 1);
                let stmt = self.stmt_end(close + 1, end.max(close + 1)).min(to);
                let Some(inn) = (i + 2..close).find(|&k| self.is(k, "in")) else { return };
                if self.is(i + 2, "var") && self.is(i + 3, "(") || self.is(i + 2, "(") {
                    let open = if self.is(i + 2, "(") { i + 2 } else { i + 3 };
                    let c = matching(self.toks, open);
                    for k in open + 1..c {
                        if self.ident(k) && (self.is(k + 1, ",") || self.is(k + 1, ")")) {
                            self.add(k, Kind::Local, None, (k, stmt), false);
                        }
                    }
                } else if inn >= 3 && self.ident(inn - 1) {
                    let ty = text(self.toks, i + 2, inn - 1);
                    let ty = (ty != "var").then_some(ty);
                    self.add(inn - 1, Kind::Local, ty, (inn - 1, stmt), false);
                }
            }
            "for" | "using" | "fixed" if self.is(i + 1, "(") => {
                let close = matching(self.toks, i + 1);
                let stmt = self.stmt_end(close + 1, end.max(close + 1)).min(to);
                let j = i + 2;
                if let Some(te) = parse_type(self.toks, j).filter(|&e| self.ident(e) && self.is(e + 1, "=")) {
                    let written = text(self.toks, j, te);
                    let mut k = te;
                    loop {
                        let ty = if written == "var" { self.inferred(k + 1, close) } else { Some(written.clone()) };
                        self.add(k, Kind::Local, ty, (k, stmt), false);
                        let e = self.expr_end(k + 2, close, true);
                        if self.is(e, ",") && self.ident(e + 1) && self.is(e + 2, "=") {
                            k = e + 1;
                        } else {
                            break;
                        }
                    }
                }
            }
            "catch" if self.is(i + 1, "(") => {
                let close = matching(self.toks, i + 1);
                if close >= 2 && self.ident(close - 1) && close - 1 > i + 2 {
                    let mut e = close + 1;
                    if self.is(e, "when") {
                        e = self.after_parens(e + 1);
                    }
                    let stmt = self.stmt_end(e, end.max(e)).min(to);
                    self.add(close - 1, Kind::Local, Some(text(self.toks, i + 2, close - 1)), (close - 1, stmt), false);
                }
            }
            "out" => {
                if let Some(te) = parse_type(self.toks, i + 1).filter(|&e| self.ident(e) && (self.is(e + 1, ")") || self.is(e + 1, ","))) {
                    let ty = text(self.toks, i + 1, te);
                    self.add(te, Kind::Local, (ty != "var").then_some(ty), (te, end), false);
                }
            }
            "is" | "case" | "not" | "and" | "or" => self.pattern(i + 1, end),
            "=>" if i > 0 => self.lambda(i, to),
            "from" if self.query_from(i) => {
                let q_end = self.expr_end(i, to, false);
                self.range_var(i + 1, q_end, true);
                // Le altre clausole della query dichiarano altre variabili fino alla fine della query.
                let mut k = i + 2;
                while k < q_end {
                    let c = self.toks[k];
                    if c.ident() {
                        match c.t {
                            "from" | "join" => self.range_var(k + 1, q_end, true),
                            "let" if self.ident(k + 1) && self.is(k + 2, "=") => self.add(k + 1, Kind::Local, None, (k + 1, q_end), false),
                            "into" if self.ident(k + 1) => self.add(k + 1, Kind::Local, None, (k + 1, q_end), false),
                            _ => {}
                        }
                    }
                    if self.is(k, "(") || self.is(k, "[") || self.is(k, "{") {
                        k = matching(self.toks, k);
                    }
                    k += 1;
                }
            }
            _ => {}
        }
    }

    /// `from x in` o `from Tipo x in`: `from` apre una query solo se seguito da una variabile e da `in`.
    fn query_from(&self, i: usize) -> bool {
        let prev_ok = i == 0 || !self.is(i - 1, ".");
        prev_ok && (self.ident(i + 1) && self.is(i + 2, "in") || parse_type(self.toks, i + 1).is_some_and(|e| self.ident(e) && self.is(e + 1, "in")))
    }

    fn range_var(&mut self, k: usize, q_end: usize, typed: bool) {
        if self.ident(k) && self.is(k + 1, "in") {
            self.add(k, Kind::Local, None, (k, q_end), false);
        } else if let Some(e) = parse_type(self.toks, k).filter(|&e| typed && self.ident(e) && self.is(e + 1, "in")) {
            self.add(e, Kind::Local, Some(text(self.toks, k, e)), (e, q_end), false);
        }
    }

    /// Pattern dopo `is` o `case`: `Tipo x`, `var x`, `{ ... } x`, `Tipo { ... } x`.
    fn pattern(&mut self, k: usize, end: usize) {
        let mut j = k;
        while self.is(j, "not") {
            j += 1;
        }
        let mut ty = None;
        if let Some(e) = parse_type(self.toks, j) {
            ty = Some(text(self.toks, j, e));
            j = e;
        }
        if self.is(j, "{") {
            let c = matching(self.toks, j);
            // Dentro le graffe: `Proprietà: var x` e `Proprietà: Tipo x`.
            let mut p = j + 1;
            while p < c {
                if self.is(p, ":") {
                    self.pattern(p + 1, end);
                }
                if self.is(p, "{") || self.is(p, "(") {
                    p = matching(self.toks, p);
                }
                p += 1;
            }
            j = c + 1;
        }
        if self.ident(j) && !self.is(j + 1, ".") && !self.is(j + 1, "(") {
            let ty = ty.filter(|t| t != "var");
            self.add(j, Kind::Local, ty, (j, end), false);
        }
    }

    /// Parametri di una lambda che termina con `=>` in `arrow`.
    fn lambda(&mut self, arrow: usize, to: usize) {
        let body_end = if self.is(arrow + 1, "{") { matching(self.toks, arrow + 1) + 1 } else { self.expr_end(arrow + 1, to, true) };
        let prev = arrow - 1;
        if self.ident(prev) && !self.is(prev.wrapping_sub(1), ".") {
            // Un solo parametro senza parentesi; non vale nei bracci degli switch, già esclusi.
            self.add(prev, Kind::Parameter, None, (prev, body_end), true);
        } else if self.is(prev, ")") {
            let open = self.open_of(prev);
            // Una chiamata seguita da `=>` è il corpo di un membro, non una lambda: lì i parametri sono già noti.
            if open > 0 && (self.ident(open - 1) && !matches!(self.toks[open - 1].t, "async" | "static")) {
                return;
            }
            self.param_list(open, prev, (open, body_end), Kind::Parameter);
        }
    }

    fn open_of(&self, close: usize) -> usize {
        let mut depth = 0i32;
        let mut j = close;
        loop {
            let t = &self.toks[j];
            if t.is(")") {
                depth += 1;
            } else if t.is("(") {
                depth -= 1;
                if depth == 0 {
                    return j;
                }
            }
            if j == 0 {
                return 0;
            }
            j -= 1;
        }
    }
}
