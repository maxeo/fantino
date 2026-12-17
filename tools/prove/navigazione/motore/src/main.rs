//! Misure e correttezza della navigazione.
//! Uso: `prova-navigazione misura <cartella>` oppure
//! `prova-navigazione casi <cartella> <casi.json> <rapporto.md> [--solo-percentuali]` oppure
//! `prova-navigazione altri <cartella> <altri.json> <rapporto.md> [--solo-percentuali]` oppure
//! `prova-navigazione finto [cartella]` (di solito `tools/prove/navigazione/finto`) oppure
//! `prova-navigazione vai <cartella> <file> <riga> <colonna> [dichiarazione|madre|derivate|utilizzi]` per un caso solo.
mod altri;
mod casi;
mod finto;
mod memoria;

use fantino_core::{files, nav};
use std::path::Path;
use std::time::Instant;

#[global_allocator]
static ALLOC: memoria::Contatore = memoria::Contatore;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("misura") => misura(Path::new(&args[2])),
        Some("token") => token(Path::new(&args[2]), &args[3], args[4].parse().unwrap(), args[5].parse().unwrap()),
        Some("casi") => casi::esegui(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4]), args.get(5).is_none_or(|a| a != "--solo-percentuali")),
        Some("finto") => {
            let dir = args.get(2).map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../finto"), std::path::PathBuf::from);
            std::process::exit((finto::esegui(&dir) > 0) as i32);
        }
        Some("vai") => vai(Path::new(&args[2]), &args[3], args[4].parse().unwrap(), args[5].parse().unwrap(), args.get(6).map_or("dichiarazione", String::as_str)),
        Some("altri") => altri::esegui(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4]), args.get(5).is_none_or(|a| a != "--solo-percentuali")),
        _ => eprintln!("uso: prova-navigazione misura|casi|altri <cartella> ..."),
    }
}

fn mb(b: usize) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

/// Tempi e memoria dell'indice (REQ-587 - REQ-589, REQ-592, REQ-594). La cartella si legge soltanto: l'indice si salva
/// in una cartella temporanea.
fn misura(root: &Path) {
    let t = Instant::now();
    let elenco = files::list(root);
    println!("elenco: {} file in {:?}", elenco.len(), t.elapsed());
    let prima = memoria::vivi();
    let t = Instant::now();
    let mut idx = nav::Index::build(root, &elenco, &|| false, &|_, _| {}).unwrap();
    let costruzione = t.elapsed();
    let dopo = memoria::vivi();
    let s = idx.stats();
    println!("costruzione: {costruzione:?}, picco {}", mb(memoria::picco()));
    println!("indice: {} file, {} dichiarazioni, {} stringhe, {} progetti", s.files, s.decls, s.strings, s.projects);
    println!("memoria dell'indice: {} misurata, {} stimata", mb(dopo - prima), mb(s.heap));
    let dir = std::env::temp_dir().join(format!("fantino-prova-indice-{}", std::process::id()));
    let t = Instant::now();
    idx.save(&dir).unwrap();
    let disco = std::fs::metadata(dir.join("indice.bin")).map(|m| m.len()).unwrap_or(0);
    println!("salvataggio: {:?}, {} su disco", t.elapsed(), mb(disco as usize));
    drop(idx);
    let t = Instant::now();
    let mut idx = nav::Index::load(&dir, root).unwrap();
    let caricato = t.elapsed();
    let n = idx.refresh(&elenco, &|| false).unwrap();
    println!("riapertura: caricamento {caricato:?}, pronto in {:?} ({n} file riletti)", t.elapsed());
    // Un file cambiato: aggiornamento come al salvataggio (REQ-589), senza scrivere nella cartella.
    let campione: Vec<String> = elenco.iter().filter(|f| f.ends_with(".cs")).take(1).cloned().collect();
    let t = Instant::now();
    let _ = idx.update(&campione, &|| false);
    println!("aggiornamento di un file: {:?}", t.elapsed());
    // Cambio di branch simulato: 3000 file da rileggere (REQ-592).
    let molti: Vec<String> = elenco.iter().filter(|f| f.ends_with(".cs") || f.ends_with(".razor")).take(3000).cloned().collect();
    let mut vuoto = nav::Index::new(root);
    let t = Instant::now();
    let ch = vuoto.changes(&molti, &|| false, &|_, _| {}).unwrap();
    vuoto.apply(ch);
    println!("rilettura di {} file: {:?}", molti.len(), t.elapsed());
    let _ = std::fs::remove_dir_all(&dir);
    tempi_dei_comandi(root, &idx, &elenco);
}

