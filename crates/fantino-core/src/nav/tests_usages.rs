//! Prove degli utilizzi (REQ-567 - REQ-570) e di classe madre e derivate (REQ-571 - REQ-573).
use super::tests_resolve::base;
use super::tests_util::{brief, position};
use super::usages::Usages;
use std::collections::HashMap;
use std::time::Duration;
use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;

fn listed(u: &Usages) -> Vec<String> {
    u.targets.iter().map(|t| format!("{} {}:{}:{}", if t.certain { "certo" } else { "possibile" }, t.path, t.line, t.column)).collect()
}

#[test]
fn finds_usages() {
    let p = base();
    let empty = HashMap::new();
    let find = |path: &str, mark: &str| {
        let (l, c) = position(&p.dir, path, mark);
        p.idx.usages(path, l, c, &empty, &|| false, &|_| {})
    };
    // Proprietà: usi certi in più file, non il commento né l'uso su un tipo esterno.
    let u = find("Dati/Ordine.cs", "public decimal |Totale").unwrap();
    assert_eq!(
        listed(&u),
        [
            "certo Web/Indizi.cs:8:19",
            "certo Web/Servizio.cs:12:11",
            "certo Web/Servizio.cs:19:29",
            "certo Web/Servizio.cs:21:31",
            "certo Web/Servizio.cs:30:34",
        ]
    );
    assert_eq!(u.title(), "Utilizzi di Totale: 5");
    assert!(u.complete);
    // Da un uso si arriva agli stessi utilizzi, che non comprendono la dichiarazione.
    let from_use = find("Web/Servizio.cs", "o.|Totale = 1").unwrap();
    assert_eq!(listed(&from_use), listed(&u));
    // Tipo: costruttori, tipi scritti e `nameof`; le parti `partial` non sono utilizzi (REQ-568).
    let t = find("Dati/Ordine.Parte.cs", "partial class |Ordine").unwrap();
    let rows = listed(&t);
    assert!(rows.contains(&"certo Web/Servizio.cs:8:13".to_string()), "{rows:?}");
    assert!(rows.contains(&"certo Web/Servizio.cs:8:33".to_string()), "{rows:?}");
    assert!(rows.contains(&"certo Web/Servizio.cs:21:24".to_string()), "{rows:?}");
    assert!(rows.contains(&"certo Web/Servizio.cs:30:25".to_string()), "{rows:?}");
    assert!(!rows.iter().any(|r| r.contains("Ordine.Parte.cs:2") || r.starts_with("possibile")), "{rows:?}");
    // Attributo usato senza suffisso (REQ-547).
    let a = find("Dati/Altro.cs", "class |ObsoletoAttribute").unwrap();
    assert_eq!(listed(&a), ["certo Web/Servizio.cs:41:6"]);
    // Variabile locale: solo nel suo file, sempre certa.
    let l = find("Web/Servizio.cs", "var |o = new Ordine();").unwrap();
    assert_eq!(l.certain, 9);
    assert!(listed(&l).iter().all(|r| r.starts_with("certo Web/Servizio.cs:")));
    // Dichiarazione non certa: si sceglie prima tra le possibili.
    let e = find("Web/Rami.cs", "=> |Valore;").unwrap_err();
    assert!(brief(&e).starts_with("possibile Web/Rami.cs:5"), "{}", brief(&e));
    // Nessun utilizzo.
    let n = find("Dati/Ordine.cs", "private int |segreto").unwrap();
    assert_eq!(n.title(), "Nessun utilizzo di segreto nel progetto");
}

