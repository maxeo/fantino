//! Prove delle regole di risoluzione C# (REQ-536 - REQ-563), una o più per regola.
use super::tests_util::{SampleProject, sample_project};
use std::collections::HashMap;

const DATI_CSPROJ: &str = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><RootNamespace>Sistema.Dati</RootNamespace></PropertyGroup>
<ItemGroup><Using Include="Sistema.Comune" /></ItemGroup></Project>"#;

const ORDINE: &str = r#"namespace Sistema.Dati;
public class Documento
{
    public int Numero { get; set; }
    public virtual void Salva() { }
    private int segreto;
}
public partial class Ordine : Documento, IOrdine
{
    public decimal Totale { get; set; }
    public Cliente Cliente { get; set; }
    public override void Salva() { }
    public void Aggiungi(int quantita) { }
    public void Aggiungi(string codice) { }
    public void Aggiungi(Riga riga, int n = 1) { }
    public static Ordine Crea() => new Ordine();
    public Ordine() { }
    public Ordine(int numero) { Numero = numero; }
    public Riga Prima() => null;
}
"#;

const PARTE: &str = r#"namespace Sistema.Dati;
public partial class Ordine
{
    public string Nota { get; set; }
}
"#;

const ALTRO: &str = r#"using System;
namespace Sistema.Dati
{
    public class Cliente { public string Nome { get; set; } public Colore Colore { get; set; } }
    public record Riga(string Codice, int Quantita);
    public interface IOrdine { void Salva(); }
    public enum Colore { Rosso, Verde }
    public static class Estensioni
    {
        public static int Conta(this Ordine o) => 0;
        public static int Pesa(this string s) => 0;
    }
    public class ObsoletoAttribute : Attribute { public int Livello { get; set; } }
    public class Contenitore
    {
        public class Annidato { }
        public Annidato Crea() => new Annidato();
    }
    public class Punto(int x, int y)
    {
        public int Somma => x + y;
    }
}
namespace Sistema.Comune
{
    public static class Aiuti { public static int Doppio(int n) => n * 2; }
}
"#;

const WEB_CSPROJ: &str = r#"<Project Sdk="Microsoft.NET.Sdk.Web"><ItemGroup><ProjectReference Include="..\Dati\Dati.csproj" /></ItemGroup></Project>"#;

const SERVIZIO: &str = r#"using Sistema.Dati;
using static Sistema.Comune.Aiuti;
using Alias = Sistema.Dati.Cliente;
namespace Sistema.Web;

public class Servizio
{
    private Ordine ordine = new Ordine(3);
    public void Esegui(Riga riga)
    {
        var o = new Ordine();
        o.Totale = 1;
        var c = (Cliente)null;
        var nome = c.Nome;
        ordine.Cliente.Nome = "x";
        o.Aggiungi(1);
        o.Aggiungi("a");
        o.Aggiungi(riga);
        var s = $"Totale {o.Totale} e {riga.Codice}";
        // o.Totale nel commento non conta
        var n = nameof(Ordine.Totale);
        var d = Doppio(2);
        var k = o.Conta();
        var p = "x".Pesa();
        Alias a = null;
        var colore = Colore.Rosso;
        var x = c.Colore.Verde;
        var m = Ordine.Crea().Prima().Codice;
        var sconosciuto = Fabbrica().Totale;
        var nuovo = new Ordine { Totale = 2 };
        System.Console.WriteLine(o.Numero);
        var annidato = new Contenitore.Annidato();
        ordine.Salva();
        IOrdine io = o;
        io.Salva();
        var y = o.Nota;
        Calcola(totale: 2);
        foreach (var r in Elenco()) { r.Quantita++; }
        Sistema.Dati.Colore.Verde.ToString();
    }
    [Obsoleto(Livello = 2)]
    void Calcola(int totale) { }
    object Fabbrica() => null;
    System.Collections.Generic.List<Riga> Elenco() => null;
}
"#;

const ISOLATO_CSPROJ: &str = r#"<Project Sdk="Microsoft.NET.Sdk"></Project>"#;
const ISOLATO: &str = "namespace Isolato;\npublic class SoloQui { public int Valore; }\n";
const USA_ISOLATO: &str = "namespace Sistema.Web;\nclass UsaIsolato { void M() { var q = new SoloQui(); } }\n";

