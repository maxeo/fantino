//! Tipi scritti nel codice: riconoscimento nei token e forma normalizzata salvata nell'indice.
use super::lex::{K, Tok, is_predefined, tokens};

/// Fine (esclusa) di un tipo che inizia in `i`, se c'è.
pub(crate) fn parse_type(toks: &[Tok], i: usize) -> Option<usize> {
    let mut j = i;
    if toks.get(j)?.is("ref") {
        j += 1;
        if toks.get(j)?.is("readonly") {
            j += 1;
        }
    }
    if toks.get(j).is_some_and(|t| t.is("scoped") && toks.get(j + 1).is_some_and(|n| n.ident() || n.k == K::Kw)) {
        j += 1;
    }
    let t = toks.get(j)?;
    j = if t.is("(") {
        tuple(toks, j)?
    } else if t.k == K::Kw && is_predefined(t.t) {
        j + 1
    } else if t.ident() {
        qualified(toks, j)?
    } else {
        return None;
    };
    // Suffissi: nullable, puntatore, array.
    loop {
        match toks.get(j).map(|t| t.t) {
            Some("?") if !toks.get(j + 1).is_some_and(|n| n.is(":") || n.is("?") || n.k == K::Num) => j += 1,
            Some("*") => j += 1,
            Some("[") if toks.get(j + 1).is_some_and(|n| n.is("]") || n.is(",")) => {
                j += 1;
                while toks.get(j).is_some_and(|t| t.is(",")) {
                    j += 1;
                }
                if !toks.get(j)?.is("]") {
                    return None;
                }
                j += 1;
            }
            _ => return Some(j),
        }
    }
}

/// `(int a, string b)`: almeno due elementi.
fn tuple(toks: &[Tok], i: usize) -> Option<usize> {
    let mut j = i + 1;
    let mut n = 0;
    loop {
        j = parse_type(toks, j)?;
        if toks.get(j).is_some_and(|t| t.ident()) {
            j += 1;
        }
        n += 1;
        match toks.get(j)?.t {
            "," => j += 1,
            ")" if n >= 2 => return Some(j + 1),
            _ => return None,
        }
    }
}

/// `global::A.B<C>.D`.
fn qualified(toks: &[Tok], i: usize) -> Option<usize> {
    let mut j = i;
    if toks.get(j)?.is("global") && toks.get(j + 1).is_some_and(|t| t.is("::")) {
        j += 2;
    }
    loop {
        if !toks.get(j)?.ident() {
            return None;
        }
        j += 1;
        if toks.get(j).is_some_and(|t| t.is("<")) {
            // `a < b` non è un generico: il tipo finisce prima di `<`.
            match type_args(toks, j) {
                Some(e) => j = e,
                None => return Some(j),
            }
        }
        if toks.get(j).is_some_and(|t| t.is(".") || t.is("::")) && toks.get(j + 1).is_some_and(|t| t.ident()) {
            j += 1;
        } else {
            return Some(j);
        }
    }
}

/// `<A, B>` o `<,>`: fine dopo `>`.
pub(crate) fn type_args(toks: &[Tok], i: usize) -> Option<usize> {
    let mut j = i + 1;
    if toks.get(j)?.is(">") {
        return Some(j + 1);
    }
    if toks.get(j)?.is(",") {
        while toks.get(j)?.is(",") {
            j += 1;
        }
        return toks.get(j)?.is(">").then_some(j + 1);
    }
    loop {
        // Gli attributi sui parametri di tipo (`[In] T`) e la varianza compaiono solo nelle dichiarazioni.
        while toks.get(j).is_some_and(|t| t.is("in") || t.is("out")) {
            j += 1;
        }
        while toks.get(j).is_some_and(|t| t.is("[")) {
            let c = super::lex::matching(toks, j);
            if !toks.get(c + 1).is_some_and(|t| t.ident()) {
                return None;
            }
            j = c + 1;
        }
        j = parse_type(toks, j)?;
        match toks.get(j)?.t {
            "," => j += 1,
            ">" => return Some(j + 1),
            _ => return None,
        }
    }
}

/// In un'espressione, `<...>` dopo un nome è un generico solo se dopo `>` viene un simbolo che non può seguire un
/// confronto, come fa il compilatore C#.
pub(crate) fn generic_in_expr(toks: &[Tok], i: usize) -> Option<usize> {
    let end = type_args(toks, i)?;
    let ok = match toks.get(end) {
        None => true,
        Some(t) => {
            matches!(t.t, "(" | ")" | "]" | "}" | ":" | ";" | "," | "." | "?" | "==" | "!=" | "|" | "^" | "&&" | "||" | "&" | "?." | "[" | "=>" | ">")
                && t.k == K::Punct
                || t.is("is") || t.is("as")
        }
    };
    ok.then_some(end)
}

/// Vero se il token può iniziare l'operando di un cast `(Tipo)x`.
pub(crate) fn cast_operand(t: &Tok) -> bool {
    t.ident()
        || matches!(t.k, K::Num | K::Str | K::Char)
        || t.k == K::Kw && matches!(t.t, "null" | "true" | "false" | "this" | "base" | "new" | "default" | "typeof" | "sizeof" | "checked" | "unchecked" | "stackalloc")
        || t.k == K::Punct && matches!(t.t, "(" | "!" | "~" | "@")
}