/// REQ-570: le righe arrivano man mano, la ricerca si ferma e vale il testo non salvato.
#[test]
fn progressive_and_unsaved_usages() {
    let p = base();
    let (l, c) = position(&p.dir, "Dati/Ordine.cs", "public decimal |Totale");
    let arrivate = Mutex::new(vec![]);
    let u = p.idx.usages("Dati/Ordine.cs", l, c, &HashMap::new(), &|| false, &|v| arrivate.lock().unwrap().push(v.len())).unwrap();
    // Il primo elenco, vuoto, dice che la ricerca nei file è cominciata.
    let arrivate = arrivate.into_inner().unwrap();
    assert_eq!(arrivate[0], 0);
    assert_eq!(arrivate.iter().sum::<usize>(), u.targets.len());
    // Fermata già nella lettura del file di partenza: nessuna riga, e l'esito che l'interfaccia non mostra.
    let stopped = p.idx.usages("Dati/Ordine.cs", l, c, &HashMap::new(), &|| true, &|_| {}).unwrap_err();
    assert_eq!(brief(&stopped), "nessuno: Richiesta annullata");
    // Fermata dopo il primo elenco: risultati parziali.
    let begun = std::sync::atomic::AtomicBool::new(false);
    let partial = p.idx.usages("Dati/Ordine.cs", l, c, &HashMap::new(), &|| begun.load(Relaxed), &|_| begun.store(true, Relaxed)).unwrap();
    assert!(!partial.complete && partial.targets.is_empty());
    let mut unsaved = HashMap::new();
    unsaved.insert("Web/Nuovo.cs".to_string(), "using Sistema.Dati;\nnamespace Sistema.Web;\nclass Nuovo { decimal M(Ordine o) => o.Totale; }\n".to_string());
    let with_unsaved = p.idx.usages("Dati/Ordine.cs", l, c, &unsaved, &|| false, &|_| {}).unwrap();
    assert!(listed(&with_unsaved).contains(&"certo Web/Nuovo.cs:3:40".to_string()), "{:?}", listed(&with_unsaved));
}

#[test]
fn base_class_and_derived() {
    let p = base();
    let empty = HashMap::new();
    let up = |path: &str, mark: &str| {
        let (l, c) = position(&p.dir, path, mark);
        brief(&p.idx.bases(path, l, c, &empty, &|| false))
    };
    let down = |path: &str, mark: &str| {
        let (l, c) = position(&p.dir, path, mark);
        brief(&p.idx.derived(path, l, c, &empty, &|| false))
    };
    let o = "Dati/Ordine.cs";
    // REQ-571: tipi da cui eredita, anche da un uso del tipo.
    assert_eq!(up(o, "partial class |Ordine :"), "certo Dati/Ordine.cs:2 Class, Dati/Altro.cs:6 Interface");
    assert_eq!(up("Web/Servizio.cs", "private |Ordine ordine"), "certo Dati/Ordine.cs:2 Class, Dati/Altro.cs:6 Interface");
    assert_eq!(up("Dati/Altro.cs", "public class |Cliente"), "nessuno: Cliente non ha tipi da cui eredita");
    assert_eq!(up("Dati/Altro.cs", "class |ObsoletoAttribute"), "nessuno: ObsoletoAttribute eredita solo da tipi fuori dal progetto: Attribute");
    // Membro sovrascritto e implementato.
    assert_eq!(up(o, "public override void |Salva"), "certo Dati/Ordine.cs:5 Method, Dati/Altro.cs:6 Method");
    // REQ-572: derivate e override.
    assert_eq!(down(o, "public class |Documento"), "certo Dati/Ordine.cs:8 Class");
    assert_eq!(down(o, "public virtual void |Salva"), "certo Dati/Ordine.cs:12 Method");
    assert_eq!(down("Dati/Altro.cs", "interface IOrdine { void |Salva"), "certo Dati/Ordine.cs:12 Method");
    assert_eq!(down("Dati/Altro.cs", "public class |Cliente"), "nessuno: Nessuna classe derivata da Cliente nel progetto");
    assert_eq!(down(o, "public decimal |Totale"), "nessuno: Nessun override o implementazione di Totale nel progetto");
}