const IF: &str = r#"namespace Sistema.Web;
class Rami
{
#if DEBUG
    int Valore => 1;
#else
    int Valore => 2;
#endif
    int Usa() => Valore;
}
"#;

const INDIZI: &str = r#"using Sistema.Dati;
namespace Sistema.Web;
class Indizi : Radice
{
    void M(Banco b)
    {
        var o = Ordine.Crea();
        var t = o.Totale;
        var comp = b.Render<Ordine>(p => p.Numero);
        var n = comp.Instance.Nota;
    }
    bool Pronto => true;
    object Q() => Pronto ? this.R<int>(1) : null;
    object R<T>(int x) => null;
    Ordine o2 = new();
    Ordine Nuovo() { return new(); }
    public Indizi() : this(1) { }
    public Indizi(int n) : base() { }
}
class Radice { public Radice() { } }
"#;

pub(crate) fn base() -> SampleProject {
    sample_project(
        "regole",
        &[
            ("Dati/Dati.csproj", DATI_CSPROJ),
            ("Dati/Ordine.cs", ORDINE),
            ("Dati/Ordine.Parte.cs", PARTE),
            ("Dati/Altro.cs", ALTRO),
            ("Web/Web.csproj", WEB_CSPROJ),
            ("Web/Servizio.cs", SERVIZIO),
            ("Web/UsaIsolato.cs", USA_ISOLATO),
            ("Web/Rami.cs", IF),
            ("Web/Indizi.cs", INDIZI),
            ("Isolato/Isolato.csproj", ISOLATO_CSPROJ),
            ("Isolato/SoloQui.cs", ISOLATO),
        ],
    )
}

