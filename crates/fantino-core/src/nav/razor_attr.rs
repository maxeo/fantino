//! Attributi dei tag Razor: nomi dei parametri dei componenti e valori che sono codice C# (REQ-541, REQ-544).
use super::super::lex::{K, Lexer, Tok};
use super::{Attr, Scan};

/// Suffissi delle direttive `@bind` il cui valore è testo, non codice.
const TEXT_SUFFIX: [&str; 3] = [":event", ":format", ":culture"];

impl Scan<'_> {
    /// Attributi fino a `>` o `/>`. `tag` è il tag di componente da completare, se lo è. Restituisce se il tag si
    /// chiude da solo.
    pub(super) fn attributes(&mut self, tag: Option<u32>) -> bool {
        loop {
            while self.rest().starts_with(char::is_whitespace) {
                self.pos += self.rest().chars().next().map_or(1, char::len_utf8);
            }
            let r = self.rest();
            if r.is_empty() {
                return false;
            }
            if r.starts_with("/>") {
                self.pos += 2;
                return true;
            }
            if r.starts_with('>') {
                self.pos += 1;
                return false;
            }
            if r.starts_with("@*") {
                self.pos += r.find("*@").map_or(r.len(), |i| i + 2);
                continue;
            }
            let directive = r.starts_with('@');
            if directive && r[1..].starts_with(['(', '@']) {
                self.pos += 1;
                self.transition(false);
                continue;
            }
            let name_start = self.pos + usize::from(directive);
            let n = self.src[name_start..]
                .find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '"' | '\'') || c == '/' && self.src[name_start..].contains("/>"))
                .unwrap_or(self.src.len() - name_start);
            let n = n.max(1);
            let full = &self.src[name_start..name_start + n];
            self.pos = name_start + n;
            while self.rest().starts_with([' ', '\t']) {
                self.pos += 1;
            }
            let value = if self.rest().starts_with('=') {
                self.pos += 1;
                while self.rest().starts_with([' ', '\t', '\r', '\n']) {
                    self.pos += 1;
                }
                Some(self.value_range())
            } else {
                None
            };
            // Nome del parametro: `@bind-Valore:after` e `Valore:after` sono usi di `Valore`.
            let (param, param_pos) = if directive {
                match full.strip_prefix("bind-") {
                    Some(p) => (p.split(':').next().unwrap_or(p), name_start + 5),
                    None => ("", 0),
                }
            } else {
                (full.split(':').next().unwrap_or(full), name_start)
            };
            let text_value = TEXT_SUFFIX.iter().any(|s| full.ends_with(s)) || full == "formname";
            let Some((vs, ve)) = value else {
                if let Some(t) = tag.filter(|_| !param.is_empty()) {
                    self.tags[t as usize].attrs.push(Attr { name: param.to_string(), pos: param_pos as u32, value: None });
                }
                continue;
            };
            let raw = &self.src[vs..ve];
            if directive {
                if !text_value {
                    let skip = usize::from(raw.starts_with('@'));
                    self.code(vs + skip, ve);
                }
                if let Some(t) = tag.filter(|_| !param.is_empty()) {
                    self.tags[t as usize].attrs.push(Attr { name: param.to_string(), pos: param_pos as u32, value: None });
                }
            } else if let Some(t) = tag {
                // Attributo di un componente: con `@` all'inizio è codice; senza, lo è se il parametro non è `string`.
                let cond = !raw.starts_with('@') && !raw.contains('@') && !full.contains(':');
                if raw.starts_with('@') {
                    self.code(vs + 1, ve);
                } else if cond {
                    self.code(vs, ve);
                } else {
                    self.text(vs, ve);
                }
                let v = cond.then_some((vs as u32, ve as u32));
                self.tags[t as usize].attrs.push(Attr { name: param.to_string(), pos: param_pos as u32, value: v });
            } else if matches!(full, "asp-for" | "asp-items" | "for") && !raw.starts_with('@') {
                // Tag helper con un'espressione del modello: `asp-for="Nome"` vale `Model.Nome`.
                let p = vs as u32;
                self.out().push(Tok { k: K::Ident, t: "Model", s: p, e: p, cond: 0 });
                self.out().push(Tok { k: K::Punct, t: ".", s: p, e: p, cond: 0 });
                self.code(vs, ve);
            } else if full == "model" || matches!(full, "asp-for" | "asp-items" | "for") {
                // `<partial model="...">`: il valore è un'espressione C#.
                self.code(vs + usize::from(raw.starts_with('@')), ve);
            } else {
                self.text(vs, ve);
            }
        }
    }

    /// Valore dell'attributo in `self.pos`: tra virgolette o fino a uno spazio. Restituisce il testo interno.
    fn value_range(&mut self) -> (usize, usize) {
        let r = self.rest();
        if let Some(q) = r.chars().next().filter(|c| *c == '"' || *c == '\'') {
            let start = self.pos + 1;
            // `"@(f("x"))"`: le virgolette dentro l'espressione non chiudono il valore.
            let from = if self.src[start..].starts_with("@(") { paren_end(self.src, start + 1).unwrap_or(start) } else { start };
            let end = self.src[from..].find(q).map_or(self.src.len(), |i| from + i);
            self.pos = (end + 1).min(self.src.len());
            return (start, end);
        }
        let start = self.pos;
        let n = r.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(r.len());
        let n = if r[..n].ends_with('/') && r[n..].starts_with('>') { n - 1 } else { n };
        self.pos += n;
        (start, start + n)
    }

    /// Codice C# tra `from` e `to`, seguito da `;` sintetico.
    fn code(&mut self, from: usize, to: usize) {
        let src = &self.src[..to];
        let mut l = Lexer::at(src, from);
        let mut toks = vec![];
        while let Some(t) = l.next_tok() {
            toks.push(t);
        }
        let save = self.pos;
        self.pos = to;
        self.out().extend(toks);
        self.synth(";");
        self.pos = save;
    }

    /// Testo con eventuali `@espressione` al suo interno.
    fn text(&mut self, from: usize, to: usize) {
        let save = self.pos;
        let mut p = from;
        while let Some(i) = self.src[p..to].find('@') {
            let at = p + i;
            let prev = self.src[..at].chars().last();
            if prev.is_some_and(|c| c.is_alphanumeric()) {
                p = at + 1;
                continue;
            }
            self.pos = at + 1;
            self.transition(false);
            p = self.pos.max(at + 1).min(to);
            if p >= to {
                break;
            }
        }
        self.pos = save;
    }
}

/// Byte dopo la `)` che chiude la `(` in `open`, leggendo il C# con stringhe e caratteri.
fn paren_end(src: &str, open: usize) -> Option<usize> {
    let mut l = Lexer::at(src, open);
    let mut depth = 0;
    while let Some(t) = l.next_tok() {
        if t.is("(") {
            depth += 1;
        } else if t.is(")") {
            depth -= 1;
            if depth == 0 {
                return Some(t.e as usize);
            }
        }
    }
    None
}
