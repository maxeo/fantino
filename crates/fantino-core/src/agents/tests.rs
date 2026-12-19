use super::args::{Search, Stop, Tour, check, shows};
use super::cli::{Parsed, is_command, parse};
use super::place::{owner, split_position};
use super::wire::{Reply, Request, decode_reply, decode_request, encode_reply, encode_request, read_frame, MAGIC};
use super::{diff, find, read, tour};
use crate::recent::Recent;
use serde_json::json;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(if cfg!(windows) { r"C:\lavoro" } else { "/lavoro" })
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fantino-agenti-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(argv: &[&str]) -> Result<Parsed, String> {
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    parse(&argv, &root(), &mut |p| if p == "-" { Ok("dallo standard input".into()) } else { Ok(format!("letto da {p}")) })
}

fn request(argv: &[&str]) -> (Request, bool) {
    match run(argv) {
        Ok(Parsed::Run { request, json }) => (request, json),
        _ => panic!("non è un comando: {argv:?}"),
    }
}

/// REQ-373, REQ-375: richiesta e risposta passano intere; la lunghezza si controlla prima di leggere.
#[test]
fn frames_round_trip() {
    let r = Request::new("apri", json!({ "file": "/a/b.cs", "riga": 3 }));
    let bytes = encode_request(&r);
    assert!(bytes.starts_with(MAGIC));
    let body = read_frame(&bytes[MAGIC.len()..]).unwrap();
    assert_eq!(decode_request(&body), Some(r));
    let reply = Reply { avviso: Some("testo non salvato".into()), ..Reply::done("fatto", json!({ "n": 1 })) };
    assert_eq!(decode_reply(&read_frame(&encode_reply(&reply)[..]).unwrap()), Some(reply));
    let huge = (u32::MAX).to_le_bytes();
    assert!(read_frame(&huge[..]).is_err());
}

/// REQ-382: codici di uscita.
#[test]
fn exit_codes() {
    assert_eq!(Reply::done("", json!(null)).code(), 0);
    assert_eq!(Reply::failed("File non trovato").code(), 1);
    assert_eq!(Reply::unreachable("Fantino non è aperto").code(), 2);
}

/// REQ-375: un comando o un parametro che il Fantino aperto non conosce non si esegue nemmeno in parte.
#[test]
fn unknown_commands_and_parameters_are_incompatible() {
    let mut r = Request::new("pubblica", json!({}));
    r.versione = "9.9.9".into();
    let e = check(&r).unwrap_err();
    assert!(e.testo.starts_with("Il Fantino aperto (versione ") && e.testo.ends_with("(versione 9.9.9): chiudilo e riaprilo"), "{}", e.testo);
    assert_eq!(e.code(), 2);
    let e = check(&Request::new("apri", json!({ "file": "/a", "nuovo": true }))).unwrap_err();
    assert!(e.testo.contains("non è compatibile"));
    assert!(check(&Request::new("apri", json!({ "file": "/a", "riga": 2 }))).is_ok());
    assert_eq!(check(&Request::new("evidenzia", json!({ "file": "/a", "riga": 5, "fine": 2 }))).unwrap_err().code(), 2);
    let big = "x".repeat(super::args::MAX_TEXT + 1);
    assert_eq!(check(&Request::new("diff", json!({ "file": "/a", "testo": big }))).unwrap_err().code(), 1);
    assert!(check(&Request::new("stato", json!(null))).is_ok());
}

/// REQ-376: solo i comandi che mostrano qualcosa aprono Fantino.
#[test]
fn commands_that_show_something() {
    for c in ["apri", "evidenzia", "diff", "percorso"] {
        assert!(shows(&Request::new(c, json!({}))), "{c}");
    }
    assert!(!shows(&Request::new("cerca", json!({ "testo": "x" }))));
    assert!(shows(&Request::new("cerca", json!({ "testo": "x", "mostra": true }))));
    assert!(!shows(&Request::new("stato", json!({}))));
    assert!(!shows(&Request::new("leggi", json!({}))));
}