#[test]
fn csharp_resolution_rules() {
    let p = base();
    let s = "Web/Servizio.cs";
    let cases: &[(&str, &str, &str)] = &[
        // REQ-563: variabili locali e parametri, sempre certi.
        (s, "o.|Totale = 1", "certo Dati/Ordine.cs:10 Property"),
        (s, "|o.Totale = 1", "certo Web/Servizio.cs:11 Local"),
        (s, "o.Aggiungi(|riga)", "certo Web/Servizio.cs:9 Parameter"),
        // REQ-538: tipi dai `using` e dal namespace; REQ-556: costruttore con argomenti.
        (s, "private |Ordine ordine", "certo Dati/Ordine.cs:8 Class, Dati/Ordine.Parte.cs:2 Class"),
        (s, "new |Ordine(3)", "certo Dati/Ordine.cs:18 Constructor"),
        (s, "var o = new |Ordine();", "certo Dati/Ordine.cs:17 Constructor"),
        // REQ-539: cast, catena di proprietà con tipo scritto, tipo ereditato.
        (s, "c.|Nome", "certo Dati/Altro.cs:4 Property"),
        (s, "ordine.Cliente.|Nome", "certo Dati/Altro.cs:4 Property"),
        (s, "Console.WriteLine(o.|Numero)", "certo Dati/Ordine.cs:4 Property"),
        // REQ-540: overload distinti dal letterale e dal tipo della variabile.
        (s, "o.|Aggiungi(1)", "certo Dati/Ordine.cs:13 Method"),
        (s, "o.|Aggiungi(\"a\")", "certo Dati/Ordine.cs:14 Method"),
        (s, "o.|Aggiungi(riga)", "certo Dati/Ordine.cs:15 Method"),
        // REQ-520: le espressioni delle stringhe interpolate sono codice.
        (s, "{o.|Totale} e", "certo Dati/Ordine.cs:10 Property"),
        (s, "{riga.|Codice}", "certo Dati/Altro.cs:5 Property"),
        (s, "// o.|Totale", "nessuno: La navigazione vale solo per il codice C# e Razor"),
        // REQ-521: `nameof`.
        (s, "nameof(Ordine.|Totale)", "certo Dati/Ordine.cs:10 Property"),
        // REQ-537 passo 5: `using static`; REQ-551: estensioni certe e possibili.
        (s, "|Doppio(2)", "certo Dati/Altro.cs:26 Method"),
        (s, "o.|Conta()", "certo Dati/Altro.cs:10 Method"),
        (s, "\"x\".|Pesa()", "possibile Dati/Altro.cs:11 Method"),
        // REQ-538 passo 3: alias.
        (s, "|Alias a", "certo Dati/Altro.cs:4 Class"),
        // REQ-557: proprietà e tipo con lo stesso nome.
        (s, "Colore.|Rosso", "certo Dati/Altro.cs:7 EnumMember"),
        (s, "c.Colore.|Verde", "certo Dati/Altro.cs:7 EnumMember"),
        // Tipo restituito dai metodi del progetto (scelta 2 rivista).
        (s, "Prima().|Codice", "certo Dati/Altro.cs:5 Property"),
        // REQ-539: tipo sconosciuto, tutti i membri con quel nome.
        (s, "Fabbrica().|Totale", "nessuno: Totale appartiene a object, che non è nel progetto"),
        // Inizializzatore di oggetto.
        (s, "new Ordine { |Totale = 2 }", "certo Dati/Ordine.cs:10 Property"),
        // REQ-539: namespace e tipo annidato.
        (s, "new Contenitore.|Annidato()", "certo Dati/Altro.cs:16 Class"),
        // REQ-553: override e interfaccia: si va al tipo trovato, senza cercare le implementazioni.
        (s, "ordine.|Salva()", "certo Dati/Ordine.cs:12 Method"),
        (s, "io.|Salva()", "certo Dati/Altro.cs:6 Method"),
        // REQ-549: membro di un'altra parte `partial`.
        (s, "o.|Nota", "certo Dati/Ordine.Parte.cs:4 Property"),
        // Argomento con nome.
        (s, "Calcola(|totale: 2)", "certo Web/Servizio.cs:42 Parameter"),
        // REQ-547: attributo senza suffisso e argomento con nome dell'attributo.
        (s, "[|Obsoleto(", "certo Dati/Altro.cs:13 Class"),
        (s, "Obsoleto(|Livello = 2)", "certo Dati/Altro.cs:13 Property"),
        // Elemento di una lista: tipo sconosciuto (REQ-539), un solo candidato possibile.
        (s, "foreach (var r in Elenco()) { r.|Quantita", "possibile Dati/Altro.cs:5 Property"),
        (s, "Sistema.Dati.Colore.|Verde", "certo Dati/Altro.cs:7 EnumMember"),
        // REQ-558: namespace.
        (s, "using Sistema.|Dati;", "nessuno: Dati è un namespace"),
        // REQ-511: una dichiarazione porta agli utilizzi.
        (s, "void |Calcola", "dichiarazione Web/Servizio.cs:42"),
        // REQ-552: progetto non referenziato.
        ("Web/UsaIsolato.cs", "new |SoloQui()", "possibile Isolato/SoloQui.cs:2 Class"),
        // REQ-554: rami di #if.
        ("Web/Rami.cs", "=> |Valore;", "possibile Web/Rami.cs:5 Property, Web/Rami.cs:7 Property"),
        // REQ-537 passo 3: parametri del costruttore primario.
        ("Dati/Altro.cs", "=> |x + y", "certo Dati/Altro.cs:19 Parameter"),
        // REQ-537 passo 2: membro della classe madre, anche nel costruttore.
        ("Dati/Ordine.cs", "{ |Numero = numero; }", "certo Dati/Ordine.cs:4 Property"),
        ("Dati/Ordine.cs", "Numero = |numero;", "certo Dati/Ordine.cs:18 Parameter"),
        // REQ-538 passo 1: tipo annidato.
        ("Dati/Altro.cs", "public |Annidato Crea", "certo Dati/Altro.cs:16 Class"),
        // REQ-539: `var` con una chiamata del progetto prende il tipo restituito.
        ("Web/Indizi.cs", "o.|Totale", "certo Dati/Ordine.cs:10 Property"),
        // Metodo generico esterno: i tipi tra `<>` sono un indizio possibile, anche per le lambda.
        ("Web/Indizi.cs", "p => p.|Numero", "possibile Dati/Ordine.cs:4 Property"),
        ("Web/Indizi.cs", "comp.Instance.|Nota", "possibile Dati/Ordine.Parte.cs:4 Property"),
        // REQ-550: basi scritte nell'intestazione, nel namespace del tipo.
        ("Dati/Ordine.cs", "partial class Ordine : |Documento", "certo Dati/Ordine.cs:2 Class"),
        ("Dati/Ordine.cs", "Documento, |IOrdine", "certo Dati/Altro.cs:6 Interface"),
        // REQ-556: `new()` senza tipo, `: base(...)` e `: this(...)`.
        ("Web/Indizi.cs", "Ordine o2 = |new();", "certo Dati/Ordine.cs:17 Constructor"),
        ("Web/Indizi.cs", "return |new();", "nessuno: Tipo di new() non riconosciuto"),
        ("Web/Indizi.cs", "public Indizi() : |this(1)", "certo Web/Indizi.cs:18 Constructor"),
        ("Web/Indizi.cs", "public Indizi(int n) : |base()", "certo Web/Indizi.cs:20 Constructor"),
        // Condizione prima di `?`: non è un tipo nullable.
        ("Web/Indizi.cs", "=> |Pronto ?", "certo Web/Indizi.cs:12 Property"),
    ];
    let mut errors = vec![];
    for (file, mark, expected) in cases {
        let outcome = p.go(file, mark);
        if outcome != *expected {
            errors.push(format!("{mark}\n   atteso:  {expected}\n   ottenuto: {outcome}"));
        }
    }
    assert!(errors.is_empty(), "{} casi sbagliati:\n{}", errors.len(), errors.join("\n"));
}

