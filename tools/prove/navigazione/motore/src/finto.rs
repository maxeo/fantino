//! Casi del progetto finto (REQ-581, REQ-583): ogni caso è un commento sulla riga del nome,
//! `// vai Nome: atteso` in C# o `@* vai Nome: atteso *@` in Razor; `vai sotto` vale per la riga dopo (direttive
//! Razor, che non ammettono commenti sulla stessa riga) e `Nome#2` per la seconda volta che il nome compare.
//! L'atteso è `certo percorso:riga, ...`, `possibile percorso:riga, ...`, `nessuno: messaggio` o `dichiarazione`.
use fantino_core::nav::{Index, Lookup};
use std::collections::HashMap;
use std::path::Path;

struct Caso {
    path: String,
    line: u32,
    column: u32,
    name: String,
    atteso: String,
}

/// Esegue i casi e restituisce quanti sono sbagliati.
pub fn esegui(root: &Path) -> usize {
    let elenco = fantino_core::files::list(root);
    let idx = Index::build(root, &elenco, &|| false, &|_, _| {}).unwrap();
    let mut casi = vec![];
    for rel in &elenco {
        if !(rel.ends_with(".cs") || rel.ends_with(".razor") || rel.ends_with(".cshtml")) {
            continue;
        }
        let testo = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        let righe: Vec<&str> = testo.lines().collect();
        for (i, riga) in righe.iter().enumerate() {
            if let Some(c) = caso(rel, &righe, i, riga) {
                casi.push(c);
            }
        }
    }
    let vuoto = HashMap::new();
    let mut sbagliati = 0;
    for c in &casi {
        let esito = breve(&idx.declaration(&c.path, c.line, c.column, &vuoto));
        if esito != c.atteso {
            sbagliati += 1;
            println!("{}:{}:{} `{}`\n   atteso:  {}\n   ottenuto: {esito}", c.path, c.line, c.column, c.name, c.atteso);
        }
    }
    println!("Progetto finto: {} casi, {} giusti, {sbagliati} sbagliati.", casi.len(), casi.len() - sbagliati);
    sbagliati
}

fn caso(rel: &str, righe: &[&str], i: usize, riga: &str) -> Option<Caso> {
    let at = riga.find("// vai ").map(|p| (p, p + 7)).or_else(|| riga.find("@* vai ").map(|p| (p, p + 7)))?;
    let resto = riga[at.1..].trim_end().trim_end_matches("*@").trim_end();
    let (sotto, resto) = match resto.strip_prefix("sotto ") {
        Some(r) => (true, r),
        None => (false, resto),
    };
    let (nome, atteso) = resto.split_once(": ")?;
    let (nome, volta) = match nome.split_once('#') {
        Some((n, k)) => (n, k.parse::<usize>().ok()?),
        None => (nome, 1),
    };
    let (n, testo) = if sotto { (i + 1, *righe.get(i + 1)?) } else { (i, &riga[..at.0]) };
    let byte = parola(testo, nome, volta)?;
    let column = testo[..byte].encode_utf16().count() as u32 + 1;
    Some(Caso { path: rel.to_string(), line: n as u32 + 1, column, name: nome.to_string(), atteso: atteso.to_string() })
}

/// Byte della `volta`-esima occorrenza di `nome` come parola intera.
fn parola(testo: &str, nome: &str, volta: usize) -> Option<usize> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    testo
        .match_indices(nome)
        .filter(|&(p, _)| !testo[..p].chars().next_back().is_some_and(ident) && !testo[p + nome.len()..].chars().next().is_some_and(ident))
        .nth(volta - 1)
        .map(|(p, _)| p)
}

fn breve(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let t: Vec<String> = targets.iter().map(|t| format!("{}:{}", t.path, t.line)).collect();
            format!("{} {}", if *certain { "certo" } else { "possibile" }, t.join(", "))
        }
        Lookup::Declaration { .. } => "dichiarazione".into(),
        Lookup::None { message } => format!("nessuno: {message}"),
    }
}
