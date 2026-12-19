//! Misure e correttezza della navigazione.
//! Uso: `navigation-check measure <cartella>` oppure
//! `navigation-check cases <cartella> <cases.json> <rapporto.md> [--percentages-only]` oppure
//! `navigation-check others <cartella> <others.json> <rapporto.md> [--percentages-only]` oppure
//! `navigation-check fixture [cartella]` (di solito `tools/e2e/navigation/fixture`) oppure
//! `navigation-check go <cartella> <file> <riga> <colonna> [declaration|bases|derived|usages]` per un caso solo.
mod others;
mod cases;
mod fixture;
mod memory;

use fantino_core::{files, nav};
use std::path::Path;
use std::time::Instant;

#[global_allocator]
static ALLOC: memory::Counter = memory::Counter;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("measure") => measure(Path::new(&args[2])),
        Some("token") => tokens(Path::new(&args[2]), &args[3], args[4].parse().unwrap(), args[5].parse().unwrap()),
        Some("cases") => cases::run(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4]), args.get(5).is_none_or(|a| a != "--percentages-only")),
        Some("fixture") => {
            let dir = args.get(2).map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixture"), std::path::PathBuf::from);
            std::process::exit((fixture::run(&dir) > 0) as i32);
        }
        Some("go") => go(Path::new(&args[2]), &args[3], args[4].parse().unwrap(), args[5].parse().unwrap(), args.get(6).map_or("declaration", String::as_str)),
        Some("others") => others::run(Path::new(&args[2]), Path::new(&args[3]), Path::new(&args[4]), args.get(5).is_none_or(|a| a != "--percentages-only")),
        _ => eprintln!("uso: navigation-check measure|cases|others <cartella> ..."),
    }
}

/// Tempo delle prime righe di una ricerca degli utilizzi (REQ-591): il primo pacchetto vuoto, che dice solo che la
/// ricerca nei file è cominciata, non conta.
pub struct FirstRows {
    start: Instant,
    at: std::sync::Mutex<Option<f64>>,
}

impl FirstRows {
    pub fn new() -> Self {
        Self { start: Instant::now(), at: std::sync::Mutex::new(None) }
    }

    pub fn seen(&self, rows: &[nav::Target]) {
        if !rows.is_empty() {
            self.at.lock().unwrap().get_or_insert(self.start.elapsed().as_secs_f64() * 1000.0);
        }
    }

    /// Millisecondi dall'inizio alle prime righe, o `None` se non ne sono arrivate.
    pub fn ms(&self) -> Option<f64> {
        *self.at.lock().unwrap()
    }
}

fn mb(b: usize) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

/// Tempi e memoria dell'indice (REQ-587 - REQ-589, REQ-592, REQ-594). La cartella si legge soltanto: l'indice si salva
/// in una cartella temporanea.
fn measure(root: &Path) {
    let t = Instant::now();
    let listed = files::list(root);
    println!("elenco: {} file in {:?}", listed.len(), t.elapsed());
    let first = memory::live();
    let t = Instant::now();
    let mut idx = nav::Index::build(root, &listed, &|| false, &|_, _| {}).unwrap();
    let build_time = t.elapsed();
    let after = memory::live();
    let s = idx.stats();
    println!("costruzione: {build_time:?}, picco {}", mb(memory::peak()));
    println!("indice: {} file, {} dichiarazioni, {} stringhe, {} progetti", s.files, s.decls, s.strings, s.projects);
    println!("memoria dell'indice: {} misurata, {} stimata", mb(after - first), mb(s.heap));
    let dir = std::env::temp_dir().join(format!("fantino-index-check-{}", std::process::id()));
    let t = Instant::now();
    idx.save(&dir).unwrap();
    let disk = std::fs::metadata(dir.join("indice.bin")).map(|m| m.len()).unwrap_or(0);
    println!("salvataggio: {:?}, {} su disco", t.elapsed(), mb(disk as usize));
    drop(idx);
    let t = Instant::now();
    let mut idx = nav::Index::load(&dir, root).unwrap();
    let loaded = t.elapsed();
    let n = idx.refresh(&listed, &|| false).unwrap();
    println!("riapertura: caricamento {loaded:?}, pronto in {:?} ({n} file riletti)", t.elapsed());
    // Un file cambiato: aggiornamento come al salvataggio (REQ-589), senza scrivere nella cartella.
    let sample: Vec<String> = listed.iter().filter(|f| f.ends_with(".cs")).take(1).cloned().collect();
    let t = Instant::now();
    let _ = idx.update(&sample, &|| false);
    println!("aggiornamento di un file: {:?}", t.elapsed());
    // Cambio di branch simulato: 3000 file da rileggere (REQ-592).
    let many: Vec<String> = listed.iter().filter(|f| f.ends_with(".cs") || f.ends_with(".razor")).take(3000).cloned().collect();
    let mut empty = nav::Index::new(root);
    let t = Instant::now();
    let ch = empty.changes(&many, &|| false, &|_, _| {}).unwrap();
    empty.apply(ch);
    println!("rilettura di {} file: {:?}", many.len(), t.elapsed());
    let _ = std::fs::remove_dir_all(&dir);
    command_times(root, &idx, &listed);
}

