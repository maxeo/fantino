//! Confronto con Roslyn per gli utilizzi (REQ-584, REQ-591) e per classe madre e derivate (REQ-585).
use fantino_core::nav::{Index, Lookup, Target};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

#[derive(Deserialize, Clone, PartialEq, Eq, Hash, Debug)]
struct Pos {
    path: String,
    line: u32,
    column: u32,
}

#[derive(Deserialize)]
struct UsageCase {
    path: String,
    line: u32,
    column: u32,
    name: String,
    expected: Vec<Pos>,
}

#[derive(Deserialize)]
struct TreeCase {
    path: String,
    line: u32,
    column: u32,
    name: String,
    down: bool,
    member: bool,
    expected: Vec<Vec<Pos>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Others {
    usages: Vec<UsageCase>,
    hierarchy: Vec<TreeCase>,
    #[serde(default)]
    files: Vec<String>,
}

#[derive(Default)]
struct Counts {
    cases: usize,
    matching: usize,
    missing: usize,
}

fn pc(n: usize, d: usize) -> f64 {
    if d == 0 { 100.0 } else { n as f64 * 100.0 / d as f64 }
}

/// Esegue i casi; con `public_project` il rapporto elenca anche i casi sbagliati (REQ-586).
pub fn run(root: &Path, file: &Path, report: &Path, public_project: bool) {
    let others: Others = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let listed = fantino_core::files::list(root);
    let idx = Index::build(root, &listed, &|| false, &|_, _| {}).unwrap();
    let empty = HashMap::new();
    let mut errors = String::new();

    // Utilizzi: quanti usi del compilatore sono tra certi e possibili, quanti certi sono usi veri.
    let (mut expected_uses, mut found, mut certain, mut certain_right, mut in_tags) = (0, 0, 0, 0, 0);
    let mut lines: HashMap<String, Vec<String>> = HashMap::new();
    // I file dei progetti che la soluzione non apre (per esempio le app MAUI) il compilatore non li vede.
    let compiled: HashSet<&str> = others.files.iter().map(String::as_str).collect();
    let visible = |t: &Target| compiled.is_empty() || compiled.contains(t.path.as_str());
    let mut outside = 0;
    let mut times = vec![];
    let mut first_rows: Vec<f64> = vec![];
    let mut texts: Vec<Option<String>> = vec![None; listed.len()];
    for u in &others.usages {
        let t = Instant::now();
        let first = crate::FirstRows::new();
        let outcome = idx.usages(&u.path, u.line, u.column, &empty, &|| false, &|v| first.seen(v));
        first_rows.extend(first.ms());
        times.push((t.elapsed().as_secs_f64() * 1000.0, occurrences(root, &listed, &u.name, &mut texts)));
        let truth: HashSet<(&str, u32, u32)> = u.expected.iter().map(|p| (p.path.as_str(), p.line, p.column)).collect();
        expected_uses += truth.len();
        let targets = match outcome {
            Ok(x) => x.targets,
            Err(l) => {
                let _ = writeln!(errors, "| utilizzi | {}:{}:{} | `{}` | partenza: {} | {} usi |", u.path, u.line, u.column, u.name, brief(&l), truth.len());
                continue;
            }
        };
        let is_true = |t: &Target| truth.contains(&(t.path.as_str(), t.line, t.column));
        // I tag dei componenti non hanno righe `#line` nel codice generato: il compilatore non li riporta e restano fuori
        // dal conto dei certi.
        let targets: Vec<Target> = targets
            .into_iter()
            .filter(|t| {
                if !visible(t) {
                    outside += 1;
                    return false;
                }
                let tag = !is_true(t) && in_tag(root, &mut lines, t);
                in_tags += tag as usize;
                !tag
            })
            .collect();
        let taken: HashSet<(&str, u32, u32)> = targets.iter().filter(|t| is_true(t)).map(|t| (t.path.as_str(), t.line, t.column)).collect();
        found += taken.len();
        certain += targets.iter().filter(|t| t.certain).count();
        certain_right += targets.iter().filter(|t| t.certain && is_true(t)).count();
        let lacking: Vec<String> = u.expected.iter().filter(|p| !taken.contains(&(p.path.as_str(), p.line, p.column))).take(3).map(|p| format!("{}:{}:{}", p.path, p.line, p.column)).collect();
        let extra: Vec<String> = targets.iter().filter(|t| t.certain && !is_true(t)).take(3).map(|t| format!("{}:{}:{}", t.path, t.line, t.column)).collect();
        if !lacking.is_empty() || !extra.is_empty() {
            let _ = writeln!(errors, "| utilizzi | {}:{}:{} | `{}` | mancano {} | certi in più {} |", u.path, u.line, u.column, u.name, lacking.join(", "), extra.join(", "));
        }
    }

    // Classe madre e derivate: certi uguali al compilatore e nessun risultato giusto mancante.
    let mut counts: [Counts; 4] = Default::default();
    for a in &others.hierarchy {
        let l = if a.down { idx.derived(&a.path, a.line, a.column, &empty, &|| false) } else { idx.bases(&a.path, a.line, a.column, &empty, &|| false) };
        let targets: Vec<&Target> = match &l {
            Lookup::Found { targets, .. } => targets.iter().filter(|t| visible(t)).collect(),
            _ => vec![],
        };
        // Anche la colonna: più dichiarazioni possono stare sulla stessa riga.
        let on = |t: &Target, symbol: &Vec<Pos>| symbol.iter().any(|p| p.path == t.path && p.line == t.line && p.column == t.column);
        let certain_ok = a.expected.iter().all(|s| targets.iter().any(|t| t.certain && on(t, s))) && targets.iter().filter(|t| t.certain).all(|t| a.expected.iter().any(|s| on(t, s)));
        let lacks = a.expected.iter().any(|s| !targets.iter().any(|t| on(t, s)));
        let c = &mut counts[a.member as usize * 2 + a.down as usize];
        c.cases += 1;
        c.matching += certain_ok as usize;
        c.missing += lacks as usize;
        if !certain_ok || lacks {
            let expected_uses: Vec<String> = a.expected.iter().filter_map(|s| s.first()).map(|p| format!("{}:{}:{}", p.path, p.line, p.column)).collect();
            let direction = if a.down { "derivate" } else { "madre" };
            let _ = writeln!(errors, "| {direction} | {}:{}:{} | `{}` | {} | {} |", a.path, a.line, a.column, a.name, brief(&l), expected_uses.join(", "));
        }
    }

    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    let up_to_thousand = times.iter().filter(|t| t.1 <= 1000).map(|t| t.0).fold(0.0, f64::max);
    let (slowest, times_seen) = times.last().copied().unwrap_or_default();
    let mut out = String::new();
    if public_project {
        let _ = writeln!(out, "# Utilizzi e gerarchia: {}\n", root.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
    }
    let _ = writeln!(out, "| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |\n|---|---|---|---|---|");
    let _ = writeln!(out, "| Totale | {} | {expected_uses} | {:.1}% | {:.1}% |", others.usages.len(), pc(found, expected_uses), pc(certain_right, certain));
    let _ = writeln!(out, "\nFuori dal conto: {in_tags} utilizzi nei tag dei componenti, che il compilatore non riporta, e {outside} in file che la soluzione non compila. I nomi degli elementi di tupla non sono dichiarazioni (REQ-524): lo strumento Roslyn non li sceglie come simboli.");
    let _ = writeln!(out, "\nTempo della ricerca completa: massimo {up_to_thousand:.0} ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga {slowest:.0} ms, per un nome che compare {times_seen} volte; {}.\n", crate::first_rows_text(first_rows, "le prime righe arrivano al più dopo"));
    let _ = writeln!(out, "| Gerarchia | Casi | Certi uguali al compilatore | Con un risultato giusto mancante |\n|---|---|---|---|");
    for (i, name) in ["Tipi, Ctrl+U", "Tipi, Ctrl+Alt+B", "Membri, Ctrl+U", "Membri, Ctrl+Alt+B"].iter().enumerate() {
        let c = &counts[i];
        let _ = writeln!(out, "| {name} | {} | {:.1}% | {:.1}% |", c.cases, pc(c.matching, c.cases), pc(c.missing, c.cases));
    }
    let total = counts.iter().fold(Counts::default(), |a, c| Counts { cases: a.cases + c.cases, matching: a.matching + c.matching, missing: a.missing + c.missing });
    let _ = writeln!(out, "| Totale | {} | {:.1}% | {:.1}% |", total.cases, pc(total.matching, total.cases), pc(total.missing, total.cases));
    print!("{out}");
    if public_project {
        let _ = writeln!(out, "\n## Casi sbagliati\n\n| Comando | Posizione | Nome | Fantino | Compilatore |\n|---|---|---|---|---|\n{errors}");
    }
    std::fs::write(report, out).unwrap();
}

fn brief(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let t: Vec<String> = targets.iter().take(4).map(|t| format!("{}:{}", t.path, t.line)).collect();
            let others = if targets.len() > 4 { format!(" +{}", targets.len() - 4) } else { String::new() };
            format!("{} {}{others}", if *certain { "certo" } else { "possibile" }, t.join(", "))
        }
        Lookup::Declaration { .. } => "dichiarazione".into(),
        Lookup::None { message } => format!("nessuno: {message}"),
    }
}

