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
struct Caso {
    path: String,
    line: u32,
    column: u32,
    name: String,
    razor: bool,
    expected: Vec<Pos>,
}

#[derive(Default)]
struct Conti {
    totale: usize,
    giusti: usize,
    certi_sbagliati: usize,
    possibili_sbagliati: usize,
    mancati: usize,
    certi: usize,
}

impl Conti {
    fn riga(&self, nome: &str) -> String {
        let p = |n: usize| if self.totale == 0 { 0.0 } else { n as f64 * 100.0 / self.totale as f64 };
        format!(
            "| {nome} | {} | {:.1}% | {:.1}% | {:.1}% | {:.1}% | {:.1}% |",
            self.totale,
            p(self.giusti),
            p(self.certi_sbagliati),
            p(self.possibili_sbagliati),
            p(self.mancati),
            p(self.certi)
        )
    }
}

enum Esito {
    Giusto,
    CertoSbagliato,
    PossibileSbagliato,
    Mancato,
}

/// Esito di un caso come in REQ-582: le parti di un simbolo contano come lo stesso risultato.
fn giudica(l: &Lookup, attesi: &[Pos]) -> (Esito, bool) {
    let dentro = |path: &str, line: u32| attesi.iter().any(|a| a.path == path && a.line == line);
    match l {
        Lookup::Found { certain: true, targets, .. } => {
            if targets.iter().all(|t| dentro(&t.path, t.line)) { (Esito::Giusto, true) } else { (Esito::CertoSbagliato, true) }
        }
        Lookup::Found { targets, .. } => {
            let ok = targets.iter().any(|t| dentro(&t.path, t.line)) && targets.len() <= 5;
            (if ok { Esito::Giusto } else { Esito::PossibileSbagliato }, false)
        }
        Lookup::Declaration { .. } => (Esito::CertoSbagliato, true),
        Lookup::None { .. } => (Esito::Mancato, false),
    }
}

fn breve(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, reason, .. } => {
            let t: Vec<String> = targets.iter().take(4).map(|t| format!("{}:{}", t.path, t.line)).collect();
            let altri = if targets.len() > 4 { format!(" +{}", targets.len() - 4) } else { String::new() };
            format!("{} {}{altri}{}", if *certain { "certo" } else { "possibile" }, t.join(", "), reason.as_ref().map(|r| format!(" ({r})")).unwrap_or_default())
        }
        Lookup::Declaration { .. } => "dichiarazione".into(),
        Lookup::None { message } => format!("assente: {message}"),
    }
}

/// Esegue i casi; con `pubblico` il rapporto contiene anche l'elenco dei casi sbagliati e mancati (REQ-586).
pub fn esegui(root: &Path, casi: &Path, rapporto: &Path, pubblico: bool) {
    let casi: Vec<Caso> = serde_json::from_str(&std::fs::read_to_string(casi).unwrap()).unwrap();
    let elenco = fantino_core::files::list(root);
    let idx = Index::build(root, &elenco, &|| false, &|_, _| {}).unwrap();
    let vuoto = HashMap::new();
    let (mut cs, mut rz) = (Conti::default(), Conti::default());
    let mut errori = String::new();
    let mut tempi = vec![];
    for c in &casi {
        let t = Instant::now();
        let l = idx.declaration(&c.path, c.line, c.column, &vuoto);
        tempi.push(t.elapsed().as_secs_f64() * 1000.0);
        let (esito, certo) = giudica(&l, &c.expected);
        let conti = if c.razor { &mut rz } else { &mut cs };
        conti.totale += 1;
        conti.certi += certo as usize;
        let tipo = match esito {
            Esito::Giusto => {
                conti.giusti += 1;
                continue;
            }
            Esito::CertoSbagliato => {
                conti.certi_sbagliati += 1;
                "sbagliato certo"
            }
            Esito::PossibileSbagliato => {
                conti.possibili_sbagliati += 1;
                "sbagliato possibile"
            }
            Esito::Mancato => {
                conti.mancati += 1;
                "mancato"
            }
        };
        let atteso: Vec<String> = c.expected.iter().map(|p| format!("{}:{}", p.path, p.line)).collect();
        let _ = writeln!(errori, "| {tipo} | {}:{}:{} | `{}` | {} | {} |", c.path, c.line, c.column, c.name, breve(&l), atteso.join(", "));
    }
    let mut tutti = Conti::default();
    for c in [&cs, &rz] {
        tutti.totale += c.totale;
        tutti.giusti += c.giusti;
        tutti.certi_sbagliati += c.certi_sbagliati;
        tutti.possibili_sbagliati += c.possibili_sbagliati;
        tutti.mancati += c.mancati;
        tutti.certi += c.certi;
    }
    tempi.sort_by(f64::total_cmp);
    let p95 = tempi.get(tempi.len() * 95 / 100).copied().unwrap_or(0.0);
    let max = tempi.last().copied().unwrap_or(0.0);
    let mut out = String::new();
    // Il titolo con il nome della cartella solo per i progetti pubblici.
    if pubblico {
        let _ = writeln!(out, "# Dichiarazioni: {}\n", root.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
    }
    let _ = writeln!(out, "| Parte | Casi | Giusti | Sbagliati certi | Sbagliati possibili | Mancati | Certi |\n|---|---|---|---|---|---|---|");
    let _ = writeln!(out, "{}\n{}\n{}", cs.riga("C#"), rz.riga("Razor"), tutti.riga("Totale"));
    let _ = writeln!(out, "\nTempo di risposta: 95% entro {p95:.1} ms, massimo {max:.1} ms.");
    print!("{out}");
    if pubblico {
        let _ = writeln!(out, "\n## Casi sbagliati e mancati\n\n| Esito | Posizione | Nome | Fantino | Compilatore |\n|---|---|---|---|---|\n{errori}");
    }
    std::fs::write(rapporto, out).unwrap();
}
