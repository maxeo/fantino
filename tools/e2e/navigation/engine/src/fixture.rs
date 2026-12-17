//! Casi del progetto finto (REQ-581, REQ-583): ogni caso è un commento sulla riga del nome,
//! `// vai Nome: atteso` in C# o `@* vai Nome: atteso *@` in Razor; `vai sotto` vale per la riga dopo (direttive
//! Razor, che non ammettono commenti sulla stessa riga) e `Nome#2` per la seconda volta che il nome compare.
//! L'atteso è `certo percorso:riga, ...`, `possibile percorso:riga, ...`, `nessuno: messaggio` o `dichiarazione`.
use fantino_core::nav::{Index, Lookup};
use std::collections::HashMap;
use std::path::Path;

struct Case {
    path: String,
    line: u32,
    column: u32,
    name: String,
    expected: String,
}

/// Esegue i casi e restituisce quanti sono sbagliati.
pub fn run(root: &Path) -> usize {
    let listed = fantino_core::files::list(root);
    let idx = Index::build(root, &listed, &|| false, &|_, _| {}).unwrap();
    let mut cases = vec![];
    for rel in &listed {
        if !(rel.ends_with(".cs") || rel.ends_with(".razor") || rel.ends_with(".cshtml")) {
            continue;
        }
        let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (i, row) in lines.iter().enumerate() {
            if let Some(c) = parse_case(rel, &lines, i, row) {
                cases.push(c);
            }
        }
    }
    let empty = HashMap::new();
    let mut wrong = 0;
    for c in &cases {
        let outcome = brief(&idx.declaration(&c.path, c.line, c.column, &empty));
        if outcome != c.expected {
            wrong += 1;
            println!("{}:{}:{} `{}`\n   atteso:  {}\n   ottenuto: {outcome}", c.path, c.line, c.column, c.name, c.expected);
        }
    }
    println!("Progetto finto: {} casi, {} giusti, {wrong} sbagliati.", cases.len(), cases.len() - wrong);
    wrong
}

fn parse_case(rel: &str, lines: &[&str], i: usize, row: &str) -> Option<Case> {
    let at = row.find("// vai ").map(|p| (p, p + 7)).or_else(|| row.find("@* vai ").map(|p| (p, p + 7)))?;
    let rest = row[at.1..].trim_end().trim_end_matches("*@").trim_end();
    let (below, rest) = match rest.strip_prefix("sotto ") {
        Some(r) => (true, r),
        None => (false, rest),
    };
    let (name, expected) = rest.split_once(": ")?;
    let (name, nth) = match name.split_once('#') {
        Some((n, k)) => (n, k.parse::<usize>().ok()?),
        None => (name, 1),
    };
    let (n, text) = if below { (i + 1, *lines.get(i + 1)?) } else { (i, &row[..at.0]) };
    let byte = word(text, name, nth)?;
    let column = text[..byte].encode_utf16().count() as u32 + 1;
    Some(Case { path: rel.to_string(), line: n as u32 + 1, column, name: name.to_string(), expected: expected.to_string() })
}

/// Byte della `nth`-esima occorrenza di `name` come parola intera.
fn word(text: &str, name: &str, nth: usize) -> Option<usize> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    text
        .match_indices(name)
        .filter(|&(p, _)| !text[..p].chars().next_back().is_some_and(ident) && !text[p + name.len()..].chars().next().is_some_and(ident))
        .nth(nth - 1)
        .map(|(p, _)| p)
}

fn brief(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let t: Vec<String> = targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect();
            format!("{} {}", if *certain { "certo" } else { "possibile" }, t.join(", "))
        }
        Lookup::Declaration { .. } => "dichiarazione".into(),
        Lookup::None { message } => format!("nessuno: {message}"),
    }
}