/// REQ-387: posizione dopo il nome del file, anche con la lettera dell'unità.
#[test]
fn position_after_the_file_name() {
    assert_eq!(split_position("Ordini.cs:42"), ("Ordini.cs".into(), Some(42), None));
    assert_eq!(split_position("src/Ordini.cs:42:7"), ("src/Ordini.cs".into(), Some(42), Some(7)));
    assert_eq!(split_position(r"C:\lavoro\Ordini.cs:9"), (r"C:\lavoro\Ordini.cs".into(), Some(9), None));
    assert_eq!(split_position(r"C:\lavoro\Ordini.cs"), (r"C:\lavoro\Ordini.cs".into(), None, None));
    assert_eq!(split_position("C:5"), ("C:5".into(), None, None));
    assert_eq!(split_position("nota:x"), ("nota:x".into(), None, None));
}

/// REQ-377: vale il progetto più interno che contiene il percorso; fuori da tutti non c'è progetto.
#[test]
fn innermost_project() {
    let outer = Recent::new(root().join("Officina"));
    let inner = Recent::new(root().join("Officina").join("moduli").join("Fatture"));
    let projects = [outer.clone(), inner.clone()];
    let (p, rel) = owner(&projects, &root().join("Officina/moduli/Fatture/src/A.cs")).unwrap();
    assert_eq!((p, rel.as_str()), (&inner, "src/A.cs"));
    let (p, rel) = owner(&projects, &root().join("Officina/B.cs")).unwrap();
    assert_eq!((p, rel.as_str()), (&outer, "B.cs"));
    assert!(owner(&projects, &root().join("Officina2/B.cs")).is_none());
    assert!(owner(&projects, &root().join("Altro")).is_none());
    if cfg!(windows) {
        assert_eq!(owner(&projects, Path::new(r"c:\LAVORO\officina\B.cs")).unwrap().1, "B.cs");
    }
}

/// REQ-382, REQ-383: comandi, aiuto, versione e parametri dalla riga di comando.
#[test]
fn command_line() {
    assert!(is_command("apri") && is_command("mcp") && is_command("--versione") && !is_command("./cerca") && !is_command("Officina"));
    assert!(matches!(run(&[]), Ok(Parsed::Help(h)) if h.contains("evidenzia")));
    assert!(matches!(run(&["--versione"]), Ok(Parsed::Version)));
    assert!(matches!(run(&["leggi", "--help"]), Ok(Parsed::Help(h)) if h.contains("--da")));
    assert!(matches!(run(&["mcp"]), Ok(Parsed::Mcp)));

    let (r, json) = request(&["apri", "src/Ordini.cs:42:3", "--json"]);
    assert!(json);
    assert_eq!(r.argomenti, json!({ "file": root().join("src").join("Ordini.cs").to_string_lossy(), "riga": 42, "colonna": 3 }));
    let (r, _) = request(&["evidenzia", "a.cs", "10-12", "--nota", "Qui si calcola il totale"]);
    assert_eq!((r.argomenti["riga"].as_u64(), r.argomenti["fine"].as_u64(), r.argomenti["nota"].as_str()), (Some(10), Some(12), Some("Qui si calcola il totale")));
    let (r, _) = request(&["diff", "a.cs", "--proposta", "-"]);
    assert_eq!(r.argomenti["testo"], "dallo standard input");
    let (r, _) = request(&["diff", "a.cs", "--rif", "main"]);
    assert_eq!((r.argomenti["rif"].as_str(), r.argomenti["testo"].is_null()), (Some("main"), true));
    let (r, _) = request(&["cerca", "Totale", "--parola", "--filtro", "*.cs", "--mostra"]);
    let s: Search = serde_json::from_value(r.argomenti).unwrap();
    assert!(s.parola && s.mostra && !s.regex && s.filtro.as_deref() == Some("*.cs") && s.cartella == root().to_string_lossy());
    let (r, _) = request(&["leggi", "a.cs", "--da", "3", "--a", "9"]);
    assert_eq!((r.argomenti["da"].as_u64(), r.argomenti["a"].as_u64()), (Some(3), Some(9)));

    assert!(run(&["apri"]).unwrap_err().starts_with("Uso: fantino apri"));
    assert!(run(&["apri", "a.cs", "--nota", "x"]).unwrap_err().contains("parametro sconosciuto --nota"));
    assert!(run(&["evidenzia", "a.cs", "0"]).is_err());
    assert!(run(&["leggi", "a.cs", "--da"]).unwrap_err().contains("vuole un valore"));
    assert!(run(&["percorso", "-"]).unwrap_err().contains("JSON del percorso non valido"));
}