/// REQ-571, REQ-572: un membro implementa l'interfaccia più vicina; le implementazioni esplicite non sono membri base.
#[test]
fn nested_interfaces() {
    let p = super::tests_util::sample_project(
        "interfacce",
        &[(
            "Gestori.cs",
            "namespace Eventi;\n\
             public interface IGestore { void Gestisci(object e); }\n\
             public interface IGestore<T> : IGestore\n{\n    void Gestisci(T e);\n    void IGestore.Gestisci(object e) => Gestisci((T)e);\n}\n\
             public class Ordini : IGestore<int> { public void Gestisci(int e) { } }\n\
             public interface IStampa { void Stampa(int n); void Stampa(string s); }\n\
             public class Stampante : IStampa { public void Stampa(int n) { } public void Stampa(string s) { } }\n",
        )],
    );
    let empty = HashMap::new();
    let (l, c) = position(&p.dir, "Gestori.cs", "public void |Gestisci(int e)");
    assert_eq!(brief(&p.idx.bases("Gestori.cs", l, c, &empty, &|| false)), "certo Gestori.cs:5 Method");
    let (l, c) = position(&p.dir, "Gestori.cs", "void |Gestisci(T e)");
    assert_eq!(brief(&p.idx.derived("Gestori.cs", l, c, &empty, &|| false)), "certo Gestori.cs:8 Method");
    let (l, c) = position(&p.dir, "Gestori.cs", "public interface IGestore { void |Gestisci");
    assert_eq!(brief(&p.idx.derived("Gestori.cs", l, c, &empty, &|| false)), "certo Gestori.cs:6 Method");
    // Overload con lo stesso numero di parametri: decidono i tipi scritti.
    let (l, c) = position(&p.dir, "Gestori.cs", "public void Stampa(int n) { } public void |Stampa(string s)");
    assert_eq!(brief(&p.idx.bases("Gestori.cs", l, c, &empty, &|| false)), "certo Gestori.cs:9 Method");
    let (l, c) = position(&p.dir, "Gestori.cs", "void |Stampa(int n); void");
    let d = p.idx.derived("Gestori.cs", l, c, &empty, &|| false);
    assert_eq!(brief(&d), "certo Gestori.cs:10 Method");
    let super::result::Lookup::Found { targets, .. } = d else { panic!() };
    assert_eq!(targets[0].column, 48);
}

/// REQ-570, REQ-531: l'annullamento si controlla in ogni fase, anche dentro un file: lettura dei token, contesto,
/// raccolta delle occorrenze e loro risoluzione, per i membri e per le variabili locali. In un file con 100.000
/// occorrenze, per esempio di codice generato, la ricerca si ferma poco dopo che l'annullamento diventa vero, in
/// qualunque punto della ricerca arrivi: entro un decimo della ricerca intera, o 100 ms se è più breve (vedi `stop_limit`).
#[test]
fn cancel_inside_one_file() {
    let body = "        conto += d.Valore;\n".repeat(100_000);
    let p = super::tests_util::sample_project(
        "annullamento",
        &[
            ("Dati.cs", "namespace Prova;\npublic class Dati { public int Valore; }\n"),
            ("Usi.cs", &format!("namespace Prova;\nclass Usi\n{{\n    int Somma(Dati d)\n    {{\n        int conto = 0;\n{body}        return conto;\n    }}\n}}\n")),
        ],
    );
    let empty = HashMap::new();
    let check = |path: &str, mark: &str| {
        let (l, c) = position(&p.dir, path, mark);
        // Prima una ricerca completa, per sapere quanto dura; poi la stessa, annullata a punti diversi del suo tempo:
        // per la variabile locale i primi cadono nella lettura del file di partenza, per il membro in quella del file
        // con le occorrenze.
        // La più breve di due ricerche complete: la prima è più lenta, perché i file non sono ancora in memoria.
        let mut total = std::time::Duration::MAX;
        for _ in 0..2 {
            let t0 = std::time::Instant::now();
            let all = p.idx.usages(path, l, c, &empty, &|| false, &|_| {}).unwrap();
            assert!(all.complete && all.targets.len() >= 100_000, "{path}: {} utilizzi", all.targets.len());
            total = total.min(t0.elapsed());
        }
        let mut stopped = 0;
        for pct in [5, 15, 30, 45, 60, 75, 90] {
            let at = total * pct / 100;
            let t0 = std::time::Instant::now();
            let u = p.idx.usages(path, l, c, &empty, &|| t0.elapsed() >= at, &|_| {});
            let late = t0.elapsed().saturating_sub(at);
            assert!(late < stop_limit(total), "{path}: fermata {late:?} dopo l'annullamento al {pct}% di {total:?}");
            stopped += usize::from(u.is_err() || u.is_ok_and(|u| !u.complete));
        }
        assert!(stopped >= 5, "{path}: solo {stopped} ricerche fermate");
    };
    check("Dati.cs", "public int |Valore");
    check("Usi.cs", "int |conto = 0");
}