/// Testo normalizzato di un tipo: i token uniti senza spazi, senza `global::` e senza `ref`.
pub(crate) fn text(toks: &[Tok], from: usize, to: usize) -> String {
    let mut s = String::new();
    let mut j = from;
    while j < to {
        let t = &toks[j];
        if t.is("global") && toks.get(j + 1).is_some_and(|n| n.is("::")) {
            j += 2;
            continue;
        }
        if (t.is("ref") || t.is("readonly") || t.is("scoped")) && s.is_empty() {
            j += 1;
            continue;
        }
        // Due parole di seguito, come in una tupla con nomi, restano separate da uno spazio.
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        if word(s.chars().last()) && word(t.t.chars().next()) {
            s.push(' ');
        }
        s.push_str(if t.is("::") { "." } else { t.t });
        j += 1;
    }
    s
}

/// Un tipo letto dal suo testo normalizzato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TypeName {
    /// Parti prima del nome, per esempio `["Sistema", "Ordini"]`; ogni parte con il proprio numero di argomenti.
    pub qualifier: Vec<(String, usize)>,
    pub name: String,
    pub args: Vec<String>,
    /// `T[]`, `T*`, tupla o tipo predefinito: non ha membri del progetto.
    pub opaque: bool,
}

impl TypeName {
    pub fn arity(&self) -> usize {
        self.args.len()
    }
}

/// Legge un testo normalizzato: `A.B<C,D>?` dà qualificatore `A`, nome `B` e argomenti `C`, `D`. `T?` vale come `T`.
pub(crate) fn parse_text(text: &str) -> Option<TypeName> {
    let toks = tokens(text);
    let first = toks.first()?;
    if first.k == K::Kw && is_predefined(first.t) || first.is("(") {
        return Some(TypeName { qualifier: vec![], name: first.t.to_string(), args: vec![], opaque: true });
    }
    let mut parts: Vec<(String, Vec<String>)> = vec![];
    let mut j = 0;
    while j < toks.len() {
        let t = &toks[j];
        if t.ident() {
            let mut args = vec![];
            j += 1;
            if toks.get(j).is_some_and(|t| t.is("<")) {
                let end = type_args(&toks, j)?;
                if toks[j + 1].is(",") || toks[j + 1].is(">") {
                    // `<,>`: generico senza argomenti scritti.
                    let n = toks[j + 1..end - 1].len() + 1;
                    args = vec![String::new(); if toks[j + 1].is(">") { 0 } else { n }];
                }
                let mut k = if args.is_empty() { j + 1 } else { end - 1 };
                while k < end - 1 {
                    let e = if toks[k].is(",") { k } else { parse_type(&toks, k).unwrap_or(end - 1) };
                    if e > k {
                        args.push(self::text(&toks, k, e));
                    } else {
                        // `<,>`: generico senza argomenti.
                        args.push(String::new());
                    }
                    k = e + 1;
                }
                j = end;
            }
            parts.push((t.t.to_string(), args));
            if toks.get(j).is_some_and(|t| t.is(".")) {
                j += 1;
                continue;
            }
            break;
        } else {
            return None;
        }
    }
    let rest = &toks[j..];
    let opaque = rest.iter().any(|t| t.is("[") || t.is("*"));
    let (name, args) = parts.pop()?;
    Some(TypeName { qualifier: parts.into_iter().map(|(n, a)| (n, a.len())).collect(), name, args, opaque })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_text(src: &str) -> Option<String> {
        let t = tokens(src);
        parse_type(&t, 0).map(|e| text(&t, 0, e))
    }

    #[test]
    fn recognizes_written_types() {
        assert_eq!(type_text("global::Sistema.Ordini.Ordine<int, List<string>>? x"), Some("Sistema.Ordini.Ordine<int,List<string>>?".into()));
        assert_eq!(type_text("(int a, string b) t"), Some("(int a,string b)".into()));
        assert_eq!(type_text("int[,][] m"), Some("int[,][]".into()));
        assert_eq!(type_text("ref readonly Punto p"), Some("Punto".into()));
        assert_eq!(type_text("a < b"), Some("a".into()));
        assert_eq!(type_text("= 3"), None);
    }

    #[test]
    fn reads_normalized_text() {
        let t = parse_text("Sistema.Ordini.Ordine<int,List<string>>?").unwrap();
        assert_eq!(t.name, "Ordine");
        assert_eq!(t.args, ["int", "List<string>"]);
        assert_eq!(t.qualifier, [("Sistema".into(), 0), ("Ordini".into(), 0)]);
        assert!(!t.opaque);
        assert!(parse_text("Ordine[]").unwrap().opaque);
        assert!(parse_text("int").unwrap().opaque);
        assert_eq!(parse_text("Dictionary<,>").unwrap().arity(), 2);
    }

    #[test]
    fn distinguishes_generics_from_comparisons() {
        let t = tokens("Crea<Ordine>(x)");
        assert_eq!(generic_in_expr(&t, 1), Some(4));
        let t = tokens("a < b && c > d");
        assert_eq!(generic_in_expr(&t, 1), None);
    }
}