/// REQ-377, REQ-399, REQ-401, REQ-403: `compila`, `avvia` e `output`, con la cartella corrente se manca il percorso.
#[test]
fn build_start_and_output_from_the_command_line() {
    let here = root().to_string_lossy().into_owned();
    let (r, _) = request(&["compila"]);
    assert_eq!((r.comando.as_str(), r.argomenti.clone()), ("compila", json!({ "percorso": here })));
    let (r, _) = request(&["compila", "Officina"]);
    assert_eq!(r.argomenti["percorso"], root().join("Officina").to_string_lossy().as_ref());
    let (r, _) = request(&["avvia", "--configurazione", "Officina.Console", "--debugger"]);
    assert_eq!(r.argomenti, json!({ "percorso": here, "configurazione": "Officina.Console", "debugger": true }));
    let (r, _) = request(&["avvia", "Officina"]);
    assert_eq!((r.argomenti["configurazione"].is_null(), r.argomenti["debugger"].as_bool()), (true, Some(false)));
    let (r, _) = request(&["output", "--compilazione", "--righe", "50"]);
    assert_eq!(r.argomenti, json!({ "percorso": here, "compilazione": true, "righe": 50 }));
    assert!(run(&["compila", "a", "b"]).unwrap_err().starts_with("Uso: fantino compila"));
    assert!(run(&["compila", "--debugger"]).unwrap_err().contains("parametro sconosciuto --debugger"));
    assert!(run(&["output", "--righe", "0"]).unwrap_err().contains("--righe non valido"));
    assert!(run(&["avvia", "--configurazione"]).unwrap_err().contains("vuole un valore"));
    assert!(matches!(run(&["avvia", "--help"]), Ok(Parsed::Help(h)) if h.contains("--configurazione")));
    assert!(matches!(run(&[]), Ok(Parsed::Help(h)) if h.contains("compila") && h.contains("output")));
    assert!(check(&Request::new("output", json!({ "percorso": here, "righe": 9000 }))).is_ok());
    assert_eq!(check(&Request::new("output", json!({ "percorso": here, "righe": 0 }))).unwrap_err().code(), 2);
    assert_eq!(check(&Request::new("avvia", json!({ "percorso": here, "configurazione": " " }))).unwrap_err().code(), 2);
    assert!(check(&Request::new("compila", json!({ "percorso": here, "futuro": 1 }))).unwrap_err().testo.contains("non è compatibile"));
    // REQ-376: non aprono Fantino; aspettano la fine della compilazione oltre i 10 minuti dei comandi che mostrano.
    for c in ["compila", "avvia", "output"] {
        assert!(!shows(&Request::new(c, json!({}))), "{c}");
    }
    assert!(super::args::answer_time("compila") > super::args::answer_time("apri"));
    assert_eq!(super::args::answer_time("output"), super::args::answer_time("stato"));
}