/// REQ-570, REQ-515: il testo non salvato di un file grande si rilegge in una vista dell'indice, e anche quella lettura
/// si ferma con l'annullamento: l'esito è «Richiesta annullata» entro il limite di `stop_limit`.
#[test]
fn cancel_while_reading_unsaved_text() {
    let body = "        conto += 1;\n".repeat(100_000);
    let text = |extra: &str| format!("class Usi\n{{\n    int Somma()\n    {{\n        int conto = 0;{extra}\n{body}        return conto;\n    }}\n}}\n");
    let p = super::tests_util::sample_project("non-salvato", &[("Usi.cs", &text(""))]);
    let unsaved = HashMap::from([("Usi.cs".to_string(), text(" // cambiato"))]);
    let (l, c) = position(&p.dir, "Usi.cs", "int |conto = 0");
    // La vista dell'indice legge il file una volta, poi la ricerca lo rilegge: al 10% del tempo si è nella vista.
    let t0 = std::time::Instant::now();
    assert!(p.idx.usages("Usi.cs", l, c, &unsaved, &|| false, &|_| {}).unwrap().complete);
    let total = t0.elapsed();
    let at = total / 10;
    let t0 = std::time::Instant::now();
    let stopped = p.idx.usages("Usi.cs", l, c, &unsaved, &|| t0.elapsed() >= at, &|_| {}).unwrap_err();
    let late = t0.elapsed().saturating_sub(at);
    assert_eq!(brief(&stopped), "nessuno: Richiesta annullata");
    assert!(late < stop_limit(total), "fermata {late:?} dopo l'annullamento al 10% di {total:?}");
}

/// Ritardo massimo tra l'annullamento e la fine di una ricerca che senza annullamento dura `total`. È proporzionato alla
/// durata misurata, perché su una macchina lenta, come i runner della CI, anche il tratto tra due controlli dura di più;
/// senza il controllo dentro il file il ritardo è invece quasi tutta la parte rimasta della ricerca, cioè secondi.
fn stop_limit(total: Duration) -> Duration {
    (total / 10).max(Duration::from_millis(100))
}

/// REQ-570: anche per una variabile locale le righe arrivano man mano, dopo un primo elenco vuoto.
#[test]
fn local_rows_arrive_while_searching() {
    let body = "        conto += 1;\n".repeat(1_000);
    let p = super::tests_util::sample_project("locali", &[("Usi.cs", &format!("class Usi\n{{\n    int Somma()\n    {{\n        int conto = 0;\n{body}        return conto;\n    }}\n}}\n"))]);
    let (l, c) = position(&p.dir, "Usi.cs", "int |conto = 0");
    let arrived = Mutex::new(vec![]);
    let u = p.idx.usages("Usi.cs", l, c, &HashMap::new(), &|| false, &|v| arrived.lock().unwrap().push(v.len())).unwrap();
    let arrived = arrived.into_inner().unwrap();
    assert_eq!(u.targets.len(), 1_001);
    assert_eq!(arrived[0], 0);
    assert!(arrived.len() > 10 && arrived[1..].iter().all(|&n| n > 0), "{arrived:?}");
    assert_eq!(arrived.iter().sum::<usize>(), u.targets.len());
}

