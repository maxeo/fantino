//! Lettura di un file Razor con le stesse regole della colorazione (REQ-117, `ui/src/editor/razor.ts`): markup, tag,
//! attributi, commenti e parti C# (REQ-541). Le parti C# diventano token con la loro posizione reale; il markup no.
use super::build::{Cancel, STOP_EVERY};
use super::lex::{K, Lexer, Tok};
use super::syntax::NONE;

/// Tag di un componente (iniziale maiuscola o con un punto) o elemento figlio di un componente (REQ-543 - REQ-545).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tag {
    pub name: String,
    /// Byte del nome nel tag di apertura e, se c'è, in quello di chiusura.
    pub pos: u32,
    pub close: u32,
    /// Tag di componente che lo contiene.
    pub parent: u32,
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Attr {
    /// Nome del parametro: senza `@bind-` e senza `:after` (REQ-544).
    pub name: String,
    pub pos: u32,
    /// Valore senza `@` iniziale: è codice solo se il parametro non è di tipo `string` (REQ-541).
    pub value: Option<(u32, u32)>,
}

/// Dove vanno i token: membri della classe (`@code`) o corpo della pagina.
#[derive(Clone, Copy, PartialEq)]
enum To {
    Members,
    Render,
}

pub(crate) struct Scan<'a> {
    pub src: &'a str,
    pub pos: usize,
    pub members: Vec<Tok<'a>>,
    pub render: Vec<Tok<'a>>,
    pub tags: Vec<Tag>,
    /// Token delle direttive su una riga (`@using`, `@inherits`, `@inject`...), fuori dai membri.
    pub head: Vec<Tok<'a>>,
    /// Direttive: parola e token in `head`.
    pub directives: Vec<(&'a str, u32, u32)>,
    open: Vec<u32>,
    to: To,
    /// Pagina `.cshtml`: solo lì i tag HTML hanno i tag helper come `asp-for` (REQ-541).
    pub cshtml: bool,
    /// Blocchi di codice e sezioni aperti uno dentro l'altro: oltre `MAX_DEPTH` il contenuto si salta.
    depth: u32,
    /// Ultimo `*@` del testo: un `@*` dopo non si chiude, senza cercarlo ogni volta.
    pub last_close: Option<usize>,
    /// Annullamento (REQ-570): lo controllano i lexer delle parti C# e il ciclo del markup.
    pub stop: Option<Cancel<'a>>,
    steps: u32,
}

/// Livelli di blocchi annidati letti come codice; oltre, il blocco si salta fino alla graffa che lo chiude, così la
/// pila non si esaurisce con migliaia di livelli.
const MAX_DEPTH: u32 = 256;

const CONTROL: [&str; 13] = ["if", "for", "foreach", "while", "switch", "do", "try", "using", "lock", "code", "functions", "section", "else"];
const LINE: [&str; 17] = [
    "using", "inject", "inherits", "page", "implements", "namespace", "layout", "typeparam", "attribute", "model", "rendermode",
    "preservewhitespace", "addTagHelper", "removeTagHelper", "tagHelperPrefix", "inherits", "rendermode",
];
const VOID: [&str; 13] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

fn word_at(s: &str) -> &str {
    let n = s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len());
    &s[..n]
}

impl<'a> Scan<'a> {
    pub fn new(src: &'a str, cshtml: bool) -> Self {
        Scan { src, pos: 0, members: vec![], render: vec![], tags: vec![], head: vec![], directives: vec![], open: vec![], to: To::Render, cshtml, depth: 0, last_close: src.rfind("*@"), stop: None, steps: 0 }
    }

    /// Lo stesso lettore, che si ferma con `stop`.
    pub fn until(self, stop: Option<Cancel<'a>>) -> Self {
        Scan { stop, ..self }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn out(&mut self) -> &mut Vec<Tok<'a>> {
        if self.to == To::Members { &mut self.members } else { &mut self.render }
    }

    fn synth(&mut self, t: &'static str) {
        let p = self.pos as u32;
        self.out().push(Tok { k: K::Punct, t, s: p, e: p, cond: 0 });
    }

    /// Tutto il file: markup al livello più esterno.
    pub fn run(mut self) -> Self {
        self.markup(false);
        self
    }