/// REQ-393: righe scelte, file binari e file oltre 10 MB.
#[test]
fn reads_lines() {
    let lines = read::slice("uno\r\ndue\ntre\n", Some(2), None).unwrap();
    assert_eq!((lines.testo.as_str(), lines.da, lines.a, lines.righe), ("due\ntre", 2, 3, 3));
    assert_eq!(read::slice("uno\ndue", None, Some(1)).unwrap().testo, "uno");
    assert_eq!(read::slice("uno\ndue", Some(9), None).unwrap_err(), "Il file ha 2 righe");
    assert_eq!(read::slice("", None, None).unwrap().testo, "");

    let d = temp("leggi");
    std::fs::write(d.join("dati.bin"), [0u8, 1, 2, 3, 0, 0]).unwrap();
    assert!(read::from_disk(&d, &d.join("dati.bin"), None, None).unwrap_err().ends_with("non si può aprire come testo: file binario"));
    assert!(read::check_text(&d, &d.join("manca.cs")).unwrap_err().starts_with("File non trovato"));
    let big = d.join("grande.txt");
    let row = "x".repeat(99) + "\n";
    std::fs::write(&big, row.repeat(110_000)).unwrap();
    assert!(read::from_disk(&d, &big, None, None).unwrap_err().contains("più grande di 10 MB"));
    let part = read::from_disk(&d, &big, Some(109_999), Some(200_000)).unwrap();
    assert_eq!((part.da, part.a, part.righe, part.testo.len()), (109_999, 110_000, 110_000, 199));
    // Oltre 8 MB di testo la risposta non starebbe nel canale: si chiede un intervallo più piccolo.
    assert!(read::from_disk(&d, &big, Some(1), Some(110_000)).unwrap_err().contains("indica un intervallo più piccolo"));
    // Un file grande in UTF-16 si decodifica come nell'editor.
    let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain("città\n".repeat(1_100_000).encode_utf16().flat_map(u16::to_le_bytes)).collect();
    std::fs::write(d.join("largo.txt"), wide).unwrap();
    assert_eq!(read::from_disk(&d, &d.join("largo.txt"), Some(3), Some(4)).unwrap().testo, "città\ncittà");
    std::fs::remove_dir_all(&d).unwrap();
}

/// REQ-391: risultati con file, riga, colonna e testo, in ordine; oltre il limite «2000+».
#[test]
fn searches_the_project() {
    let d = temp("cerca");
    std::fs::write(d.join("b.cs"), "var x = 1;\n  decimal Totale = 0; // Totale\n").unwrap();
    std::fs::write(d.join("a.cs"), "Totale();\n").unwrap();
    let found = find::find(&d, &Search { testo: "totale".into(), ..Search::default() }).unwrap();
    let got: Vec<_> = found.risultati.iter().map(|i| (i.file.as_str(), i.riga, i.colonna)).collect();
    assert_eq!(got, [("a.cs", 1, 1), ("b.cs", 2, 11)]);
    assert!(!found.oltre);
    assert!(find::text(&found).starts_with("2 risultati\na.cs:1:1: Totale();"));
    assert!(find::find(&d, &Search { testo: "totale".into(), maiuscole: true, ..Search::default() }).unwrap().risultati.is_empty());
    std::fs::write(d.join("molti.txt"), "riga\n".repeat(2100)).unwrap();
    let many = find::find(&d, &Search { testo: "riga".into(), ..Search::default() }).unwrap();
    assert!(many.oltre && many.risultati.len() == 2000);
    assert!(find::text(&many).starts_with("2000+ risultati"));
    assert!(find::find(&d, &Search { testo: "(".into(), regex: true, ..Search::default() }).unwrap_err().starts_with("Espressione regolare non valida"));
    std::fs::remove_dir_all(&d).unwrap();
}

