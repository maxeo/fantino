//! Confronto con le risposte di Roslyn (REQ-582, REQ-583, REQ-586, REQ-590): giusti, sbagliati certi, mancati.
use fantino_core::nav::{Index, Lookup};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

#[derive(Deserialize, Clone, PartialEq, Debug)]
struct Pos {
    path: String,
    line: u32,
    column: u32,
}

#[derive(Deserialize)]
struct Case {
    path: String,
    line: u32,
    column: u32,
    name: String,
    razor: bool,
    expected: Vec<Pos>,
}

#[derive(Default)]
struct Counts {
    total: usize,
    right: usize,
    certain_wrong: usize,
    possible_wrong: usize,
    missed: usize,
    certain: usize,
}

impl Counts {
    fn row(&self, name: &str) -> String {
        let p = |n: usize| if self.total == 0 { 0.0 } else { n as f64 * 100.0 / self.total as f64 };
        format!(
            "| {name} | {} | {:.1}% | {:.1}% | {:.1}% | {:.1}% | {:.1}% |",
            self.total,
            p(self.right),
            p(self.certain_wrong),
            p(self.possible_wrong),
            p(self.missed),
            p(self.certain)
        )
    }
}

enum Verdict {
    Right,
    CertainWrong,
    PossibleWrong,
    Missed,
}

/// Esito di un caso come in REQ-582: le parti di un simbolo contano come lo stesso risultato.
fn judge(l: &Lookup, expected_uses: &[Pos]) -> (Verdict, bool) {
    let inside = |path: &str, line: u32| expected_uses.iter().any(|a| a.path == path && a.line == line);
    match l {
        Lookup::Found { certain: true, targets, .. } => {
            if targets.iter().all(|t| inside(&t.path, t.line)) { (Verdict::Right, true) } else { (Verdict::CertainWrong, true) }
        }
        Lookup::Found { targets, .. } => {
            let ok = targets.iter().any(|t| inside(&t.path, t.line)) && targets.len() <= 5;
            (if ok { Verdict::Right } else { Verdict::PossibleWrong }, false)
        }
        Lookup::Declaration { .. } => (Verdict::CertainWrong, true),
        Lookup::None { .. } => (Verdict::Missed, false),
    }
}

fn brief(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, reason, .. } => {
            let t: Vec<String> = targets.iter().take(4).map(|t| format!("{}:{}", t.path, t.line)).collect();
            let others = if targets.len() > 4 { format!(" +{}", targets.len() - 4) } else { String::new() };
            format!("{} {}{others}{}", if *certain { "certo" } else { "possibile" }, t.join(", "), reason.as_ref().map(|r| format!(" ({r})")).unwrap_or_default())
        }
        Lookup::Declaration { .. } => "dichiarazione".into(),
        Lookup::None { message } => format!("assente: {message}"),
    }
}

/// Esegue i casi; con `public_project` il rapporto contiene anche l'elenco dei casi sbagliati e mancati (REQ-586).
pub fn run(root: &Path, cases: &Path, report: &Path, public_project: bool) {
    let cases: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(cases).unwrap()).unwrap();
    let listed = fantino_core::files::list(root);
    let idx = Index::build(root, &listed, &|| false, &|_, _| {}).unwrap();
    let empty = HashMap::new();
    let (mut cs, mut rz) = (Counts::default(), Counts::default());
    let mut errors = String::new();
    let mut times = vec![];
    for c in &cases {
        let t = Instant::now();
        let l = idx.declaration(&c.path, c.line, c.column, &empty);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        let (outcome, is_certain) = judge(&l, &c.expected);
        let counts = if c.razor { &mut rz } else { &mut cs };
        counts.total += 1;
        counts.certain += is_certain as usize;
        let label = match outcome {
            Verdict::Right => {
                counts.right += 1;
                continue;
            }
            Verdict::CertainWrong => {
                counts.certain_wrong += 1;
                "sbagliato certo"
            }
            Verdict::PossibleWrong => {
                counts.possible_wrong += 1;
                "sbagliato possibile"
            }
            Verdict::Missed => {
                counts.missed += 1;
                "mancato"
            }
        };
        let expected: Vec<String> = c.expected.iter().map(|p| format!("{}:{}", p.path, p.line)).collect();
        let _ = writeln!(errors, "| {label} | {}:{}:{} | `{}` | {} | {} |", c.path, c.line, c.column, c.name, brief(&l), expected.join(", "));
    }
    let mut all = Counts::default();
    for c in [&cs, &rz] {
        all.total += c.total;
        all.right += c.right;
        all.certain_wrong += c.certain_wrong;
        all.possible_wrong += c.possible_wrong;
        all.missed += c.missed;
        all.certain += c.certain;
    }
    times.sort_by(f64::total_cmp);
    let p95 = times.get(times.len() * 95 / 100).copied().unwrap_or(0.0);
    let max = times.last().copied().unwrap_or(0.0);
    let mut out = String::new();
    // Il titolo con il nome della cartella solo per i progetti pubblici.
    if public_project {
        let _ = writeln!(out, "# Dichiarazioni: {}\n", root.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
    }
    let _ = writeln!(out, "| Parte | Casi | Giusti | Sbagliati certi | Sbagliati possibili | Mancati | Certi |\n|---|---|---|---|---|---|---|");
    let _ = writeln!(out, "{}\n{}\n{}", cs.row("C#"), rz.row("Razor"), all.row("Totale"));
    let _ = writeln!(out, "\nTempo di risposta: 95% entro {p95:.1} ms, massimo {max:.1} ms.");
    let _ = writeln!(out, "\nI nomi degli elementi di tupla non sono dichiarazioni (REQ-524): lo strumento Roslyn non li sceglie come casi.");
    print!("{out}");
    if public_project {
        let _ = writeln!(out, "\n## Casi sbagliati e mancati\n\n| Esito | Posizione | Nome | Fantino | Compilatore |\n|---|---|---|---|---|\n{errors}");
    }
    std::fs::write(report, out).unwrap();
}