    /// Markup fino alla fine (`inner == false`) o fino alla chiusura dell'elemento aperto per primo.
    fn markup(&mut self, inner: bool) {
        let mut nest = 0i32;
        while self.pos < self.src.len() {
            self.steps += 1;
            if self.steps % STOP_EVERY == 0 && self.stop.is_some_and(|stop| stop()) {
                self.pos = self.src.len();
                return;
            }
            let r = self.rest();
            if r.starts_with("<!--") {
                self.pos += r.find("-->").map_or(r.len(), |i| i + 3);
            } else if r.starts_with("@*") {
                self.pos += r.find("*@").map_or(r.len(), |i| i + 2);
            } else if r.starts_with('<') && r[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') {
                let closing = r.starts_with("</");
                let (self_closing, name) = self.tag(closing);
                if closing {
                    nest -= 1;
                } else if !self_closing && !VOID.contains(&name.to_ascii_lowercase().as_str()) {
                    nest += 1;
                }
                if name == "text" && !closing && !self_closing {
                    // `<text>` non è un elemento: il suo contenuto è markup.
                }
                if inner && nest <= 0 {
                    return;
                }
            } else if r.starts_with('}') && inner && nest == 0 {
                return;
            } else if r.starts_with("@@") {
                // `@@` è una `@` scritta, anche dopo una lettera: `test@@nome` non è codice.
                self.pos += 2;
            } else if r.starts_with('@') {
                let prev = self.src[..self.pos].chars().last();
                if prev.is_some_and(|c| c.is_alphanumeric()) && !r[1..].starts_with('(') {
                    // Un indirizzo email non è codice; `ID@(numero)` sì.
                    self.pos += 1;
                } else {
                    self.pos += 1;
                    self.transition(true);
                }
            } else {
                self.pos += r.chars().next().map_or(1, char::len_utf8);
            }
        }
    }

    /// Dopo una `@`. `in_markup` vale nel markup, dove sono ammesse direttive e blocchi.
    fn transition(&mut self, in_markup: bool) {
        let r = self.rest();
        if r.starts_with('@') {
            self.pos += 1;
            return;
        }
        if r.starts_with('*') {
            self.pos += r.find("*@").map_or(r.len(), |i| i + 2);
            return;
        }
        if r.starts_with(':') && in_markup {
            self.pos += r.find('\n').unwrap_or(r.len());
            return;
        }
        if r.starts_with('{') {
            self.code_block(To::Render);
            return;
        }
        if r.starts_with('(') {
            self.explicit();
            return;
        }
        let w = word_at(r);
        if in_markup && LINE.contains(&w) && !(w == "using" && self.rest()[w.len()..].trim_start().starts_with('(')) {
            self.directive(w);
            return;
        }
        if in_markup && CONTROL.contains(&w) {
            self.control(w);
            return;
        }
        self.implicit();
    }

