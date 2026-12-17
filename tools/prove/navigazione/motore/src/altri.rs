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
struct Utilizzo {
    path: String,
    line: u32,
    column: u32,
    name: String,
    expected: Vec<Pos>,
}

#[derive(Deserialize)]
struct Albero {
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
struct Altri {
    usages: Vec<Utilizzo>,
    hierarchy: Vec<Albero>,
    #[serde(default)]
    files: Vec<String>,
}

#[derive(Default)]
struct Conti {
    casi: usize,
    coincidono: usize,
    mancanti: usize,
}

fn pc(n: usize, d: usize) -> f64 {
    if d == 0 { 100.0 } else { n as f64 * 100.0 / d as f64 }
}

/// Esegue i casi; con `pubblico` il rapporto elenca anche i casi sbagliati (REQ-586).
pub fn esegui(root: &Path, file: &Path, rapporto: &Path, pubblico: bool) {
    let altri: Altri = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let elenco = fantino_core::files::list(root);
    let idx = Index::build(root, &elenco, &|| false, &|_, _| {}).unwrap();
    let vuoto = HashMap::new();
    let mut errori = String::new();

    // Utilizzi: quanti usi del compilatore sono tra certi e possibili, quanti certi sono usi veri.
    let (mut attesi, mut trovati, mut certi, mut certi_giusti, mut nei_tag) = (0, 0, 0, 0, 0);
    let mut righe: HashMap<String, Vec<String>> = HashMap::new();
    // I file dei progetti che la soluzione non apre (per esempio le app MAUI) il compilatore non li vede.
    let compilati: HashSet<&str> = altri.files.iter().map(String::as_str).collect();
    let visto = |t: &Target| compilati.is_empty() || compilati.contains(t.path.as_str());
    let mut fuori = 0;
    let mut tempi = vec![];
    let mut prime_righe: f64 = 0.0;
    let mut testi: Vec<Option<String>> = vec![None; elenco.len()];
    for u in &altri.usages {
        let t = Instant::now();
        let prima = std::sync::Mutex::new(None::<f64>);
        let esito = idx.usages(&u.path, u.line, u.column, &vuoto, &|| false, &|_| {
            prima.lock().unwrap().get_or_insert(t.elapsed().as_secs_f64() * 1000.0);
        });
        prime_righe = prime_righe.max(prima.into_inner().unwrap().unwrap_or(0.0));
        tempi.push((t.elapsed().as_secs_f64() * 1000.0, occorrenze(root, &elenco, &u.name, &mut testi)));
        let veri: HashSet<(&str, u32, u32)> = u.expected.iter().map(|p| (p.path.as_str(), p.line, p.column)).collect();
        attesi += veri.len();
        let targets = match esito {
            Ok(x) => x.targets,
            Err(l) => {
                let _ = writeln!(errori, "| utilizzi | {}:{}:{} | `{}` | partenza: {} | {} usi |", u.path, u.line, u.column, u.name, breve(&l), veri.len());
                continue;
            }
        };
        let di = |t: &Target| veri.contains(&(t.path.as_str(), t.line, t.column));
        // I tag dei componenti non hanno righe `#line` nel codice generato: il compilatore non li riporta e restano fuori
        // dal conto dei certi.
        let targets: Vec<Target> = targets
            .into_iter()
            .filter(|t| {
                if !visto(t) {
                    fuori += 1;
                    return false;
                }
                let tag = !di(t) && in_tag(root, &mut righe, t);
                nei_tag += tag as usize;
                !tag
            })
            .collect();
        let presi: HashSet<(&str, u32, u32)> = targets.iter().filter(|t| di(t)).map(|t| (t.path.as_str(), t.line, t.column)).collect();
        trovati += presi.len();
        certi += targets.iter().filter(|t| t.certain).count();
        certi_giusti += targets.iter().filter(|t| t.certain && di(t)).count();
        let mancano: Vec<String> = u.expected.iter().filter(|p| !presi.contains(&(p.path.as_str(), p.line, p.column))).take(3).map(|p| format!("{}:{}:{}", p.path, p.line, p.column)).collect();
        let in_piu: Vec<String> = targets.iter().filter(|t| t.certain && !di(t)).take(3).map(|t| format!("{}:{}:{}", t.path, t.line, t.column)).collect();
        if !mancano.is_empty() || !in_piu.is_empty() {
            let _ = writeln!(errori, "| utilizzi | {}:{}:{} | `{}` | mancano {} | certi in più {} |", u.path, u.line, u.column, u.name, mancano.join(", "), in_piu.join(", "));
        }
    }

    // Classe madre e derivate: certi uguali al compilatore e nessun risultato giusto mancante.
    let mut conti: [Conti; 4] = Default::default();
    for a in &altri.hierarchy {
        let l = if a.down { idx.derived(&a.path, a.line, a.column, &vuoto, &|| false) } else { idx.bases(&a.path, a.line, a.column, &vuoto) };
        let targets: Vec<&Target> = match &l {
            Lookup::Found { targets, .. } => targets.iter().filter(|t| visto(t)).collect(),
            _ => vec![],
        };
        let su = |t: &Target, simbolo: &Vec<Pos>| simbolo.iter().any(|p| p.path == t.path && p.line == t.line);
        let certi_ok = a.expected.iter().all(|s| targets.iter().any(|t| t.certain && su(t, s))) && targets.iter().filter(|t| t.certain).all(|t| a.expected.iter().any(|s| su(t, s)));
        let manca = a.expected.iter().any(|s| !targets.iter().any(|t| su(t, s)));
        let c = &mut conti[a.member as usize * 2 + a.down as usize];
        c.casi += 1;
        c.coincidono += certi_ok as usize;
        c.mancanti += manca as usize;
        if !certi_ok || manca {
            let attesi: Vec<String> = a.expected.iter().filter_map(|s| s.first()).map(|p| format!("{}:{}", p.path, p.line)).collect();
            let verso = if a.down { "derivate" } else { "madre" };
            let _ = writeln!(errori, "| {verso} | {}:{}:{} | `{}` | {} | {} |", a.path, a.line, a.column, a.name, breve(&l), attesi.join(", "));
        }
    }

    tempi.sort_by(|a, b| a.0.total_cmp(&b.0));
    let fino_mille = tempi.iter().filter(|t| t.1 <= 1000).map(|t| t.0).fold(0.0, f64::max);
    let (lento, volte) = tempi.last().copied().unwrap_or_default();
    let mut out = String::new();
    if pubblico {
        let _ = writeln!(out, "# Utilizzi e gerarchia: {}\n", root.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
    }
    let _ = writeln!(out, "| Utilizzi | Simboli | Usi del compilatore | Trovati tra certi e possibili | Certi giusti |\n|---|---|---|---|---|");
    let _ = writeln!(out, "| Totale | {} | {attesi} | {:.1}% | {:.1}% |", altri.usages.len(), pc(trovati, attesi), pc(certi_giusti, certi));
    let _ = writeln!(out, "\nFuori dal conto: {nei_tag} utilizzi nei tag dei componenti, che il compilatore non riporta, e {fuori} in file che la soluzione non compila.");
    let _ = writeln!(out, "\nTempo della ricerca completa: massimo {fino_mille:.0} ms per i nomi che compaiono al più 1.000 volte; la ricerca più lunga {lento:.0} ms, per un nome che compare {volte} volte; le prime righe arrivano al più dopo {prime_righe:.0} ms.\n");
    let _ = writeln!(out, "| Gerarchia | Casi | Certi uguali al compilatore | Con un risultato giusto mancante |\n|---|---|---|---|");
    for (i, nome) in ["Tipi, Ctrl+U", "Tipi, Ctrl+Alt+B", "Membri, Ctrl+U", "Membri, Ctrl+Alt+B"].iter().enumerate() {
        let c = &conti[i];
        let _ = writeln!(out, "| {nome} | {} | {:.1}% | {:.1}% |", c.casi, pc(c.coincidono, c.casi), pc(c.mancanti, c.casi));
    }
    let tot = conti.iter().fold(Conti::default(), |a, c| Conti { casi: a.casi + c.casi, coincidono: a.coincidono + c.coincidono, mancanti: a.mancanti + c.mancanti });
    let _ = writeln!(out, "| Totale | {} | {:.1}% | {:.1}% |", tot.casi, pc(tot.coincidono, tot.casi), pc(tot.mancanti, tot.casi));
    print!("{out}");
    if pubblico {
        let _ = writeln!(out, "\n## Casi sbagliati\n\n| Comando | Posizione | Nome | Fantino | Compilatore |\n|---|---|---|---|---|\n{errori}");
    }
    std::fs::write(rapporto, out).unwrap();
}

fn breve(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let t: Vec<String> = targets.iter().take(4).map(|t| format!("{}:{}", t.path, t.line)).collect();
            let altri = if targets.len() > 4 { format!(" +{}", targets.len() - 4) } else { String::new() };
            format!("{} {}{altri}", if *certain { "certo" } else { "possibile" }, t.join(", "))
        }
        Lookup::Declaration { .. } => "dichiarazione".into(),
        Lookup::None { message } => format!("nessuno: {message}"),
    }
}

