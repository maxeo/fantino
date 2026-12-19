//! Lexer C# per la navigazione: riconosce nomi, parole chiave, simboli e letterali e salta commenti, stringhe e
//! direttive (REQ-520 - REQ-523). Le espressioni dentro le stringhe interpolate restano codice: il lexer le restituisce
//! racchiuse tra parentesi sintetiche, così la struttura del codice resta bilanciata.

/// Genere di un token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum K {
    /// Nome, comprese le parole chiave contestuali. Con `@` davanti il testo è senza `@` (REQ-523).
    Ident,
    /// Parola chiave riservata.
    Kw,
    /// Simbolo, anche di più caratteri (`=>`, `?.`, `::`). `<` e `>` sono sempre da soli, per i generici.
    Punct,
    Num,
    Str,
    Char,
}

/// Tipo di un letterale, per distinguere gli overload (REQ-540).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lit {
    Int,
    Long,
    UInt,
    ULong,
    Float,
    Double,
    Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tok<'a> {
    pub k: K,
    pub t: &'a str,
    /// Byte del testo; i token sintetici hanno `s == e`.
    pub s: u32,
    pub e: u32,
    /// Ramo di `#if` che contiene il token: 0 fuori da ogni `#if` (REQ-554).
    pub cond: u32,
}

impl<'a> Tok<'a> {
    pub fn is(&self, t: &str) -> bool {
        self.t == t && self.k != K::Str && self.k != K::Char
    }
    pub fn ident(&self) -> bool {
        self.k == K::Ident
    }
    pub fn synth(&self) -> bool {
        self.s == self.e
    }
    pub fn lit(&self) -> Option<Lit> {
        if self.k != K::Num {
            return None;
        }
        let t = self.t.to_ascii_lowercase().replace('_', "");
        let hex = t.starts_with("0x") || t.starts_with("0b");
        Some(if t.ends_with('m') {
            Lit::Decimal
        } else if !hex && t.ends_with('f') {
            Lit::Float
        } else if !hex && (t.ends_with('d') || t.contains('.') || t.contains('e')) {
            Lit::Double
        } else if t.ends_with("ul") || t.ends_with("lu") {
            Lit::ULong
        } else if t.ends_with('l') {
            Lit::Long
        } else if t.ends_with('u') {
            Lit::UInt
        } else {
            Lit::Int
        })
    }
}

/// Parole riservate di C#: non sono mai nomi (REQ-523).
pub(crate) const KEYWORDS: [&str; 77] = [
    "abstract", "as", "base", "bool", "break", "byte", "case", "catch", "char", "checked", "class", "const", "continue", "decimal",
    "default", "delegate", "do", "double", "else", "enum", "event", "explicit", "extern", "false", "finally", "fixed", "float", "for",
    "foreach", "goto", "if", "implicit", "in", "int", "interface", "internal", "is", "lock", "long", "namespace", "new", "null",
    "object", "operator", "out", "override", "params", "private", "protected", "public", "readonly", "ref", "return", "sbyte",
    "sealed", "short", "sizeof", "stackalloc", "static", "string", "struct", "switch", "this", "throw", "true", "try", "typeof",
    "uint", "ulong", "unchecked", "unsafe", "ushort", "using", "virtual", "void", "volatile", "while",
];

pub(crate) fn is_keyword(t: &str) -> bool {
    KEYWORDS.binary_search(&t).is_ok()
}

/// Tipi predefiniti scritti con una parola chiave.
pub(crate) fn is_predefined(t: &str) -> bool {
    matches!(
        t,
        "bool" | "byte" | "char" | "decimal" | "double" | "float" | "int" | "long" | "object" | "sbyte" | "short" | "string" | "uint"
            | "ulong" | "ushort" | "void" | "dynamic" | "nint" | "nuint"
    )
}

fn ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn ident_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric() || matches!(c, '\u{200c}' | '\u{200d}') || unicode_mark(c)
}

/// Segni combinanti ammessi negli identificatori: bastano gli intervalli più comuni.
fn unicode_mark(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36F | 0x1AB0..=0x1AFF | 0x20D0..=0x20FF)
}