    fn lexer(&self) -> Lexer<'a> {
        let mut l = Lexer::at(self.src, self.pos);
        l.stop = self.stop;
        l
    }

    /// `@nome.membro(argomenti)[indice]`, senza spazi fuori dalle parentesi.
    fn implicit(&mut self) {
        let mut l = self.lexer();
        let mut toks = vec![];
        if word_at(self.rest()) == "await" {
            toks.extend(l.next_tok());
            self.pos = l.pos;
            while self.rest().starts_with([' ', '\t']) {
                self.pos += 1;
            }
            l = self.lexer();
        }
        if !self.rest().starts_with(|c: char| c.is_alphabetic() || c == '_') {
            return;
        }
        toks.extend(l.next_tok());
        loop {
            let r = &self.src[l.pos..];
            let dotted = |p: &str| r.starts_with(p) && r[p.len()..].starts_with(|c: char| c.is_alphabetic() || c == '_');
            if dotted(".") || dotted("?.") || dotted("!.") {
                if r.starts_with('!') {
                    l.pos += 1;
                }
                toks.extend(l.next_tok());
                toks.extend(l.next_tok());
            } else if r.starts_with('(') || r.starts_with('[') || r.starts_with("?[") {
                if r.starts_with('?') {
                    l.pos += 1;
                }
                let mut depth = 0;
                while let Some(t) = l.next_tok() {
                    toks.push(t);
                    if t.k == K::Punct && matches!(t.t, "(" | "[") {
                        depth += 1;
                    } else if t.k == K::Punct && matches!(t.t, ")" | "]") {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
            } else {
                break;
            }
        }
        self.pos = l.pos;
        self.out().extend(toks);
        self.synth(";");
    }

    /// `@( ... )`.
    fn explicit(&mut self) {
        let mut l = self.lexer();
        let mut depth = 0;
        let mut toks = vec![];
        while let Some(t) = l.next_tok() {
            if t.k == K::Punct && t.t == "(" {
                depth += 1;
            } else if t.k == K::Punct && t.t == ")" {
                depth -= 1;
            }
            toks.push(t);
            if depth == 0 {
                break;
            }
        }
        self.pos = l.pos;
        self.out().extend(toks);
        self.synth(";");
    }

    /// Direttiva su una riga: il testo fino a fine riga, in `head`.
    fn directive(&mut self, w: &'a str) {
        self.pos += w.len();
        let end = self.rest().find('\n').map_or(self.src.len(), |i| self.pos + i);
        let line = &self.src[..end];
        let from = self.head.len() as u32;
        let mut l = Lexer::at(line, self.pos);
        while let Some(t) = l.next_tok() {
            self.head.push(t);
        }
        let to = self.head.len() as u32;
        self.head.push(Tok { k: K::Punct, t: ";", s: end as u32, e: end as u32, cond: 0 });
        self.pos = end;
        self.directives.push((w, from, to));
    }

    /// `@if (...) { ... } else { ... }`, `@foreach`, `@code { ... }` e gli altri blocchi.
    fn control(&mut self, w: &str) {
        let member = matches!(w, "code" | "functions");
        if member {
            self.pos += w.len();
            let saved = self.to;
            self.to = To::Members;
            self.skip_space();
            if self.rest().starts_with('{') {
                self.code_block(To::Members);
            }
            self.to = saved;
            return;
        }
        if w == "section" {
            // `@section Nome { markup }`; senza graffa la sezione finisce lì.
            self.pos += w.len();
            let Some(brace) = self.rest().find('{') else {
                self.pos = self.src.len();
                return;
            };
            self.pos += brace;
            if self.depth >= MAX_DEPTH {
                self.skip_block();
                return;
            }
            self.pos += 1;
            self.depth += 1;
            self.markup(true);
            self.depth -= 1;
            if self.rest().starts_with('}') {
                self.pos += 1;
            }
            return;
        }
        // Intestazione e blocchi seguono le regole del C#: si leggono come un blocco unico.
        self.statement();
    }

    fn skip_space(&mut self) {
        while self.rest().starts_with(char::is_whitespace) {
            self.pos += self.rest().chars().next().map_or(1, char::len_utf8);
        }
    }

    /// Un'istruzione C# che inizia nel markup, con i suoi blocchi e i rami `else`, `catch`, `finally`, `while`.
    fn statement(&mut self) {
        let mut l = self.lexer();
        let mut toks = vec![];
        // Intestazione fino alla prima graffa fuori dalle parentesi.
        let mut parens = 0i32;
        while let Some(t) = l.next_tok() {
            if t.k == K::Punct && matches!(t.t, "(" | "[") {
                parens += 1;
            } else if t.k == K::Punct && matches!(t.t, ")" | "]") {
                parens -= 1;
            }
            if t.k == K::Punct && t.t == "{" && parens <= 0 {
                self.out().extend(toks.drain(..));
                self.pos = t.s as usize;
                self.code_block(self.to);
                // Ramo successivo dello stesso costrutto.
                let save = self.pos;
                self.skip_space();
                let w = word_at(self.rest().strip_prefix('@').unwrap_or(self.rest()));
                if matches!(w, "else" | "catch" | "finally" | "while") {
                    if self.rest().starts_with('@') {
                        self.pos += 1;
                    }
                    l = self.lexer();
                    continue;
                }
                self.pos = save;
                return;
            }
            toks.push(t);
            if t.k == K::Punct && t.t == ";" && parens <= 0 {
                break;
            }
        }
        self.pos = l.pos;
        self.out().extend(toks);
    }

    /// Blocco `{ ... }` di codice C#: il markup al suo interno resta markup, le sue parti C# diventano token.
    /// Le graffe di `@{ ... }` non si scrivono: le variabili dichiarate dentro restano visibili nel resto della pagina.
    fn code_block(&mut self, to: To) {
        if self.depth >= MAX_DEPTH {
            self.skip_block();
            return;
        }
        self.depth += 1;
        self.code_block_inner(to);
        self.depth -= 1;
    }

    /// Blocco oltre `MAX_DEPTH`, da `{`: si salta fino alla graffa che lo chiude e il contenuto non è codice.
    fn skip_block(&mut self) {
        self.pos = attr::block_end(self.src, self.pos);
    }

    fn code_block_inner(&mut self, to: To) {
        let saved = self.to;
        self.to = to;
        let raw = self.src[..self.pos].trim_end().ends_with('@');
        let keep_braces = !raw && to == To::Render;
        let mut l = self.lexer();
        let mut depth = 0usize;
        // Parentesi tonde e quadre aperte: dentro non c'è mai markup, per esempio in `if (Get()<conta)`.
        let mut parens = 0usize;
        let mut stmt_start = true;
        loop {
            let before = l.pos;
            // Markup dentro il codice: `<tag` all'inizio di un'istruzione, `@<tag`, `@:` testo.
            let mut probe = l.clone_at(before);
            let Some(t) = probe.next_tok() else { break };
            let at = t.s as usize;
            let r = &self.src[at..];
            let tag_start = r.starts_with('<') && r[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '!');
            if depth > 0 && (stmt_start && parens == 0 && tag_start || r.starts_with("@<") || r.starts_with("@:")) {
                self.pos = at + usize::from(r.starts_with('@'));
                if self.rest().starts_with(':') {
                    self.pos += self.rest().find('\n').unwrap_or(self.rest().len());
                } else {
                    let member = self.to == To::Members;
                    if member {
                        self.synth("(");
                    }
                    self.markup(true);
                    if member {
                        self.synth(")");
                    } else {
                        self.synth(";");
                    }
                }
                l = self.lexer();
                stmt_start = true;
                continue;
            }
            if r.starts_with("@*") {
                l.pos = at + r.find("*@").map_or(r.len(), |i| i + 2);
                continue;
            }
            l = probe;
            if t.k == K::Punct && t.t == "@" {
                // `@` davanti a una parola chiave nel codice: si ignora.
                continue;
            }
            if t.k == K::Punct && t.t == "{" {
                depth += 1;
                if depth == 1 {
                    if keep_braces {
                        self.out().push(t);
                    }
                    stmt_start = true;
                    continue;
                }
            } else if t.k == K::Punct && t.t == "}" {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if keep_braces {
                        self.out().push(t);
                    }
                    self.pos = l.pos;
                    break;
                }
            }
            if t.k == K::Punct && matches!(t.t, "(" | "[") {
                parens += 1;
            } else if t.k == K::Punct && matches!(t.t, ")" | "]") {
                parens = parens.saturating_sub(1);
            }
            // Una `)` non apre un'istruzione: `Get() <conta` è un confronto.
            stmt_start = t.k == K::Punct && matches!(t.t, ";" | "{" | "}" | ":") || t.is("else") || t.is("do");
            self.out().push(t);
        }
        self.to = saved;
        if self.pos < l.pos {
            self.pos = l.pos;
        }
    }

    /// Tag in `self.pos` (su `<`): nome, attributi e valori. Restituisce se si chiude da solo e il nome.
    fn tag(&mut self, closing: bool) -> (bool, String) {
        self.pos += if closing { 2 } else { 1 };
        let name_pos = self.pos;
        let n = self.rest().find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | ':'))).unwrap_or(self.rest().len());
        let name = self.rest()[..n].to_string();
        self.pos += n;
        let component = name.starts_with(|c: char| c.is_uppercase()) || name.contains('.');
        if closing {
            if component {
                // Chiusura: si risale fino al tag con lo stesso nome.
                if let Some(k) = self.open.iter().rposition(|&i| self.tags[i as usize].name == name) {
                    let id = self.open[k];
                    self.tags[id as usize].close = name_pos as u32;
                    self.open.truncate(k);
                }
            }
            self.pos += self.rest().find('>').map_or(self.rest().len(), |i| i + 1);
            return (false, name);
        }
        let id = component.then(|| {
            let parent = self.open.last().copied().unwrap_or(NONE);
            self.tags.push(Tag { name: name.clone(), pos: name_pos as u32, close: NONE, parent, attrs: vec![] });
            (self.tags.len() - 1) as u32
        });
        let self_closing = self.attributes(id);
        if let Some(id) = id.filter(|_| !self_closing) {
            self.open.push(id);
        }
        (self_closing, name)
    }
}

#[path = "razor_attr.rs"]
mod attr;