/// Vero se l'utilizzo è il nome di un tag Razor: subito dopo `<` o `</`.
fn in_tag(root: &Path, righe: &mut HashMap<String, Vec<String>>, t: &Target) -> bool {
    if !(t.path.ends_with(".razor") || t.path.ends_with(".cshtml")) {
        return false;
    }
    let l = righe.entry(t.path.clone()).or_insert_with(|| std::fs::read_to_string(root.join(&t.path)).unwrap_or_default().lines().map(String::from).collect());
    let Some(line) = l.get(t.line as usize - 1) else { return false };
    let before: String = line.encode_utf16().take(t.column as usize - 1).map(|u| char::from_u32(u as u32).unwrap_or(' ')).collect();
    before.ends_with('<') || before.ends_with("</")
}

/// Volte in cui il nome compare come parola intera nei file C# e Razor (REQ-591).
fn occorrenze(root: &Path, elenco: &[String], nome: &str, testi: &mut [Option<String>]) -> usize {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut n = 0;
    for (i, rel) in elenco.iter().enumerate() {
        if !(rel.ends_with(".cs") || rel.ends_with(".razor") || rel.ends_with(".cshtml")) {
            continue;
        }
        let t = testi[i].get_or_insert_with(|| std::fs::read_to_string(root.join(rel)).unwrap_or_default());
        n += t.match_indices(nome).filter(|&(p, _)| !t[..p].chars().next_back().is_some_and(ident) && !t[p + nome.len()..].chars().next().is_some_and(ident)).count();
    }
    n
}