/// Tempi di Ctrl+clic e degli utilizzi su nomi presi a intervalli regolari nei file C# (REQ-589 - REQ-591), e di un
/// file cambiato, simulato con il testo di una scheda non salvata per non scrivere nella cartella.
fn command_times(root: &Path, idx: &nav::Index, listed: &[String]) {
    let cs: Vec<&String> = listed.iter().filter(|f| f.ends_with(".cs")).collect();
    let mut points = vec![];
    for (k, rel) in cs.iter().enumerate().step_by((cs.len() / 200).max(1)) {
        let Ok(text) = std::fs::read_to_string(root.join(rel.as_str())) else { continue };
        // Il primo nome che inizia con una maiuscola dopo metà file.
        let half = text.len() / 2;
        let Some(p) = text[half..].char_indices().find(|&(i, c)| c.is_ascii_uppercase() && !text[..half + i].ends_with(|x: char| x.is_alphanumeric() || x == '_')).map(|(i, _)| half + i) else { continue };
        let row = text[..p].matches('\n').count() as u32 + 1;
        let start = text[..p].rfind('\n').map_or(0, |x| x + 1);
        let column = text[start..p].encode_utf16().count() as u32 + 1;
        points.push((rel.to_string(), row, column, k));
    }
    let empty = std::collections::HashMap::new();
    let mut times = vec![];
    for (rel, row, column, _) in &points {
        let t = Instant::now();
        let _ = idx.declaration(rel, *row, *column, &empty);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let p95 = times.get(times.len() * 95 / 100).copied().unwrap_or(0.0);
    println!("dichiarazione su {} nomi: 95% entro {p95:.1} ms, massimo {:.1} ms", times.len(), times.last().copied().unwrap_or(0.0));
    let mut uses = vec![];
    for (rel, row, column, _) in points.iter().step_by((points.len() / 10).max(1)).take(10) {
        let t = Instant::now();
        let first = FirstRows::new();
        let n = idx.usages(rel, *row, *column, &empty, &|| false, &|v| first.seen(v));
        let n = n.map_or(0, |u| u.targets.len());
        uses.push((t.elapsed().as_secs_f64() * 1000.0, first.ms(), n));
    }
    let max = uses.iter().map(|u| u.0).fold(0.0, f64::max);
    let first_rows = first_rows_text(uses.iter().filter_map(|u| u.1), "prime righe entro");
    let lines = uses.iter().map(|u| u.2).max().unwrap_or(0);
    println!("utilizzi di {} simboli: completi al più in {max:.0} ms, {first_rows}, fino a {lines} righe", uses.len());
    if let Some((rel, ..)) = points.first() {
        let mut text = std::fs::read_to_string(root.join(rel)).unwrap_or_default();
        text.push_str("\n// cambiato\n");
        let unsaved = std::collections::HashMap::from([(rel.clone(), text)]);
        let t = Instant::now();
        let _ = idx.declaration(rel, 1, 1, &unsaved);
        println!("file cambiato (testo non salvato, con copia dell'indice): {:?}", t.elapsed());
    }
}

/// Token di un file per capire un caso: `navigation-check token <cartella> <file> <riga-da> <riga-a>`.
#[allow(dead_code)]
fn tokens(root: &Path, file: &str, from: usize, a: usize) {
    let text = std::fs::read_to_string(root.join(file)).unwrap();
    for l in fantino_core::nav::debug_tokens(file, &text).lines() {
        let row: usize = l.split(' ').nth(1).and_then(|r| r[1..].parse().ok()).unwrap_or(0);
        if (from..=a).contains(&row) {
            println!("{l}");
        }
    }
}

/// Esito completo di un caso, per capire un errore del rapporto.
fn go(root: &Path, path: &str, line: u32, column: u32, what: &str) {
    let idx = nav::Index::build(root, &files::list(root), &|| false, &|_, _| {}).unwrap();
    let empty = std::collections::HashMap::new();
    let outcome = match what {
        "bases" => serde_json::to_string_pretty(&idx.bases(path, line, column, &empty, &|| false)),
        "derived" => serde_json::to_string_pretty(&idx.derived(path, line, column, &empty, &|| false)),
        "usages" => {
            // Tempi di REQ-591 sulla stderr: ricerca completa e prime righe.
            let t = Instant::now();
            let first = FirstRows::new();
            let found = idx.usages(path, line, column, &empty, &|| false, &|v| first.seen(v));
            let total = t.elapsed().as_secs_f64() * 1000.0;
            let rows = found.as_ref().map_or(0, |u| u.targets.len());
            eprintln!("utilizzi: {rows} righe in {total:.0} ms, {}", first_rows_text(first.ms(), "prime righe dopo"));
            match found {
                Ok(u) => serde_json::to_string_pretty(&u),
                Err(l) => serde_json::to_string_pretty(&l),
            }
        }
        _ => serde_json::to_string_pretty(&idx.declaration(path, line, column, &empty)),
    };
    println!("{}", outcome.unwrap());
}

/// Tempo massimo delle prime righe con la frase `what`, o «nessuna riga» se nessuna ricerca ne ha date.
pub(crate) fn first_rows_text(times: impl IntoIterator<Item = f64>, what: &str) -> String {
    match times.into_iter().reduce(f64::max) {
        Some(ms) => format!("{what} {ms:.0} ms"),
        None => "nessuna riga".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{FirstRows, first_rows_text};

    /// Senza righe non si scrive un tempo.
    #[test]
    fn no_rows_no_time() {
        assert_eq!(first_rows_text(None, "prime righe dopo"), "nessuna riga");
        assert_eq!(first_rows_text([12.4, 30.6], "prime righe entro"), "prime righe entro 31 ms");
    }

    /// Il pacchetto vuoto di inizio ricerca non conta come prima riga.
    #[test]
    fn first_rows_skip_the_empty_start() {
        let first = FirstRows::new();
        first.seen(&[]);
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(first.ms(), None);
        let row: fantino_core::nav::Target = serde_json::from_str(
            r#"{"path":"A.cs","line":1,"column":1,"len":1,"text":"a","mark":null,"kind":"field","certain":true,"reason":null,"project":"","container":""}"#,
        )
        .unwrap();
        first.seen(&[row]);
        assert!(first.ms().unwrap() >= 30.0);
    }
}