/// Tempi di Ctrl+clic e degli utilizzi su nomi presi a intervalli regolari nei file C# (REQ-589 - REQ-591), e di un
/// file cambiato, simulato con il testo di una scheda non salvata per non scrivere nella cartella.
fn tempi_dei_comandi(root: &Path, idx: &nav::Index, elenco: &[String]) {
    let cs: Vec<&String> = elenco.iter().filter(|f| f.ends_with(".cs")).collect();
    let mut punti = vec![];
    for (k, rel) in cs.iter().enumerate().step_by((cs.len() / 200).max(1)) {
        let Ok(testo) = std::fs::read_to_string(root.join(rel.as_str())) else { continue };
        // Il primo nome che inizia con una maiuscola dopo metà file.
        let meta = testo.len() / 2;
        let Some(p) = testo[meta..].char_indices().find(|&(i, c)| c.is_ascii_uppercase() && !testo[..meta + i].ends_with(|x: char| x.is_alphanumeric() || x == '_')).map(|(i, _)| meta + i) else { continue };
        let riga = testo[..p].matches('\n').count() as u32 + 1;
        let inizio = testo[..p].rfind('\n').map_or(0, |x| x + 1);
        let colonna = testo[inizio..p].encode_utf16().count() as u32 + 1;
        punti.push((rel.to_string(), riga, colonna, k));
    }
    let vuoto = std::collections::HashMap::new();
    let mut tempi = vec![];
    for (rel, riga, colonna, _) in &punti {
        let t = Instant::now();
        let _ = idx.declaration(rel, *riga, *colonna, &vuoto);
        tempi.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    tempi.sort_by(f64::total_cmp);
    let p95 = tempi.get(tempi.len() * 95 / 100).copied().unwrap_or(0.0);
    println!("dichiarazione su {} nomi: 95% entro {p95:.1} ms, massimo {:.1} ms", tempi.len(), tempi.last().copied().unwrap_or(0.0));
    let mut usi = vec![];
    for (rel, riga, colonna, _) in punti.iter().step_by((punti.len() / 10).max(1)).take(10) {
        let t = Instant::now();
        let prima = std::sync::Mutex::new(None::<f64>);
        let n = idx.usages(rel, *riga, *colonna, &vuoto, &|| false, &|_| {
            prima.lock().unwrap().get_or_insert(t.elapsed().as_secs_f64() * 1000.0);
        });
        let n = n.map_or(0, |u| u.targets.len());
        usi.push((t.elapsed().as_secs_f64() * 1000.0, prima.into_inner().unwrap().unwrap_or(0.0), n));
    }
    let max = usi.iter().map(|u| u.0).fold(0.0, f64::max);
    let prime = usi.iter().map(|u| u.1).fold(0.0, f64::max);
    let righe = usi.iter().map(|u| u.2).max().unwrap_or(0);
    println!("utilizzi di {} simboli: completi al più in {max:.0} ms, prime righe entro {prime:.0} ms, fino a {righe} righe", usi.len());
    if let Some((rel, ..)) = punti.first() {
        let mut testo = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        testo.push_str("\n// cambiato\n");
        let unsaved = std::collections::HashMap::from([(rel.clone(), testo)]);
        let t = Instant::now();
        let _ = idx.declaration(rel, 1, 1, &unsaved);
        println!("file cambiato (testo non salvato, con copia dell'indice): {:?}", t.elapsed());
    }
}

/// Token di un file per capire un caso: `prova-navigazione token <cartella> <file> <riga-da> <riga-a>`.
#[allow(dead_code)]
fn token(root: &Path, file: &str, da: usize, a: usize) {
    let text = std::fs::read_to_string(root.join(file)).unwrap();
    for l in fantino_core::nav::debug_tokens(file, &text).lines() {
        let riga: usize = l.split(' ').nth(1).and_then(|r| r[1..].parse().ok()).unwrap_or(0);
        if (da..=a).contains(&riga) {
            println!("{l}");
        }
    }
}

/// Esito completo di un caso, per capire un errore del rapporto.
fn vai(root: &Path, path: &str, line: u32, column: u32, cosa: &str) {
    let idx = nav::Index::build(root, &files::list(root), &|| false, &|_, _| {}).unwrap();
    let vuoto = std::collections::HashMap::new();
    let esito = match cosa {
        "madre" => serde_json::to_string_pretty(&idx.bases(path, line, column, &vuoto)),
        "derivate" => serde_json::to_string_pretty(&idx.derived(path, line, column, &vuoto, &|| false)),
        "utilizzi" => match idx.usages(path, line, column, &vuoto, &|| false, &|_| {}) {
            Ok(u) => serde_json::to_string_pretty(&u),
            Err(l) => serde_json::to_string_pretty(&l),
        },
        _ => serde_json::to_string_pretty(&idx.declaration(path, line, column, &vuoto)),
    };
    println!("{}", esito.unwrap());
}