const MULTI: [&str; 22] =
    ["??=", "<<=", "...", "=>", "::", "??", "==", "!=", "<=", "&&", "||", "++", "--", "->", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^="];

/// Contesto aperto dal lexer: una stringa interpolata o un'espressione dentro di essa.
#[derive(Clone, Copy)]
enum Frame {
    /// Stringa interpolata: `quotes` virgolette che la chiudono (1 per quelle normali), `verbatim`, `dollars` graffe che
    /// aprono un'espressione.
    Interp { quotes: usize, verbatim: bool, dollars: usize },
    /// Espressione dentro una stringa interpolata: `depth` parentesi aperte dentro di essa.
    Hole { depth: usize, dollars: usize },
}

/// Lexer a cursore: si può fermare e riprendere, come serve al lettore dei file Razor.
#[derive(Clone)]
pub(crate) struct Lexer<'a> {
    pub src: &'a str,
    pub pos: usize,
    stack: Vec<Frame>,
    /// Inizio di riga senza codice prima: lì `#` apre una direttiva.
    line_start: bool,
    /// Rami di `#if` aperti: (gruppo, ramo).
    conds: Vec<u32>,
    next_cond: u32,
    /// Con `false` non si riconoscono le direttive: nei file Razor `#` non le apre.
    pub directives: bool,
    /// Annullamento, controllato ogni `STOP_EVERY` token: quando è vero il lexer non dà più token (REQ-570).
    pub stop: Option<super::build::Cancel<'a>>,
    count: u32,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer { src, pos: 0, stack: vec![], line_start: true, conds: vec![], next_cond: 0, directives: true, stop: None, count: 0 }
    }

    pub fn at(src: &'a str, pos: usize) -> Self {
        Lexer { pos, line_start: false, ..Lexer::new(src) }
    }

    /// Copia del lexer spostata in `pos`, per guardare avanti senza consumare.
    pub fn clone_at(&self, pos: usize) -> Self {
        Lexer { pos, ..self.clone() }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn cond(&self) -> u32 {
        self.conds.last().copied().unwrap_or(0)
    }

    fn tok(&self, k: K, s: usize, e: usize) -> Tok<'a> {
        Tok { k, t: &self.src[s..e], s: s as u32, e: e as u32, cond: self.cond() }
    }

    fn synth(&self, t: &'static str) -> Tok<'a> {
        Tok { k: K::Punct, t, s: self.pos as u32, e: self.pos as u32, cond: self.cond() }
    }

    /// Vero se il lexer è dentro il testo di una stringa interpolata.
    fn in_string(&self) -> Option<Frame> {
        match self.stack.last() {
            Some(f @ Frame::Interp { .. }) => Some(*f),
            _ => None,
        }
    }

    /// Salta spazi, commenti e direttive. Le righe `#if`, `#elif`, `#else`, `#endif` aprono e chiudono i rami.
    fn skip_trivia(&mut self) {
        loop {
            let Some(c) = self.peek() else { return };
            if c == '\n' {
                self.line_start = true;
                self.pos += 1;
            } else if c.is_whitespace() {
                self.pos += c.len_utf8();
            } else if self.rest().starts_with("//") {
                self.pos += self.rest().find('\n').unwrap_or(self.rest().len());
            } else if self.rest().starts_with("/*") {
                self.pos += self.rest()[2..].find("*/").map_or(self.rest().len(), |i| i + 4);
            } else if c == '#' && self.line_start && self.directives && self.stack.is_empty() {
                let end = self.rest().find('\n').unwrap_or(self.rest().len());
                let line = &self.rest()[1..end];
                self.directive(line.trim_start());
                self.pos += end;
            } else {
                return;
            }
        }
    }

    fn directive(&mut self, line: &str) {
        let word = line.split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
        match word {
            "if" => {
                self.next_cond += 1;
                self.conds.push(self.next_cond << 8);
            }
            "elif" | "else" => {
                if let Some(c) = self.conds.last_mut() {
                    *c = (*c & !0xFF) | ((*c & 0xFF) + 1).min(0xFF);
                }
            }
            "endif" => {
                self.conds.pop();
            }
            _ => {}
        }
    }

    /// Prossimo token, `None` alla fine del testo.
    pub fn next_tok(&mut self) -> Option<Tok<'a>> {
        self.count += 1;
        if self.count % super::build::STOP_EVERY == 0 && self.stop.is_some_and(|stop| stop()) {
            (self.pos, self.stack) = (self.src.len(), vec![]); // Annullato: il testo finisce qui.
        }
        if let Some(Frame::Interp { quotes, verbatim, dollars }) = self.in_string() {
            return Some(self.interp_text(quotes, verbatim, dollars));
        }
        self.skip_trivia();
        let s = self.pos;
        let c = self.peek()?;
        self.line_start = false;
        // Fine di un'espressione dentro una stringa interpolata.
        if let Some(Frame::Hole { depth, dollars }) = self.stack.last().copied() {
            if depth == 0 && (c == '}' || c == ':' && !self.rest().starts_with("::")) {
                if c == ':' {
                    // Formato dopo i due punti: testo della stringa fino alla graffa.
                    self.skip_format(dollars);
                }
                self.stack.pop();
                return Some(self.interp_text_after_hole());
            }
            if "([{".contains(c) {
                self.stack.pop();
                self.stack.push(Frame::Hole { depth: depth + 1, dollars });
            } else if ")]}".contains(c) {
                self.stack.pop();
                self.stack.push(Frame::Hole { depth: depth.saturating_sub(1), dollars });
            }
        }
        if let Some(t) = self.string_start() {
            return Some(t);
        }
        if c == '@' && self.peek_at(1).is_some_and(ident_start) {
            self.pos += 1;
            let start = self.pos;
            self.eat_ident();
            return Some(self.tok(K::Ident, start, self.pos));
        }
        if ident_start(c) || c == '\\' && self.rest().starts_with("\\u") {
            self.eat_ident();
            let k = if is_keyword(&self.src[s..self.pos]) { K::Kw } else { K::Ident };
            return Some(self.tok(k, s, self.pos));
        }
        if c.is_ascii_digit() || (c == '.' && self.peek_at(1).is_some_and(|d| d.is_ascii_digit())) {
            self.eat_number();
            return Some(self.tok(K::Num, s, self.pos));
        }
        if c == '\'' {
            self.pos += 1;
            while let Some(d) = self.peek() {
                self.pos += d.len_utf8();
                if d == '\\' {
                    self.pos += self.peek().map_or(0, char::len_utf8);
                } else if d == '\'' || d == '\n' {
                    break;
                }
            }
            return Some(self.tok(K::Char, s, self.pos));
        }
        if c == '?' && self.rest().starts_with("?.") && !self.peek_at(2).is_some_and(|d| d.is_ascii_digit()) {
            self.pos += 2;
            return Some(self.tok(K::Punct, s, self.pos));
        }
        if let Some(m) = MULTI.iter().find(|m| self.rest().starts_with(**m)) {
            self.pos += m.len();
        } else {
            self.pos += c.len_utf8();
        }
        Some(self.tok(K::Punct, s, self.pos))
    }

    fn eat_ident(&mut self) {
        while let Some(c) = self.peek() {
            if ident_part(c) {
                self.pos += c.len_utf8();
            } else if c == '\\' && self.rest().starts_with("\\u") {
                self.pos += 6.min(self.rest().len());
            } else {
                break;
            }
        }
    }

    fn eat_number(&mut self) {
        let b = self.src.as_bytes();
        let hex = self.rest().len() > 1 && b[self.pos] == b'0' && matches!(b[self.pos + 1], b'x' | b'X' | b'b' | b'B');
        if hex {
            self.pos += 2;
        }
        while self.pos < b.len() {
            let c = b[self.pos];
            let exp_sign = !hex && matches!(c, b'+' | b'-') && matches!(b[self.pos - 1], b'e' | b'E');
            let dot = c == b'.' && !hex && b.get(self.pos + 1).is_some_and(u8::is_ascii_digit);
            if c.is_ascii_alphanumeric() || c == b'_' || dot || exp_sign {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// Riconosce l'inizio di una stringa: normale, verbatim, raw, interpolata, anche combinate.
    fn string_start(&mut self) -> Option<Tok<'a>> {
        let r = self.rest();
        let dollars = r.bytes().take_while(|&b| b == b'$').count();
        let after = &r[dollars..];
        let verbatim = after.starts_with('@');
        let after = after.strip_prefix('@').unwrap_or(after);
        // `@$"` vale come `$@"`.
        let (dollars, after, verbatim) = if dollars == 0 && verbatim {
            let d = after.bytes().take_while(|&b| b == b'$').count();
            (d, &after[d..], true)
        } else {
            (dollars, after, verbatim)
        };
        if !after.starts_with('"') {
            return None;
        }
        let s = self.pos;
        let quotes = after.bytes().take_while(|&b| b == b'"').count();
        self.pos += r.len() - after.len();
        if quotes >= 3 && !verbatim {
            // Stringa raw, mai con `@`: `@"""a"` è verbatim e comincia con una virgoletta raddoppiata.
            self.pos += quotes;
            if dollars > 0 {
                self.stack.push(Frame::Interp { quotes, verbatim: true, dollars });
                return Some(self.synth("("));
            }
            let close = "\"".repeat(quotes);
            self.pos += self.rest().find(&close).map_or(self.rest().len(), |i| i + quotes);
            self.eat_u8();
            return Some(self.tok(K::Str, s, self.pos));
        }
        self.pos += 1;
        if dollars > 0 {
            self.stack.push(Frame::Interp { quotes: 1, verbatim, dollars });
            return Some(self.synth("("));
        }
        self.skip_plain(verbatim);
        self.eat_u8();
        Some(self.tok(K::Str, s, self.pos))
    }

    fn eat_u8(&mut self) {
        if self.rest().starts_with("u8") || self.rest().starts_with("U8") {
            self.pos += 2;
        }
    }

    /// Testo di una stringa normale o verbatim, dopo la virgoletta di apertura.
    fn skip_plain(&mut self, verbatim: bool) {
        while let Some(c) = self.peek() {
            self.pos += c.len_utf8();
            match c {
                '\\' if !verbatim => self.pos += self.peek().map_or(0, char::len_utf8),
                '"' if verbatim && self.peek() == Some('"') => self.pos += 1,
                '"' => return,
                '\n' if !verbatim => return,
                _ => {}
            }
        }
    }

    /// Testo di una stringa interpolata fino a un'espressione o alla fine: restituisce `,` sintetica prima di
    /// un'espressione e `)` sintetica alla fine.
    fn interp_text(&mut self, quotes: usize, verbatim: bool, dollars: usize) -> Tok<'a> {
        while let Some(c) = self.peek() {
            if c == '"' {
                let n = self.rest().bytes().take_while(|&b| b == b'"').count();
                if quotes == 1 && verbatim && n >= 2 {
                    self.pos += 2;
                    continue;
                }
                if n >= quotes {
                    self.pos += quotes;
                    self.stack.pop();
                    self.eat_u8();
                    return self.synth(")");
                }
                self.pos += n;
            } else if c == '\\' && !verbatim {
                self.pos += 1 + self.peek_at(1).map_or(0, char::len_utf8);
            } else if c == '{' {
                let n = self.rest().bytes().take_while(|&b| b == b'{').count();
                if n >= dollars && (dollars > 1 || n % 2 == 1) {
                    // Con più `$` le graffe in eccesso sono testo; con uno solo `{{` è una graffa scritta.
                    self.pos += n;
                    self.stack.push(Frame::Hole { depth: 0, dollars });
                    return self.synth(",");
                }
                self.pos += n;
            } else if c == '\n' && quotes == 1 && !verbatim {
                // Stringa non chiusa: finisce alla riga.
                self.stack.pop();
                return self.synth(")");
            } else {
                self.pos += c.len_utf8();
            }
        }
        self.stack.pop();
        self.synth(")")
    }

    /// Dopo la `}` che chiude un'espressione si torna al testo della stringa.
    fn interp_text_after_hole(&mut self) -> Tok<'a> {
        let n = self.rest().bytes().take_while(|&b| b == b'}').count();
        let dollars = match self.stack.last() {
            Some(Frame::Interp { dollars, .. }) => *dollars,
            _ => 1,
        };
        self.pos += n.min(dollars.max(1));
        match self.in_string() {
            Some(Frame::Interp { quotes, verbatim, dollars }) => self.interp_text(quotes, verbatim, dollars),
            _ => self.synth(")"),
        }
    }

    /// Formato dopo `:` in un'espressione interpolata: testo fino alla graffa di chiusura.
    fn skip_format(&mut self, _dollars: usize) {
        while let Some(c) = self.peek() {
            if c == '}' || c == '"' || c == '\n' {
                break;
            }
            self.pos += c.len_utf8();
        }
    }
}

/// Tutti i token di un testo C#.
pub(crate) fn tokens(src: &str) -> Vec<Tok<'_>> {
    let mut l = Lexer::new(src);
    let mut out = Vec::with_capacity(src.len() / 5);
    while let Some(t) = l.next_tok() {
        out.push(t);
    }
    out
}

/// Indice della parentesi che chiude quella in `i`, o la fine se manca.
pub(crate) fn matching(toks: &[Tok], i: usize) -> usize {
    let (open, close) = match toks[i].t {
        "(" => ("(", ")"),
        "[" => ("[", "]"),
        "{" => ("{", "}"),
        "<" => ("<", ">"),
        _ => return i,
    };
    let mut depth = 0usize;
    for (j, t) in toks.iter().enumerate().skip(i) {
        if t.k != K::Punct {
            continue;
        }
        if t.t == open {
            depth += 1;
        } else if t.t == close {
            depth -= 1;
            if depth == 0 {
                return j;
            }
        } else if open != "{" && matches!(t.t, "{" | "}" | ";") && open != "(" {
            // Una graffa o un punto e virgola chiude comunque un generico o un indice malformato.
            return j;
        }
    }
    toks.len()
}
