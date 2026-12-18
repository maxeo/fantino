//! Prove degli utilizzi (REQ-567 - REQ-570) e di classe madre e derivate (REQ-571 - REQ-573).
use super::tests_resolve::base;
use super::tests_util::{brief, position};
use super::usages::Usages;
use std::collections::HashMap;
use std::sync::Mutex;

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
    let stopped = p.idx.usages("Dati/Ordine.cs", l, c, &HashMap::new(), &|| true, &|_| {}).unwrap();
    assert!(!stopped.complete);
    assert!(stopped.targets.is_empty());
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
        brief(&p.idx.bases(path, l, c, &empty))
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
    assert_eq!(brief(&p.idx.bases("Gestori.cs", l, c, &empty)), "certo Gestori.cs:5 Method");
    let (l, c) = position(&p.dir, "Gestori.cs", "void |Gestisci(T e)");
    assert_eq!(brief(&p.idx.derived("Gestori.cs", l, c, &empty, &|| false)), "certo Gestori.cs:8 Method");
    let (l, c) = position(&p.dir, "Gestori.cs", "public interface IGestore { void |Gestisci");
    assert_eq!(brief(&p.idx.derived("Gestori.cs", l, c, &empty, &|| false)), "certo Gestori.cs:6 Method");
    // Overload con lo stesso numero di parametri: decidono i tipi scritti.
    let (l, c) = position(&p.dir, "Gestori.cs", "public void Stampa(int n) { } public void |Stampa(string s)");
    assert_eq!(brief(&p.idx.bases("Gestori.cs", l, c, &empty)), "certo Gestori.cs:9 Method");
    let (l, c) = position(&p.dir, "Gestori.cs", "void |Stampa(int n); void");
    let d = p.idx.derived("Gestori.cs", l, c, &empty, &|| false);
    assert_eq!(brief(&d), "certo Gestori.cs:10 Method");
    let super::result::Lookup::Found { targets, .. } = d else { panic!() };
    assert_eq!(targets[0].column, 48);
}

/// REQ-570, REQ-531: l'annullamento si controlla anche dentro un file, per i membri e per le variabili locali. In un
/// file con 100.000 occorrenze, per esempio di codice generato, la ricerca si ferma entro 50 ms da quando
/// l'annullamento diventa vero a metà della ricerca.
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
    let stopped_after = |path: &str, mark: &str| {
        let (l, c) = position(&p.dir, path, mark);
        // Prima una ricerca completa, per sapere quanto dura; poi la stessa, annullata a metà.
        let t0 = std::time::Instant::now();
        let all = p.idx.usages(path, l, c, &empty, &|| false, &|_| {}).unwrap();
        assert!(all.complete && all.targets.len() >= 100_000, "{path}: {} utilizzi", all.targets.len());
        let half = t0.elapsed() / 2;
        let t0 = std::time::Instant::now();
        let u = p.idx.usages(path, l, c, &empty, &|| t0.elapsed() >= half, &|_| {}).unwrap();
        assert!(!u.complete, "{path}: la ricerca è finita prima dell'annullamento");
        t0.elapsed().saturating_sub(half)
    };
    let member = stopped_after("Dati.cs", "public int |Valore");
    assert!(member.as_millis() < 50, "membro: fermata {member:?} dopo l'annullamento");
    let local = stopped_after("Usi.cs", "int |conto = 0");
    assert!(local.as_millis() < 50, "variabile locale: fermata {local:?} dopo l'annullamento");
}
