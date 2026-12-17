//! Prove dell'indice (REQ-524 - REQ-535): salvataggio e ricarica, indice rovinato, aggiornamento per file,
//! raffiche di cambiamenti, file troppo grandi o non leggibili, progetti uno dentro l'altro.
use super::build::Throttle;
use super::index::Index;
use super::store::{LoadError, prune, store_dir};
use super::tests_resolve::base;
use super::tests_util::progetto;
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn cartella(nome: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("fantino-dati-{nome}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn salva_e_ricarica_senza_rileggere() {
    let mut p = base();
    let dati = cartella("salva");
    let dir = store_dir(&dati, &p.dir);
    p.idx.save(&dir).unwrap();
    let mut idx = Index::load(&dir, &p.dir).unwrap();
    let (a, b) = (p.idx.stats(), idx.stats());
    assert_eq!((a.files, a.decls, a.strings), (b.files, b.decls, b.strings));
    // REQ-529: nessun file cambiato, nessun file riletto.
    let elenco = crate::files::list(&p.dir);
    assert_eq!(idx.refresh(&elenco, &|| false), Some(0));
    p.idx = idx;
    assert_eq!(p.vai("Web/Servizio.cs", "o.|Totale = 1"), "certo Dati/Ordine.cs:10 Property");
    // Un file cambiato con la stessa dimensione si riconosce dal contenuto.
    let percorso = p.dir.join("Dati/Ordine.Parte.cs");
    let testo = std::fs::read_to_string(&percorso).unwrap().replace("Nota", "Noto");
    std::fs::write(&percorso, testo).unwrap();
    assert_eq!(p.idx.refresh(&elenco, &|| false), Some(1));
    assert!(p.vai("Web/Servizio.cs", "o.|Nota").starts_with("nessuno"));
    let _ = std::fs::remove_dir_all(dati);
}

/// REQ-533: rovinato, scritto a metà o di un altro formato vale come da ricostruire, e si cancella.
#[test]
fn indice_rovinato() {
    let mut p = base();
    let dati = cartella("rovinato");
    let dir = store_dir(&dati, &p.dir);
    assert!(matches!(Index::load(&dir, &p.dir), Err(LoadError::Missing)));
    let file = dir.join("indice.bin");
    let guasti: [fn(&mut Vec<u8>); 3] = [
        |b| {
            let n = b.len() / 2;
            b[n] ^= 0x55;
        },
        |b| b.truncate(b.len() / 2),
        // Versione del formato diversa: il byte dopo l'intestazione.
        |b| b[8] = b[8].wrapping_add(1),
    ];
    for guasto in guasti {
        p.idx.save(&dir).unwrap();
        let mut b = std::fs::read(&file).unwrap();
        guasto(&mut b);
        std::fs::write(&file, b).unwrap();
        assert!(matches!(Index::load(&dir, &p.dir), Err(LoadError::Invalid)));
        assert!(!file.exists());
    }
    // L'indice di un'altra cartella non vale.
    p.idx.save(&dir).unwrap();
    assert!(matches!(Index::load(&dir, &p.dir.join("altro")), Err(LoadError::Invalid)));
    let _ = std::fs::remove_dir_all(dati);
}

/// REQ-530: file creati, cambiati, rinominati ed eliminati, letti per percorso.
#[test]
fn aggiorna_per_file() {
    let mut p = base();
    let nuovo = p.dir.join("Dati/Fattura.cs");
    std::fs::write(&nuovo, "namespace Sistema.Dati;\npublic class Fattura { public int Anno; }\n").unwrap();
    std::fs::write(p.dir.join("Web/UsaFattura.cs"), "using Sistema.Dati;\nnamespace Sistema.Web;\nclass UsaFattura { Fattura f; }\n").unwrap();
    // I file nuovi entrano con l'elenco completo, che rispetta `.gitignore`; per percorso si rileggono quelli noti.
    assert_eq!(p.idx.update(&["Dati/Fattura.cs".into()], &|| false), Some(0));
    assert_eq!(p.idx.refresh(&crate::files::list(&p.dir), &|| false), Some(2));
    assert_eq!(p.vai("Web/UsaFattura.cs", "{ |Fattura f"), "certo Dati/Fattura.cs:2 Class");
    std::fs::write(&nuovo, "namespace Sistema.Dati;\n\npublic class Fattura { public int Anno; }\n").unwrap();
    assert_eq!(p.idx.update(&["Dati/Fattura.cs".into()], &|| false), Some(1));
    assert_eq!(p.vai("Web/UsaFattura.cs", "{ |Fattura f"), "certo Dati/Fattura.cs:3 Class");
    // Rinomina: il vecchio percorso sparisce, il nuovo entra con l'elenco.
    std::fs::rename(&nuovo, p.dir.join("Dati/Ricevuta.cs")).unwrap();
    assert_eq!(p.idx.refresh(&crate::files::list(&p.dir), &|| false), Some(2));
    assert_eq!(p.vai("Web/UsaFattura.cs", "{ |Fattura f"), "certo Dati/Ricevuta.cs:3 Class");
    // Cartella eliminata: si tolgono tutti i suoi file.
    std::fs::remove_dir_all(p.dir.join("Isolato")).unwrap();
    p.idx.update(&["Isolato".into()], &|| false);
    assert!(p.idx.file("Isolato/SoloQui.cs").is_none());
    // Interrotto: nessun cambiamento.
    std::fs::write(p.dir.join("Dati/Ricevuta.cs"), "namespace Sistema.Dati;\n").unwrap();
    assert_eq!(p.idx.update(&["Dati/Ricevuta.cs".into()], &|| true), None);
    // La riga si calcola sul testo attuale, quindi qui conta solo che la dichiarazione resti.
    assert!(p.vai("Web/UsaFattura.cs", "{ |Fattura f").starts_with("certo Dati/Ricevuta.cs:"));
    // I file di bin e obj restano fuori anche se arrivano nell'elenco (REQ-526).
    std::fs::create_dir_all(p.dir.join("Web/obj")).unwrap();
    std::fs::write(p.dir.join("Web/obj/Gen.cs"), "class Gen {}").unwrap();
    p.idx.refresh(&["Web/obj/Gen.cs".to_string()], &|| false);
    assert!(p.idx.file("Web/obj/Gen.cs").is_none());
}

/// REQ-530, REQ-532: un file riscritto di continuo si rilegge al massimo due volte al secondo e l'ultima versione
/// entra entro un secondo; una raffica di molti file si legge una volta sola, quando si ferma.
#[test]
fn raffiche_di_cambiamenti() {
    let t0 = Instant::now();
    let ms = |n: u64| t0 + Duration::from_millis(n);
    let mut th = Throttle::default();
    let mut letture = vec![];
    for n in (0..3000).step_by(100) {
        th.touch("A.cs", ms(n));
        for k in (n..n + 100).step_by(10) {
            if !th.due(ms(k)).is_empty() {
                letture.push(k);
            }
        }
    }
    for k in (3000..4100).step_by(10) {
        if !th.due(ms(k)).is_empty() {
            letture.push(k);
        }
    }
    assert!(letture.windows(2).all(|w| w[1] - w[0] >= 500), "{letture:?}");
    assert!(*letture.last().unwrap() <= 2900 + 1000, "{letture:?}");
    assert!(th.next().is_none());
    // Raffica: 1000 file in mezzo secondo, letti insieme quando smettono di cambiare.
    let mut th = Throttle::default();
    for i in 0..1000u64 {
        th.touch(&format!("F{i}.cs"), ms(i / 2));
        assert!(th.due(ms(i / 2)).is_empty());
    }
    assert!(th.due(ms(700)).is_empty());
    assert_eq!(th.due(ms(1000)).len(), 1000);
}

/// REQ-535: file troppo grandi o non leggibili.
#[test]
fn file_troppo_grandi_o_non_leggibili() {
    let grande = format!("class Grande {{ }}\n{}", "// riempimento\n".repeat(800_000));
    let p = progetto("file", &[("Grande.cs", &grande), ("Rotto.cs", "class Rotto { }")]);
    std::fs::write(p.dir.join("Rotto.cs"), b"\xef\xbb\xbfclass Rotto { \xff }").unwrap();
    let mut p = p;
    p.idx.update(&["Rotto.cs".into()], &|| false);
    assert_eq!(p.vai("Grande.cs", "class |Grande"), "nessuno: File troppo grande per la navigazione");
    assert_eq!(super::tests_util::breve(&p.idx.declaration("Rotto.cs", 1, 8, &HashMap::new())), "nessuno: File non leggibile per la navigazione");
}

/// REQ-527, REQ-534: una cartella dell'indice per progetto, anche uno dentro l'altro; i progetti non recenti si
/// cancellano.
#[test]
fn progetti_uno_dentro_l_altro() {
    let p = progetto(
        "annidati",
        &[("Fuori.cs", "namespace Fuori;\nclass A { }\n"), ("dentro/Dentro.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"), ("dentro/B.cs", "namespace Dentro;\nclass B { A a; }\n")],
    );
    let dentro = p.dir.join("dentro");
    let elenco = crate::files::list(&dentro);
    let mut interno = Index::build(&dentro, &elenco, &|| false, &|_, _| {}).unwrap();
    assert_eq!(interno.stats().files, 2);
    let dati = cartella("annidati");
    let (d1, d2) = (store_dir(&dati, &p.dir), store_dir(&dati, &dentro));
    assert_ne!(d1, d2);
    let mut esterno = Index::build(&p.dir, &crate::files::list(&p.dir), &|| false, &|_, _| {}).unwrap();
    esterno.save(&d1).unwrap();
    interno.save(&d2).unwrap();
    assert_eq!(prune(&dati, std::slice::from_ref(&dentro)), 1);
    assert!(!d1.exists() && d2.exists());
    let _ = std::fs::remove_dir_all(dati);
}
