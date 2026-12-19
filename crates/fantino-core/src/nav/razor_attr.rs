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
            if directive && r.len() == 1 {
                // `<Card @` alla fine del testo, per esempio mentre si scrive.
                self.pos = self.src.len();
                return false;
            }
            if directive && r[1..].starts_with(['(', '@']) {
                self.pos += 1;
                self.transition(false);
                continue;
            }
            let name_start = self.pos + usize::from(directive);
            let rest = &self.src[name_start..];
            let n = rest
                .char_indices()
                .find(|&(k, c)| c.is_whitespace() || matches!(c, '=' | '>' | '"' | '\'') || c == '/' && rest[k + 1..].starts_with('>'))
                .map_or(rest.len(), |(k, _)| k);
            // Almeno un carattere intero, anche se è uno spazio di più byte come U+00A0.
            let n = n.max(self.src[name_start..].chars().next().map_or(0, char::len_utf8));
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
            // `@@` è una `@` scritta e `@*` un commento: il valore non comincia con un'espressione.
            let expr = raw.starts_with('@') && !raw.starts_with("@@") && !raw.starts_with("@*");
            if directive {
                if expr {
                    self.code(vs + 1, ve);
                } else if !text_value && !raw.starts_with('@') {
                    self.code(vs, ve);
                } else {
                    // `@bind:format="yyyy"` è testo; `@bind:culture="@cultura"` è un'espressione.
                    self.text(vs, ve);
                }
                if let Some(t) = tag.filter(|_| !param.is_empty()) {
                    self.tags[t as usize].attrs.push(Attr { name: param.to_string(), pos: param_pos as u32, value: None });
                }
            } else if let Some(t) = tag {
                // Attributo di un componente: con `@` all'inizio è codice; senza, lo è se il parametro non è `string`.
                let cond = !raw.contains('@') && !full.contains(':');
                if expr {
                    self.code(vs + 1, ve);
                } else if cond {
                    self.code(vs, ve);
                } else {
                    self.text(vs, ve);
                }
                let v = cond.then_some((vs as u32, ve as u32));
                self.tags[t as usize].attrs.push(Attr { name: param.to_string(), pos: param_pos as u32, value: v });
            } else if !self.cshtml || !matches!(full, "asp-for" | "asp-items" | "for" | "model") || raw.starts_with('@') && !expr {
                // Nei `.razor` i tag HTML non hanno tag helper.
                self.text(vs, ve);
            } else if matches!(full, "asp-for" | "asp-items" | "for") && !expr {
                // Tag helper con un'espressione del modello: `asp-for="Nome"` vale `Model.Nome`.
                let p = vs as u32;
                self.out().push(Tok { k: K::Ident, t: "Model", s: p, e: p, cond: 0 });
                self.out().push(Tok { k: K::Punct, t: ".", s: p, e: p, cond: 0 });
                self.code(vs, ve);
            } else {
                // `<partial model="...">`: il valore è un'espressione C#.
                self.code(vs + usize::from(expr), ve);
            }
        }
    }

    /// Valore dell'attributo in `self.pos`: tra virgolette o fino a uno spazio o a un `>` che chiude il tag. Come tra
    /// virgolette, il `>` di una freccia `=>` dentro il valore non lo chiude: `OnClick=@(()=>F())`. Un valore che
    /// comincia con `@(` arriva almeno alla parentesi che chiude l'espressione, letta come C# con stringhe e commenti,
    /// anche con spazi dentro: `OnClick=@(() => F())`. Restituisce il testo interno.
    fn value_range(&mut self) -> (usize, usize) {
        let r = self.rest();
        if let Some(q) = r.bytes().next().filter(|c| *c == b'"' || *c == b'\'') {
            let start = self.pos + 1;
            let (end, next) = value_end(self.src, start, q, self.last_close);
            self.pos = next;
            return (start, end);
        }
        let start = self.pos;
        let b = r.as_bytes();
        let from = if r.starts_with("@(") { self.paren_end(start + 1) - start } else { 0 };
        let n = r[from..].char_indices().map(|(i, c)| (from + i, c)).find(|&(i, c)| c.is_whitespace() || c == '>' && (i == 0 || b[i - 1] != b'='));
        let n = n.map_or(r.len(), |(i, _)| i);
        let n = if r[..n].ends_with('/') && r[n..].starts_with('>') { n - 1 } else { n };
        self.pos += n;
        (start, start + n)
    }

    /// Byte dopo la parentesi che chiude quella in `open`, letta come C#; la fine del testo se manca.
    fn paren_end(&self, open: usize) -> usize {
        let mut l = Lexer::at(self.src, open);
        let mut depth = 0;
        while let Some(t) = l.next_tok() {
            if t.k == K::Punct && t.t == "(" {
                depth += 1;
            } else if t.k == K::Punct && t.t == ")" {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        l.pos
    }

    /// Codice C# tra `from` e `to`, seguito da `;` sintetico. I commenti `@* *@` non sono codice.
    fn code(&mut self, from: usize, to: usize) {
        let src = &self.src[..to];
        let mut toks = vec![];
        let mut p = from;
        while p < to {
            let stop = src[p..].find("@*").map_or(to, |k| p + k);
            let mut l = Lexer::at(&src[..stop], p);
            while let Some(t) = l.next_tok() {
                toks.push(t);
            }
            p = if stop < to { src[stop + 2..].find("*@").map_or(to, |k| stop + 2 + k + 2) } else { to };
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
            let r = &self.src[at..to];
            if r.starts_with("@@") {
                p = at + 2;
                continue;
            }
            if r.starts_with("@*") {
                // Un commento non chiuso finisce con l'attributo.
                p = r.find("*@").map_or(to, |k| at + k + 2);
                continue;
            }
            let prev = self.src[..at].chars().last();
            if prev.is_some_and(|c| c.is_alphanumeric()) && !r[1..].starts_with('(') {
                p = at + 1;
                continue;
            }
            // La transizione non supera la fine del valore: il testo dopo si legge una volta sola.
            let full = self.src;
            self.src = &full[..to];
            self.pos = at + 1;
            self.transition(false);
            self.src = full;
            p = self.pos.max(at + 1).min(to);
            if p >= to {
                break;
            }
        }
        self.pos = save;
    }
}

/// Fine del valore di un attributo tra virgolette `q` che comincia in `start`, in una scansione sola: restituisce la fine
/// del testo interno e il punto da cui continuare. Il valore finisce alla virgoletta `q` fuori dalle espressioni `@(...)`,
/// `@nome(...)` e `@await nome(...)`, dalle loro stringhe e dai commenti `@* *@`. Senza chiusura finisce alla fine della
/// riga o al primo `>` fuori da stringhe e commenti; la ricerca si ferma lì, a una riga che comincia con un tag o a un
/// `@*` senza `*@` dopo (`last_close` è l'ultimo `*@` del testo), così nessun testo si rilegge.
pub(super) fn value_end(src: &str, start: usize, q: u8, last_close: Option<usize>) -> (usize, usize) {
    #[derive(PartialEq)]
    enum Str {
        No,
        Regular,
        Verbatim,
        Char,
    }
    let b = src.as_bytes();
    let n = b.len();
    let ident_start = |p: usize| src[p..].chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
    let ident_end = |p: usize| src[p..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(n, |k| p + k);
    let tag_at = |p: usize| b[p] == b'<' && b.get(p + 1).is_some_and(|x| x.is_ascii_alphabetic() || *x == b'/');
    // Il `>` di una freccia `=>`, come in `OnClick="(_) => Salva()"`, non chiude il tag.
    let closes = |p: usize| b[p] == b'>' && (p == 0 || b[p - 1] != b'=');
    let (mut depth, mut i, mut s) = (0usize, start, Str::No);
    let (mut gt, mut nl, mut string_gt): (Option<usize>, Option<usize>, Option<usize>) = (None, None, None);
    let (mut line_start, mut new_line) = (false, false);
    while i < n {
        let c = b[i];
        if c == b'\n' {
            nl.get_or_insert(i);
            if s == Str::Regular || s == Str::Char {
                break;
            }
            new_line |= depth == 0 && s == Str::No;
            line_start = true;
            i += 1;
            continue;
        }
        if line_start && matches!(c, b' ' | b'\t' | b'\r') {
            i += 1;
            continue;
        }
        let first = std::mem::take(&mut line_start);
        // Una riga che comincia con un tag, o un tag dopo un a capo fuori dalle espressioni: il valore non si è chiuso.
        if s == Str::No && (first || depth == 0 && new_line) && tag_at(i) {
            break;
        }
        if s != Str::No {
            if c == b'>' {
                string_gt.get_or_insert(i);
            }
            if s != Str::Verbatim && c == b'\\' {
                i += 2;
                continue;
            }
            if s == Str::Verbatim && b[i..].starts_with(b"\"\"") {
                i += 2;
                continue;
            }
            if c == (if s == Str::Char { b'\'' } else { b'"' }) {
                s = Str::No;
                string_gt = None;
            }
            i += 1;
            continue;
        }
        if b[i..].starts_with(b"@*") {
            match last_close.filter(|&k| k >= i + 2).and_then(|_| src[i + 2..].find("*@")) {
                Some(k) => {
                    i += k + 4;
                    continue;
                }
                None => {
                    // Commento senza chiusura: il valore va alla fine della riga.
                    nl = nl.or_else(|| src[i..].find('\n').map(|k| i + k));
                    break;
                }
            }
        }
        if depth > 0 {
            match c {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                b'"' => s = if i > 0 && b[i - 1] == b'@' { Str::Verbatim } else { Str::Regular },
                b'\'' => s = Str::Char,
                b'>' if closes(i) => {
                    gt.get_or_insert(i);
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        if c == q {
            return (i, i + 1);
        }
        if closes(i) {
            gt.get_or_insert(i);
            break;
        }
        if c == b'@' && b.get(i + 1) == Some(&b'@') {
            i += 2;
            continue;
        }
        if c == b'@' && b.get(i + 1) == Some(&b'(') {
            depth = 1;
            i += 2;
            continue;
        }
        if c == b'@' && i + 1 < n {
            // `@nome.membro(...)` e `@await nome(...)`: la chiamata si segue come `@(...)`.
            let mut p = i + 1;
            if src[p..].starts_with("await") && !src[p + 5..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                p += 5;
                while matches!(b.get(p), Some(b' ' | b'\t')) {
                    p += 1;
                }
            }
            if ident_start(p) {
                p = ident_end(p);
                loop {
                    let dot = if b[p..].starts_with(b".") { 1 } else if b[p..].starts_with(b"?.") || b[p..].starts_with(b"!.") { 2 } else { 0 };
                    if dot > 0 && ident_start(p + dot) {
                        p = ident_end(p + dot);
                    } else {
                        break;
                    }
                }
                let open = usize::from(b[p..].starts_with(b"?["));
                if matches!(b.get(p + open), Some(b'(' | b'[')) {
                    depth = 1;
                    p += open + 1;
                }
                i = p;
                continue;
            }
        }
        i += 1;
    }
    // Una stringa senza chiusura non è una stringa: i suoi `>` contano.
    let candidates = [gt, nl, if s == Str::No { None } else { string_gt }];
    let end = candidates.into_iter().flatten().min().unwrap_or(i.min(n));
    (end, end)
}

/// Byte dopo la `}` che chiude la `{` in `open`, senza contare le graffe dentro stringhe, caratteri e commenti C# e
/// Razor; senza chiusura, la fine del testo.
pub(super) fn block_end(src: &str, open: usize) -> usize {
    let b = src.as_bytes();
    let after = |from: usize, end: &str| src[from..].find(end).map_or(b.len(), |k| from + k + end.len());
    let (mut depth, mut i) = (0usize, open);
    while i < b.len() {
        let r = &b[i..];
        i = if r.starts_with(b"//") {
            after(i + 2, "\n")
        } else if r.starts_with(b"/*") {
            after(i + 2, "*/")
        } else if r.starts_with(b"@*") {
            after(i + 2, "*@")
        } else if r.starts_with(b"\"\"\"") {
            after(i + 3, "\"\"\"")
        } else if r.starts_with(b"@\"") {
            // Stringa verbatim: `""` è una virgoletta scritta.
            let mut k = i + 2;
            while k < b.len() && !(b[k] == b'"' && b.get(k + 1) != Some(&b'"')) {
                k += if b[k] == b'"' { 2 } else { 1 };
            }
            k + 1
        } else if r[0] == b'"' || r[0] == b'\'' {
            // Stringa o carattere: finisce alla sua virgoletta o alla fine della riga.
            let mut k = i + 1;
            while k < b.len() && b[k] != r[0] && b[k] != b'\n' {
                k += if b[k] == b'\\' { 2 } else { 1 };
            }
            k + 1
        } else {
            if r[0] == b'{' {
                depth += 1;
            } else if r[0] == b'}' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            i + 1
        };
    }
    b.len()
}
