//! Prove dell'indice (REQ-524 - REQ-535): salvataggio e ricarica, indice rovinato, aggiornamento per file,
//! raffiche di cambiamenti, file troppo grandi o non leggibili, progetti uno dentro l'altro.
use super::build::Throttle;
use super::index::Index;
use super::store::{LoadError, prune, store_dir};
use super::tests_resolve::base;
use super::tests_util::sample_project;
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn data_folder(name: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("fantino-dati-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn saves_and_reloads_without_rereading() {
    let mut p = base();
    let data = data_folder("salva");
    let dir = store_dir(&data, &p.dir);
    p.idx.save(&dir).unwrap();
    let mut idx = Index::load(&dir, &p.dir).unwrap();
    let (a, b) = (p.idx.stats(), idx.stats());
    assert_eq!((a.files, a.decls, a.strings), (b.files, b.decls, b.strings));
    // REQ-529: nessun file cambiato, nessun file riletto.
    let listed = crate::files::list(&p.dir);
    assert_eq!(idx.refresh(&listed, &|| false), Some(0));
    p.idx = idx;
    assert_eq!(p.go("Web/Servizio.cs", "o.|Totale = 1"), "certo Dati/Ordine.cs:10 Property");
    // Un file cambiato con la stessa dimensione si riconosce dal contenuto.
    let path = p.dir.join("Dati/Ordine.Parte.cs");
    let text = std::fs::read_to_string(&path).unwrap().replace("Nota", "Noto");
    std::fs::write(&path, text).unwrap();
    assert_eq!(p.idx.refresh(&listed, &|| false), Some(1));
    assert!(p.go("Web/Servizio.cs", "o.|Nota").starts_with("nessuno"));
    let _ = std::fs::remove_dir_all(data);
}

/// REQ-533: rovinato, scritto a metà o di un altro formato vale come da ricostruire, e si cancella.
#[test]
fn corrupted_index() {
    let mut p = base();
    let data = data_folder("rovinato");
    let dir = store_dir(&data, &p.dir);
    assert!(matches!(Index::load(&dir, &p.dir), Err(LoadError::Missing)));
    let file = dir.join("indice.bin");
    let damages: [fn(&mut Vec<u8>); 3] = [
        |b| {
            let n = b.len() / 2;
            b[n] ^= 0x55;
        },
        |b| b.truncate(b.len() / 2),
        // Versione del formato diversa: il byte dopo l'intestazione.
        |b| b[8] = b[8].wrapping_add(1),
    ];
    for damage in damages {
        p.idx.save(&dir).unwrap();
        let mut b = std::fs::read(&file).unwrap();
        damage(&mut b);
        std::fs::write(&file, b).unwrap();
        assert!(matches!(Index::load(&dir, &p.dir), Err(LoadError::Invalid)));
        assert!(!file.exists());
    }
    // L'indice di un'altra cartella non vale.
    p.idx.save(&dir).unwrap();
    assert!(matches!(Index::load(&dir, &p.dir.join("altro")), Err(LoadError::Invalid)));
    let _ = std::fs::remove_dir_all(data);
}

/// REQ-530: file creati, cambiati, rinominati ed eliminati, letti per percorso.
#[test]
fn updates_per_file() {
    let mut p = base();
    let fresh = p.dir.join("Dati/Fattura.cs");
    std::fs::write(&fresh, "namespace Sistema.Dati;\npublic class Fattura { public int Anno; }\n").unwrap();
    std::fs::write(p.dir.join("Web/UsaFattura.cs"), "using Sistema.Dati;\nnamespace Sistema.Web;\nclass UsaFattura { Fattura f; }\n").unwrap();
    // I file nuovi entrano con l'elenco completo, che rispetta `.gitignore`; per percorso si rileggono quelli noti.
    assert_eq!(p.idx.update(&["Dati/Fattura.cs".into()], &|| false), Some(0));
    assert_eq!(p.idx.refresh(&crate::files::list(&p.dir), &|| false), Some(2));
    assert_eq!(p.go("Web/UsaFattura.cs", "{ |Fattura f"), "certo Dati/Fattura.cs:2 Class");
    std::fs::write(&fresh, "namespace Sistema.Dati;\n\npublic class Fattura { public int Anno; }\n").unwrap();
    assert_eq!(p.idx.update(&["Dati/Fattura.cs".into()], &|| false), Some(1));
    assert_eq!(p.go("Web/UsaFattura.cs", "{ |Fattura f"), "certo Dati/Fattura.cs:3 Class");
    // Rinomina: il vecchio percorso sparisce, il nuovo entra con l'elenco.
    std::fs::rename(&fresh, p.dir.join("Dati/Ricevuta.cs")).unwrap();
    assert_eq!(p.idx.refresh(&crate::files::list(&p.dir), &|| false), Some(2));
    assert_eq!(p.go("Web/UsaFattura.cs", "{ |Fattura f"), "certo Dati/Ricevuta.cs:3 Class");
    // Cartella eliminata: si tolgono tutti i suoi file.
    std::fs::remove_dir_all(p.dir.join("Isolato")).unwrap();
    p.idx.update(&["Isolato".into()], &|| false);
    assert!(p.idx.file("Isolato/SoloQui.cs").is_none());
    // Interrotto: nessun cambiamento.
    std::fs::write(p.dir.join("Dati/Ricevuta.cs"), "namespace Sistema.Dati;\n").unwrap();
    assert_eq!(p.idx.update(&["Dati/Ricevuta.cs".into()], &|| true), None);
    // La riga si calcola sul testo attuale, quindi qui conta solo che la dichiarazione resti.
    assert!(p.go("Web/UsaFattura.cs", "{ |Fattura f").starts_with("certo Dati/Ricevuta.cs:"));
    // I file di bin e obj restano fuori anche se arrivano nell'elenco (REQ-526).
    std::fs::create_dir_all(p.dir.join("Web/obj")).unwrap();
    std::fs::write(p.dir.join("Web/obj/Gen.cs"), "class Gen {}").unwrap();
    p.idx.refresh(&["Web/obj/Gen.cs".to_string()], &|| false);
    assert!(p.idx.file("Web/obj/Gen.cs").is_none());
}

/// REQ-530, REQ-532: un file riscritto di continuo si rilegge al massimo due volte al secondo e l'ultima versione
/// entra entro un secondo; una raffica di molti file si legge una volta sola, quando si ferma.
#[test]
fn bursts_of_changes() {
    let t0 = Instant::now();
    let ms = |n: u64| t0 + Duration::from_millis(n);
    let mut th = Throttle::default();
    let mut reads = vec![];
    for n in (0..3000).step_by(100) {
        th.touch("A.cs", ms(n));
        for k in (n..n + 100).step_by(10) {
            if !th.due(ms(k)).is_empty() {
                reads.push(k);
            }
        }
    }
    for k in (3000..4100).step_by(10) {
        if !th.due(ms(k)).is_empty() {
            reads.push(k);
        }
    }
    assert!(reads.windows(2).all(|w| w[1] - w[0] >= 500), "{reads:?}");
    assert!(*reads.last().unwrap() <= 2900 + 1000, "{reads:?}");
    assert!(th.next().is_none());
    // Raffica: 1000 file in mezzo secondo, letti insieme quando smettono di cambiare.
    let mut th = Throttle::default();
    for i in 0..1000u64 {
        th.touch(&format!("F{i}.cs"), ms(i / 2));
        assert!(th.due(ms(i / 2)).is_empty());
        assert_eq!(th.burst(), i >= 200, "oltre 200 file si chiede la scansione completa");
    }
    assert!(th.due(ms(700)).is_empty());
    assert_eq!(th.due(ms(1000)).len(), 1000);
}

/// REQ-535: file troppo grandi o non leggibili.
#[test]
fn files_too_large_or_unreadable() {
    let grande = format!("class Grande {{ }}\n{}", "// riempimento\n".repeat(800_000));
    let p = sample_project("file", &[("Grande.cs", &grande), ("Rotto.cs", "class Rotto { }")]);
    std::fs::write(p.dir.join("Rotto.cs"), b"\xef\xbb\xbfclass Rotto { \xff }").unwrap();
    let mut p = p;
    p.idx.update(&["Rotto.cs".into()], &|| false);
    assert_eq!(p.go("Grande.cs", "class |Grande"), "nessuno: File troppo grande per la navigazione");
    assert_eq!(super::tests_util::brief(&p.idx.declaration("Rotto.cs", 1, 8, &HashMap::new())), "nessuno: File non leggibile per la navigazione");
}

/// REQ-527, REQ-534: una cartella dell'indice per progetto, anche uno dentro l'altro; i progetti non recenti si
/// cancellano.
#[test]
fn nested_projects() {
    let p = sample_project(
        "annidati",
        &[("Fuori.cs", "namespace Fuori;\nclass A { }\n"), ("dentro/Dentro.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"), ("dentro/B.cs", "namespace Dentro;\nclass B { A a; }\n")],
    );
    let inner_dir = p.dir.join("dentro");
    let listed = crate::files::list(&inner_dir);
    let mut inner = Index::build(&inner_dir, &listed, &|| false, &|_, _| {}).unwrap();
    assert_eq!(inner.stats().files, 2);
    let data = data_folder("annidati");
    let (d1, d2) = (store_dir(&data, &p.dir), store_dir(&data, &inner_dir));
    assert_ne!(d1, d2);
    let mut outer = Index::build(&p.dir, &crate::files::list(&p.dir), &|| false, &|_, _| {}).unwrap();
    outer.save(&d1).unwrap();
    inner.save(&d2).unwrap();
    assert_eq!(prune(&data, std::slice::from_ref(&inner_dir)), 1);
    assert!(!d1.exists() && d2.exists());
    let _ = std::fs::remove_dir_all(data);
}

/// REQ-515, REQ-516: con `\r\n` e caratteri di più byte le posizioni sono le stesse dal disco e dal testo `\n` di una
/// scheda, e un byte fuori posto dà un risultato assente invece di un panic.
#[test]
fn crlf_and_multibyte_text() {
    let src = "namespace N;\r\nclass Èta { public int Età; }\r\nclass Uso { int F(Èta x) => x.Età; }\r\n";
    let p = sample_project("crlf", &[("N.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"), ("Uso.cs", src)]);
    let lf = src.replace("\r\n", "\n");
    let use_line = lf.lines().nth(2).unwrap();
    let column = use_line[..use_line.find("x.Età").unwrap() + 2].encode_utf16().count() as u32 + 1;
    let decl_line = lf.lines().nth(1).unwrap();
    let decl_column = decl_line[..decl_line.find("Età;").unwrap()].encode_utf16().count() as u32 + 1;
    let tab = HashMap::from([("Uso.cs".to_string(), lf.clone())]);
    let crlf_tab = HashMap::from([("Uso.cs".to_string(), src.to_string())]);
    for unsaved in [HashMap::new(), tab, crlf_tab] {
        match p.idx.declaration("Uso.cs", 3, column, &unsaved) {
            super::Lookup::Found { targets, certain: true, .. } => {
                let t = &targets[0];
                assert_eq!((t.line, t.column, t.len, t.text.as_str()), (2, decl_column, 3, "class Èta { public int Età; }"));
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(super::result::line_col("aÈb", 2), None);
}

/// REQ-535: l'esclusione la decide il file su disco, non la lunghezza del testo della scheda.
#[test]
fn exclusion_follows_the_file_on_disk() {
    let big = format!("namespace N;\nclass Grande {{ int X; int F() => X; }}\n//{}\n", "x".repeat(super::file::MAX_SIZE as usize));
    let p = sample_project("esclusione", &[
        ("N.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
        ("Grande.cs", &big),
        ("Piccolo.cs", "namespace N;\nclass Piccolo { int X; int F() => X; }\n"),
    ]);
    let column = "class Grande { int X; int F() => ".encode_utf16().count() as u32 + 1;
    // Su disco oltre il limite: il testo corto della scheda non lo fa rientrare.
    let tab = HashMap::from([("Grande.cs".to_string(), "namespace N;\nclass Grande { int X; int F() => X; }\n".to_string())]);
    assert_eq!(super::tests_util::brief(&p.idx.declaration("Grande.cs", 2, column, &tab)), "nessuno: File troppo grande per la navigazione");
    // Su disco piccolo: la scheda vale anche se il suo testo supera il limite.
    let long = big.replace("Grande", "Piccolo");
    let tab = HashMap::from([("Piccolo.cs".to_string(), long)]);
    let column = "class Piccolo { int X; int F() => ".encode_utf16().count() as u32 + 1;
    assert_eq!(super::tests_util::brief(&p.idx.declaration("Piccolo.cs", 2, column, &tab)), "certo Piccolo.cs:2 Field");
}
