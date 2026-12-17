//! Prove degli utilizzi (REQ-567 - REQ-570) e di classe madre e derivate (REQ-571 - REQ-573).
use super::tests_resolve::base;
use super::tests_util::{breve, punto};
use super::usages::Usages;
use std::collections::HashMap;
use std::sync::Mutex;

fn elenco(u: &Usages) -> Vec<String> {
    u.targets.iter().map(|t| format!("{} {}:{}:{}", if t.certain { "certo" } else { "possibile" }, t.path, t.line, t.column)).collect()
}

#[test]
fn utilizzi() {
    let p = base();
    let vuoto = HashMap::new();
    let cerca = |path: &str, segno: &str| {
        let (l, c) = punto(&p.dir, path, segno);
        p.idx.usages(path, l, c, &vuoto, &|| false, &|_| {})
    };
    // Proprietà: usi certi in più file, non il commento né l'uso su un tipo esterno.
    let u = cerca("Dati/Ordine.cs", "public decimal |Totale").unwrap();
    assert_eq!(
        elenco(&u),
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
    let da_uso = cerca("Web/Servizio.cs", "o.|Totale = 1").unwrap();
    assert_eq!(elenco(&da_uso), elenco(&u));
    // Tipo: costruttori, tipi scritti e `nameof`; le parti `partial` non sono utilizzi (REQ-568).
    let t = cerca("Dati/Ordine.Parte.cs", "partial class |Ordine").unwrap();
    let righe = elenco(&t);
    assert!(righe.contains(&"certo Web/Servizio.cs:8:13".to_string()), "{righe:?}");
    assert!(righe.contains(&"certo Web/Servizio.cs:8:33".to_string()), "{righe:?}");
    assert!(righe.contains(&"certo Web/Servizio.cs:21:24".to_string()), "{righe:?}");
    assert!(righe.contains(&"certo Web/Servizio.cs:30:25".to_string()), "{righe:?}");
    assert!(!righe.iter().any(|r| r.contains("Ordine.Parte.cs:2") || r.starts_with("possibile")), "{righe:?}");
    // Attributo usato senza suffisso (REQ-547).
    let a = cerca("Dati/Altro.cs", "class |ObsoletoAttribute").unwrap();
    assert_eq!(elenco(&a), ["certo Web/Servizio.cs:41:6"]);
    // Variabile locale: solo nel suo file, sempre certa.
    let l = cerca("Web/Servizio.cs", "var |o = new Ordine();").unwrap();
    assert_eq!(l.certain, 9);
    assert!(elenco(&l).iter().all(|r| r.starts_with("certo Web/Servizio.cs:")));
    // Dichiarazione non certa: si sceglie prima tra le possibili.
    let e = cerca("Web/Rami.cs", "=> |Valore;").unwrap_err();
    assert!(breve(&e).starts_with("possibile Web/Rami.cs:5"), "{}", breve(&e));
    // Nessun utilizzo.
    let n = cerca("Dati/Ordine.cs", "private int |segreto").unwrap();
    assert_eq!(n.title(), "Nessun utilizzo di segreto nel progetto");
}

/// REQ-570: le righe arrivano man mano, la ricerca si ferma e vale il testo non salvato.
#[test]
fn utilizzi_progressivi_e_non_salvati() {
    let p = base();
    let (l, c) = punto(&p.dir, "Dati/Ordine.cs", "public decimal |Totale");
    let arrivate = Mutex::new(0);
    let u = p.idx.usages("Dati/Ordine.cs", l, c, &HashMap::new(), &|| false, &|v| *arrivate.lock().unwrap() += v.len()).unwrap();
    assert_eq!(*arrivate.lock().unwrap(), u.targets.len());
    let fermata = p.idx.usages("Dati/Ordine.cs", l, c, &HashMap::new(), &|| true, &|_| {}).unwrap();
    assert!(!fermata.complete);
    assert!(fermata.targets.is_empty());
    let mut unsaved = HashMap::new();
    unsaved.insert("Web/Nuovo.cs".to_string(), "using Sistema.Dati;\nnamespace Sistema.Web;\nclass Nuovo { decimal M(Ordine o) => o.Totale; }\n".to_string());
    let con = p.idx.usages("Dati/Ordine.cs", l, c, &unsaved, &|| false, &|_| {}).unwrap();
    assert!(elenco(&con).contains(&"certo Web/Nuovo.cs:3:40".to_string()), "{:?}", elenco(&con));
}

#[test]
fn classe_madre_e_derivate() {
    let p = base();
    let vuoto = HashMap::new();
    let su = |path: &str, segno: &str| {
        let (l, c) = punto(&p.dir, path, segno);
        breve(&p.idx.bases(path, l, c, &vuoto))
    };
    let giu = |path: &str, segno: &str| {
        let (l, c) = punto(&p.dir, path, segno);
        breve(&p.idx.derived(path, l, c, &vuoto, &|| false))
    };
    let o = "Dati/Ordine.cs";
    // REQ-571: tipi da cui eredita, anche da un uso del tipo.
    assert_eq!(su(o, "partial class |Ordine :"), "certo Dati/Ordine.cs:2 Class, Dati/Altro.cs:6 Interface");
    assert_eq!(su("Web/Servizio.cs", "private |Ordine ordine"), "certo Dati/Ordine.cs:2 Class, Dati/Altro.cs:6 Interface");
    assert_eq!(su("Dati/Altro.cs", "public class |Cliente"), "nessuno: Cliente non ha tipi da cui eredita");
    assert_eq!(su("Dati/Altro.cs", "class |ObsoletoAttribute"), "nessuno: ObsoletoAttribute eredita solo da tipi fuori dal progetto: Attribute");
    // Membro sovrascritto e implementato.
    assert_eq!(su(o, "public override void |Salva"), "certo Dati/Ordine.cs:5 Method, Dati/Altro.cs:6 Method");
    // REQ-572: derivate e override.
    assert_eq!(giu(o, "public class |Documento"), "certo Dati/Ordine.cs:8 Class");
    assert_eq!(giu(o, "public virtual void |Salva"), "certo Dati/Ordine.cs:12 Method");
    assert_eq!(giu("Dati/Altro.cs", "interface IOrdine { void |Salva"), "certo Dati/Ordine.cs:12 Method");
    assert_eq!(giu("Dati/Altro.cs", "public class |Cliente"), "nessuno: Nessuna classe derivata da Cliente nel progetto");
    assert_eq!(giu(o, "public decimal |Totale"), "nessuno: Nessun override o implementazione di Totale nel progetto");
}

/// REQ-571, REQ-572: un membro implementa l'interfaccia più vicina; le implementazioni esplicite non sono membri base.
#[test]
fn interfacce_annidate() {
    let p = super::tests_util::progetto(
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
    let vuoto = HashMap::new();
    let (l, c) = punto(&p.dir, "Gestori.cs", "public void |Gestisci(int e)");
    assert_eq!(breve(&p.idx.bases("Gestori.cs", l, c, &vuoto)), "certo Gestori.cs:5 Method");
    let (l, c) = punto(&p.dir, "Gestori.cs", "void |Gestisci(T e)");
    assert_eq!(breve(&p.idx.derived("Gestori.cs", l, c, &vuoto, &|| false)), "certo Gestori.cs:8 Method");
    let (l, c) = punto(&p.dir, "Gestori.cs", "public interface IGestore { void |Gestisci");
    assert_eq!(breve(&p.idx.derived("Gestori.cs", l, c, &vuoto, &|| false)), "certo Gestori.cs:6 Method");
    // Overload con lo stesso numero di parametri: decidono i tipi scritti.
    let (l, c) = punto(&p.dir, "Gestori.cs", "public void Stampa(int n) { } public void |Stampa(string s)");
    assert_eq!(breve(&p.idx.bases("Gestori.cs", l, c, &vuoto)), "certo Gestori.cs:9 Method");
    let (l, c) = punto(&p.dir, "Gestori.cs", "void |Stampa(int n); void");
    let d = p.idx.derived("Gestori.cs", l, c, &vuoto, &|| false);
    assert_eq!(breve(&d), "certo Gestori.cs:10 Method");
    let super::result::Lookup::Found { targets, .. } = d else { panic!() };
    assert_eq!(targets[0].column, 48);
}