/// Durata della ricerca degli utilizzi dal punto `mark` di `path`, la più breve di tre prove, con `expected` risultati.
fn search_time(files: &[(String, String)], path: &str, mark: &str, expected: usize) -> Duration {
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let p = super::tests_util::sample_project("crescita", &files);
    let (l, c) = position(&p.dir, path, mark);
    let once = || {
        let t0 = std::time::Instant::now();
        let u = p.idx.usages(path, l, c, &HashMap::new(), &|| false, &|_| {}).unwrap();
        assert_eq!(u.targets.len(), expected, "{path}");
        t0.elapsed()
    };
    once().min(once()).min(once())
}

/// REQ-591: con 4 volte le occorrenze la ricerca dura circa 4 volte tanto, non 16 come quando ogni occorrenza scorre
/// tutte le dichiarazioni, tutti i tag o tutta la riga. Il limite è 10 volte, con margine per una macchina lenta o carica
/// e sotto le 16 di una crescita quadratica. `files(n)` dà un progetto con `n` utilizzi.
fn grows_linearly(what: &str, files: impl Fn(usize) -> Vec<(String, String)>, path: &str, mark: &str, n: usize) {
    let small = search_time(&files(n), path, mark, n);
    let large = search_time(&files(4 * n), path, mark, 4 * n);
    assert!(large < small.max(Duration::from_millis(5)) * 10, "{what}: {small:?} con {n} utilizzi, {large:?} con {}", 4 * n);
}

const DATI: &str = "namespace Prova;\npublic class Dati { public int Valore; }\n";

#[test]
fn many_methods_grow_linearly() {
    let files = |n: usize| {
        let methods: String = (0..n).map(|k| format!("    int M{k}(Dati d) => d.Valore;\n")).collect();
        vec![("Dati.cs".into(), DATI.into()), ("Metodi.cs".into(), format!("namespace Prova;\nclass Metodi\n{{\n{methods}}}\n"))]
    };
    grows_linearly("metodi", files, "Dati.cs", "public int |Valore", 1_500);
}

#[test]
fn many_tags_grow_linearly() {
    let files = |n: usize| {
        let rows = "<Riga Valore=\"1\" />\n".repeat(n);
        vec![
            ("Riga.razor".into(), "@code {\n    [Parameter] public int Valore { get; set; }\n}\n".into()),
            ("Pagina.razor".into(), format!("@page \"/pagina\"\n{rows}")),
        ]
    };
    grows_linearly("tag", files, "Riga.razor", "public int |Valore", 1_500);
}

#[test]
fn many_usages_on_one_line_grow_linearly() {
    let files = |n: usize| {
        let line = "conto += d.Valore; ".repeat(n);
        vec![("Dati.cs".into(), DATI.into()), ("Usi.cs".into(), format!("namespace Prova;\nclass Usi {{ int Somma(Dati d) {{ int conto = 0; {line}return conto; }} }}\n"))]
    };
    grows_linearly("stessa riga", files, "Dati.cs", "public int |Valore", 1_500);
}

/// Con molti utilizzi su una riga lunga, colonna, testo e parte evidenziata sono quelli che si avrebbero leggendo la riga
/// intera per ognuno (REQ-564).
#[test]
fn same_line_columns_and_text() {
    let line = format!("  int Somma(Dati d) {{ int conto = 0; {}return conto; }}  ", "conto += d.Valore; /* è😀 */ ".repeat(60));
    let p = super::tests_util::sample_project("riga", &[("Dati.cs", DATI), ("Usi.cs", &format!("namespace Prova;\nclass Usi\n{{\n{line}\n}}\n"))]);
    let (l, c) = position(&p.dir, "Dati.cs", "public int |Valore");
    let u = p.idx.usages("Dati.cs", l, c, &HashMap::new(), &|| false, &|_| {}).unwrap();
    let starts: Vec<usize> = line.match_indices("Valore").map(|(i, _)| i).collect();
    assert_eq!(u.targets.len(), starts.len());
    for (t, &at) in u.targets.iter().zip(&starts) {
        assert_eq!((t.line, t.column, t.len), (4, line[..at].encode_utf16().count() as u32 + 1, 6));
        let (text, mark) = crate::excerpt::excerpt(&line, Some(at..at + 6));
        assert_eq!((&t.text, t.mark), (&text, mark), "colonna {}", t.column);
    }
}