/// Vero se l'utilizzo è il nome di un tag Razor.
fn in_tag(root: &Path, lines: &mut HashMap<String, Vec<String>>, t: &Target) -> bool {
    if !(t.path.ends_with(".razor") || t.path.ends_with(".cshtml")) {
        return false;
    }
    let l = lines.entry(t.path.clone()).or_insert_with(|| std::fs::read_to_string(root.join(&t.path)).unwrap_or_default().lines().map(String::from).collect());
    let Some(line) = l.get(t.line as usize - 1) else { return false };
    let before: String = line.encode_utf16().take(t.column as usize - 1).map(|u| char::from_u32(u as u32).unwrap_or(' ')).collect();
    tag_before(&before)
}

/// Vero se il testo prima di un nome apre un tag: `</`, che in C# non compare, o `<` non attaccato a un nome. Nel codice
/// C# un nome subito dopo `<` è un argomento di tipo, come in `Get<Ordine>()` o `List<Ordine>`: il `<` segue il nome del
/// generico. Un tag di apertura attaccato a una parola del markup conta come codice: così un risultato sbagliato non
/// esce mai dal conto.
fn tag_before(before: &str) -> bool {
    if before.ends_with("</") {
        return true;
    }
    before.strip_suffix('<').is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
}

#[cfg(test)]
mod tests {
    use super::tag_before;

    #[test]
    fn tags_and_type_arguments() {
        for tag in ["<", "</", "    <", "@if (x) { <", "@<", "<span>Totale: <", "<div><", "<MudRadio>A</"] {
            assert!(tag_before(tag), "{tag}");
        }
        for code in ["    var x = Get<", "    List<", "    private Task<List<", "    a<", "Name", "    x < "] {
            assert!(!tag_before(code), "{code}");
        }
    }
}

/// Volte in cui il nome compare come parola intera nei file C# e Razor (REQ-591).
fn occurrences(root: &Path, listed: &[String], name: &str, texts: &mut [Option<String>]) -> usize {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut n = 0;
    for (i, rel) in listed.iter().enumerate() {
        if !(rel.ends_with(".cs") || rel.ends_with(".razor") || rel.ends_with(".cshtml")) {
            continue;
        }
        let t = texts[i].get_or_insert_with(|| std::fs::read_to_string(root.join(rel)).unwrap_or_default());
        n += t.match_indices(name).filter(|&(p, _)| !t[..p].chars().next_back().is_some_and(ident) && !t[p + name.len()..].chars().next().is_some_and(ident)).count();
    }
    n
}