/// REQ-515: il testo non salvato di una scheda vale al posto del file su disco.
#[test]
fn uses_unsaved_text() {
    let p = base();
    let mut unsaved = HashMap::new();
    let fresh = SERVIZIO.replace("    object Fabbrica() => null;", "    object Fabbrica() => null;\n    int Nuovo() => 1;").replace("Calcola(totale: 2);", "Calcola(totale: 2); Nuovo();");
    unsaved.insert("Web/Servizio.cs".to_string(), fresh);
    assert_eq!(p.go_with("Web/Servizio.cs", "Calcola(totale: 2); |Nuovo();", &unsaved), "certo Web/Servizio.cs:44 Method");
    // Su disco il metodo non c'è.
    assert!(p.go("Web/Servizio.cs", "Calcola(|totale: 2)").starts_with("certo"));
}

/// REQ-561: tra le parti di un tipo il file `.cs` senza suffisso viene prima di `.razor.cs` e `.Designer.cs`.
#[test]
fn orders_partial_parts() {
    let part = "namespace N;\npartial class Scheda { }\n";
    let p = super::tests_util::sample_project("parti", &[
        ("N.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
        ("Scheda.Designer.cs", part),
        ("Scheda.razor.cs", part),
        ("Scheda.cs", part),
        ("Uso.cs", "namespace N;\nclass Uso { Scheda s; }\n"),
    ]);
    assert_eq!(p.go("Uso.cs", "{ |Scheda s"), "certo Scheda.cs:2 Class, Scheda.razor.cs:2 Class, Scheda.Designer.cs:2 Class");
}

/// REQ-561: tra le parti i suffissi vengono prima del file da cui si parte.
#[test]
fn orders_partial_parts_from_the_designer_file() {
    let part = "namespace N;\npartial class Scheda { }\n";
    let p = super::tests_util::sample_project("parti-designer", &[
        ("N.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
        ("Scheda.Designer.cs", "namespace N;\npartial class Scheda { Scheda Copia; }\n"),
        ("Scheda.razor.cs", part),
        ("Scheda.cs", part),
    ]);
    assert_eq!(p.go("Scheda.Designer.cs", "{ |Scheda Copia"), "certo Scheda.cs:2 Class, Scheda.razor.cs:2 Class, Scheda.Designer.cs:2 Class");
}

/// REQ-561: fuori dalle parti di un tipo i suffissi non contano, vale il percorso.
#[test]
fn orders_other_results_by_path() {
    let p = super::tests_util::sample_project("ordine-percorso", &[
        ("N.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
        ("Z.cs", "namespace N;\nclass Z { public int Value; }\n"),
        ("A.razor.cs", "namespace N;\nclass A { public int Value; }\n"),
        ("Uso.cs", "namespace N;\nclass Uso { int F(object o) => Ignoto().Value; }\n"),
    ]);
    assert_eq!(p.go("Uso.cs", ").|Value"), "possibile A.razor.cs:2 Field, Z.cs:2 Field");
}
