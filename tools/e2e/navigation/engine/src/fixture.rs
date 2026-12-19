//! Casi del progetto finto (REQ-581, REQ-583, REQ-584): ogni caso è un commento sulla riga del nome,
//! `// vai Nome: atteso` in C# o `@* vai Nome: atteso *@` in Razor; `vai sotto` vale per la riga dopo (direttive
//! Razor, che non ammettono commenti sulla stessa riga) e `Nome#2` per la seconda volta che il nome compare.
//! L'atteso è `certo percorso:riga, ...`, `possibile percorso:riga, ...`, `nessuno: messaggio` o `dichiarazione`.
//! `utilizzi` al posto di `vai` prova gli utilizzi (Alt+F7): l'atteso è `certo percorso:riga, ...; possibile ...`,
//! `nessuno: messaggio`, oppure `scelta ...` con le dichiarazioni da scegliere prima della ricerca.
//! `madre` (Ctrl+U) e `derivate` (Ctrl+Alt+B) al posto di `vai` provano la gerarchia, con l'atteso come per `vai` ma
//! con `percorso:riga:colonna`, perché più tipi possono stare sulla stessa riga.
//! I file `*.unsaved` valgono come il testo non salvato di una scheda con il percorso senza `.unsaved` (REQ-515).
use fantino_core::nav::{Index, Lookup, Usages};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Declaration,
    Usages,
    Bases,
    Derived,
}

struct Case {
    path: String,
    line: u32,
    column: u32,
    name: String,
    expected: String,
    mode: Mode,
}

/// Esegue i casi e restituisce quanti sono sbagliati.
pub fn run(root: &Path) -> usize {
    let listed = fantino_core::files::list(root);
    let idx = Index::build(root, &listed, &|| false, &|_, _| {}).unwrap();
    let mut unsaved = HashMap::new();
    for rel in &listed {
        if let Some(path) = rel.strip_suffix(".unsaved") {
            unsaved.insert(path.to_string(), std::fs::read_to_string(root.join(rel)).unwrap_or_default().replace("\r\n", "\n"));
        }
    }
    let mut cases = vec![];
    for rel in &listed {
        let path = rel.strip_suffix(".unsaved").unwrap_or(rel);
        if !(path.ends_with(".cs") || path.ends_with(".razor") || path.ends_with(".cshtml")) {
            continue;
        }
        let text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (i, row) in lines.iter().enumerate() {
            if let Some(c) = parse_case(path, &lines, i, row) {
                cases.push(c);
            }
        }
    }
    let mut wrong = 0;
    for c in &cases {
        let outcome = match c.mode {
            Mode::Usages => usages(&idx.usages(&c.path, c.line, c.column, &unsaved, &|| false, &|_| {})),
            Mode::Declaration => brief(&idx.declaration(&c.path, c.line, c.column, &unsaved)),
            Mode::Bases => brief_at(&idx.bases(&c.path, c.line, c.column, &unsaved, &|| false)),
            Mode::Derived => brief_at(&idx.derived(&c.path, c.line, c.column, &unsaved, &|| false)),
        };
        if outcome != c.expected {
            wrong += 1;
            let what = match c.mode {
                Mode::Usages => "utilizzi ",
                Mode::Bases => "madre ",
                Mode::Derived => "derivate ",
                Mode::Declaration => "",
            };
            println!("{}:{}:{} {what}`{}`\n   atteso:  {}\n   ottenuto: {outcome}", c.path, c.line, c.column, c.name, c.expected);
        }
    }
    let n = cases.iter().filter(|c| c.mode == Mode::Usages).count();
    let h = cases.iter().filter(|c| matches!(c.mode, Mode::Bases | Mode::Derived)).count();
    println!("Progetto finto: {} casi, di cui {n} di utilizzi e {h} di gerarchia, {} giusti, {wrong} sbagliati.", cases.len(), cases.len() - wrong);
    wrong
}

fn parse_case(rel: &str, lines: &[&str], i: usize, row: &str) -> Option<Case> {
    let marks = [
        ("// vai ", Mode::Declaration),
        ("@* vai ", Mode::Declaration),
        ("// utilizzi ", Mode::Usages),
        ("@* utilizzi ", Mode::Usages),
        ("// madre ", Mode::Bases),
        ("@* madre ", Mode::Bases),
        ("// derivate ", Mode::Derived),
        ("@* derivate ", Mode::Derived),
    ];
    let (at, mode) = marks.iter().find_map(|&(m, u)| row.find(m).map(|p| ((p, p + m.len()), u)))?;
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
    Some(Case { path: rel.to_string(), line: n as u32 + 1, column, name: name.to_string(), expected: expected.to_string(), mode })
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

/// Come `brief`, con la colonna dei risultati.
fn brief_at(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let t: Vec<String> = targets.iter().map(|t| format!("{}:{}:{}", t.path, t.line, t.column)).collect();
            format!("{} {}", if *certain { "certo" } else { "possibile" }, t.join(", "))
        }
        other => brief(other),
    }
}

fn usages(u: &Result<Usages, Lookup>) -> String {
    let u = match u {
        Ok(u) => u,
        Err(Lookup::None { message }) => return format!("nessuno: {message}"),
        Err(l) => return format!("scelta {}", brief(l)),
    };
    if u.targets.is_empty() {
        return format!("nessuno: {}", u.title());
    }
    let group = |certain: bool| u.targets.iter().filter(|t| t.certain == certain).map(|t| format!("{}:{}", t.path, t.line)).collect::<Vec<_>>().join(", ");
    match (u.certain, u.possible) {
        (_, 0) => format!("certo {}", group(true)),
        (0, _) => format!("possibile {}", group(false)),
        _ => format!("certo {}; possibile {}", group(true), group(false)),
    }
}