/// REQ-394: tappe valide nello stesso progetto, o il numero della tappa sbagliata con il motivo.
#[test]
fn plans_a_tour() {
    let base = temp("percorso");
    let root = || base.clone();
    std::fs::create_dir_all(base.join("Officina")).unwrap();
    std::fs::create_dir_all(base.join("Magazzino")).unwrap();
    let officina = Recent::new(root().join("Officina"));
    let projects = [officina.clone(), Recent::new(root().join("Magazzino"))];
    let stop = |file: &str, riga: u32| Stop { file: file.into(), riga, fine: None, nota: "nota".into() };
    let tour_of = |tappe: Vec<Stop>| Tour { titolo: "Ordini".into(), tappe, cartella: root().join("Officina").to_string_lossy().into_owned() };
    let p = tour::plan(&projects, &tour_of(vec![stop("src/A.cs", 3), Stop { fine: Some(9), ..stop(&root().join("Officina/B.cs").to_string_lossy(), 4) }])).unwrap();
    assert_eq!(p.progetto, officina);
    assert_eq!(p.tappe.iter().map(|s| (s.file.as_str(), s.riga, s.fine)).collect::<Vec<_>>(), [("src/A.cs", 3, 3), ("B.cs", 4, 9)]);
    let err = |tappe| tour::plan(&projects, &tour_of(tappe)).unwrap_err();
    assert!(err(vec![]).starts_with("Il percorso deve avere da 1 a 200 tappe"));
    assert_eq!(err(vec![stop("a.cs", 1), stop("b.cs", 0)]), "Tappa 2: le righe partono da 1");
    assert!(err(vec![stop("a.cs", 1), stop("../Magazzino/m.cs", 1)]).starts_with("Tappa 2: "));
    assert!(err(vec![stop("../Altrove/x.cs", 1)]).contains("non appartiene a nessun progetto"));
    assert!(err(vec![Stop { fine: Some(1), ..stop("a.cs", 5) }]).starts_with("Tappa 1: la riga di fine"));
    assert!(err((0..201).map(|i| stop("a.cs", i + 1)).collect()).contains("ne ha 201"));
    let mut relative = tour_of(vec![stop("a.cs", 1)]);
    relative.cartella = "Officina".into();
    assert!(tour::plan(&projects, &relative).unwrap_err().starts_with("Cartella del percorso non valida"));
    std::fs::remove_dir_all(&base).unwrap();
}

/// REQ-389, REQ-390: ultimo commit, versione indicata, file non in Git e proposta per un file nuovo.
#[test]
fn diff_plans() {
    let d = temp("diff");
    let git = |args: &[&str]| crate::git::git(&d, args).unwrap();
    git(&["init", "-q"]);
    std::fs::write(d.join("a.cs"), "uno\n").unwrap();
    git(&["add", "a.cs"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base"]);
    std::fs::write(d.join("a.cs"), "uno\ndue\n").unwrap();
    std::fs::write(d.join("nuovo.cs"), "x\n").unwrap();
    let plan = |before: Option<&str>, disk: Option<&str>| diff::Plan { before: before.map(Into::into), disk: disk.map(Into::into) };
    assert_eq!(diff::head(&d, "a.cs").unwrap(), plan(Some("uno\n"), Some("uno\ndue\n")));
    assert_eq!(diff::head(&d, "nuovo.cs").unwrap_err(), "nuovo.cs: file non in Git");
    assert_eq!(diff::version(&d, "a.cs", "HEAD").unwrap(), plan(Some("uno\n"), Some("uno\ndue\n")));
    assert_eq!(diff::version(&d, "nuovo.cs", "HEAD").unwrap(), plan(None, Some("x\n")));
    assert_eq!(diff::version(&d, "a.cs", "non-esiste").unwrap_err(), "Versione non-esiste non trovata");
    assert_eq!(diff::version(&d, "a.cs", "--all").unwrap_err(), "Versione --all non trovata");
    assert_eq!(diff::proposal(&d, "manca.cs").unwrap(), plan(None, None));
    assert_eq!(diff::proposal(&d, "a.cs").unwrap(), plan(None, Some("uno\ndue\n")));
    // REQ-389: file nel commit ma eliminato dal disco.
    std::fs::remove_file(d.join("a.cs")).unwrap();
    assert_eq!(diff::version(&d, "a.cs", "HEAD").unwrap(), plan(Some("uno\n"), None));
    assert_eq!(diff::head(&d, "a.cs").unwrap(), plan(Some("uno\n"), None));
    std::fs::remove_dir_all(&d).unwrap();
}
