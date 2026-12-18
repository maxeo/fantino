//! Prove del lexer, della struttura dei file C# e delle variabili locali.
use super::lex::{K, tokens};
use super::scope::locals;
use super::syntax::{Kind, Parser, Syntax, m};

fn parse(src: &str) -> Syntax<'_> {
    Parser::new(tokens(src)).file()
}

fn names(src: &str) -> Vec<String> {
    tokens(src).iter().filter(|t| t.k == K::Ident).map(|t| t.t.to_string()).collect()
}

fn decls(s: &Syntax) -> Vec<String> {
    s.decls.iter().map(|d| format!("{:?} {}", d.kind, d.name)).collect()
}

/// REQ-520: commenti e stringhe di ogni tipo non sono codice; le espressioni delle interpolate sì.
#[test]
fn skips_comments_and_strings_but_not_interpolations() {
    let src = r##"
// Commento Uno
/* Commento
   Due */
/// <summary>Tre</summary>
var a = "Quattro" + @"Cinque ""Sei""" + """Sette "Otto" """ + "Nove"u8 + 'x' + '\'';
var b = $"Totale {ordine.Totale:N2} e {{Graffa}} {Calcola(1, "Dieci")}";
var c = $@"Verbatim {cliente.Nome}" + @$"Altro {cliente.Cognome}";
var d = $$"""Raw {{prezzo.Valore}} {Testo}""";
"##;
    assert_eq!(names(src), ["var", "a", "var", "b", "ordine", "Totale", "Calcola", "var", "c", "cliente", "Nome", "cliente", "Cognome", "var", "d", "prezzo", "Valore"]);
}

/// REQ-520: `@"""` apre una stringa verbatim che comincia con `"`, non una raw.
#[test]
fn verbatim_string_starting_with_a_quote() {
    assert_eq!(names(r#"var a = @"""Uno" + Due; var b = @"" + Tre;"#), ["var", "a", "Due", "var", "b", "Tre"]);
}

/// REQ-522: il codice di tutti i rami di `#if` è codice; le righe delle direttive no.
#[test]
fn reads_all_if_branches() {
    let src = "#region Zona\n#if DEBUG\nint Uno;\n#elif TRACE\nint Due;\n#else\nint Tre;\n#endif\n#pragma warning disable Quattro\nint Cinque;";
    let t = tokens(src);
    let id: Vec<_> = t.iter().filter(|t| t.k == K::Ident).map(|t| (t.t, t.cond)).collect();
    assert_eq!(id.len(), 4);
    assert_eq!(id[0].1 >> 8, id[1].1 >> 8);
    assert_ne!(id[0].1, id[1].1);
    assert_ne!(id[1].1, id[2].1);
    assert_eq!(id[3], ("Cinque", 0));
}

/// REQ-523: `@class` è il nome `class`; le parole chiave non sono nomi, quelle contestuali sì.
#[test]
fn at_names_and_contextual_keywords() {
    let t = tokens("var @class = record; int value; nameof(Totale)");
    let k: Vec<_> = t.iter().map(|t| (t.t, t.k)).collect();
    assert_eq!(k[1], ("class", K::Ident));
    assert_eq!(k[3], ("record", K::Ident));
    assert_eq!(k[5], ("int", K::Kw));
    assert_eq!(k[6], ("value", K::Ident));
    assert_eq!(k[8], ("nameof", K::Ident));
    assert_eq!(&"var @class"[t[1].s as usize..t[1].e as usize], "class");
}

#[test]
fn reads_namespaces_types_and_members() {
    let src = r#"
using System;
using static Sistema.Calcoli;
using Elenco = System.Collections.Generic.List<int>;
global using Sistema.Comune;
namespace Sistema.Ordini;

[Serializable]
public sealed partial class Ordine<T> : Documento, IOrdine where T : class
{
    public const int Massimo = 10;
    private readonly int a = 1, b = 2;
    public event EventHandler Cambiato;
    public Ordine(int x) : base(x) { }
    public virtual decimal Totale { get; set; } = 0m;
    public string Descrizione => $"{Totale}";
    public int this[int i] => i;
    void IOrdine.Salva() { }
    public static T Crea<U>(int n, string s = "x", params object[] resto) where U : new() { return default; }
    public override string ToString() => "";
    ~Ordine() { }
    public static Ordine<T> operator +(Ordine<T> a, Ordine<T> b) => a;
    public enum Stato { Nuovo, [Obsolete] Chiuso = 3 }
    public record Riga(string Nome, int Quantita);
    public delegate void Gestore<X>(X valore);
}
"#;
    let s = parse(src);
    assert_eq!(
        decls(&s),
        [
            "Class Ordine", "TypeParameter T", "Field Massimo", "Field a", "Field b", "Event Cambiato", "Constructor Ordine",
            "Property Totale", "Property Descrizione", "Indexer this", "Method Salva", "Method Crea", "TypeParameter U", "Method ToString",
            "Enum Stato", "EnumMember Nuovo", "EnumMember Chiuso", "Record Riga", "Property Nome", "Property Quantita", "Delegate Gestore",
            "TypeParameter X"
        ]
    );
    let o = &s.decls[0];
    assert_eq!((o.ns.as_str(), o.arity, o.bases.clone()), ("Sistema.Ordini", 1, vec!["Documento".to_string(), "IOrdine".to_string()]));
    assert!(o.mods & m::PARTIAL != 0 && o.mods & m::SEALED != 0);
    assert_eq!(o.end as usize, s.decls.len());
    let create = &s.decls[11];
    assert_eq!(create.params.iter().map(|p| (p.name.as_str(), p.ty.as_str(), p.flags)).collect::<Vec<_>>(), [("n", "int", 0), ("s", "string", 1), ("resto", "object[]", 2)]);
    assert_eq!((create.ty.as_str(), create.arity), ("T", 1));
    assert_eq!(s.decls[7].ty, "decimal");
    assert!(s.decls[7].mods & m::VIRTUAL != 0);
    assert!(s.decls[18].mods & m::RECORD_PARAM != 0);
    assert_eq!(s.decls[18].parent, 17);
    let u: Vec<_> = s.usings.iter().map(|u| (u.kind, u.global, u.alias.as_str(), u.target.as_str())).collect();
    assert_eq!(u[1].3, "Sistema.Calcoli");
    assert_eq!(u[2].2, "Elenco");
    assert_eq!(u[2].3, "System.Collections.Generic.List<int>");
    assert!(u[3].1);
    assert_eq!(s.namespaces, ["Sistema", "Sistema.Ordini"]);
}

#[test]
fn block_namespaces_primary_constructors_and_extensions() {
    let src = r#"
namespace A { namespace B.C { class X(int valore, string nome) { int Doppio => valore * 2; } } }
class Globale { }
static class Estensioni {
    public static int Conta(this string s) => s.Length;
    extension(Ordine o) { public bool Vuoto => o.Righe == 0; }
}
"#;
    let s = parse(src);
    assert_eq!(decls(&s), ["Class X", "Parameter valore", "Parameter nome", "Property Doppio", "Class Globale", "Class Estensioni", "Method Conta", "Extension ", "Property Vuoto"]);
    assert_eq!(s.decls[0].ns, "A.B.C");
    assert_eq!(s.decls[4].ns, "");
    assert!(s.decls[6].mods & m::EXTENSION != 0);
    assert_eq!(s.decls[7].ty, "Ordine");
    assert_eq!(s.decls[8].parent, 7);
}

/// REQ-555: istruzioni di primo livello in un corpo unico, con le funzioni locali del file.
#[test]
fn top_level_statements() {
    let src = "using System;\nvar totale = Calcola(2);\nConsole.WriteLine(totale);\nint Calcola(int n) => n * 2;\nclass Dopo { }";
    let s = parse(src);
    // REQ-555: le istruzioni stanno nella classe `Program`, che nasce con loro.
    assert_eq!(decls(&s), ["Class Dopo", "Class Program"]);
    assert_eq!(s.bodies.len(), 1);
    let l = locals(&s);
    let n: Vec<_> = l.iter().map(|l| (s.toks[l.tok as usize].t, l.kind)).collect();
    assert_eq!(n, [("totale", Kind::Local), ("Calcola", Kind::LocalFunction), ("n", Kind::Parameter)]);
}

fn local_types(src: &str) -> Vec<(String, Option<String>)> {
    let s = parse(src);
    locals(&s).iter().map(|l| (s.toks[l.tok as usize].t.to_string(), l.ty.clone())).collect()
}

/// REQ-537 passo 1: variabili di ogni tipo con il loro tipo scritto o dedotto (REQ-539).
#[test]
fn finds_local_variables() {
    let src = r#"class C { void M(Ordine o, int n) {
        var a = new Ordine();
        var b = (Cliente)x;
        var c = y as Fattura;
        Riga r = null, s = null;
        foreach (var item in o.Righe) { }
        foreach (Riga riga in o.Righe) { }
        for (int i = 0; i < n; i++) { }
        using (var flusso = new Flusso()) { }
        using var lettore = new Lettore();
        try { } catch (Errore e) when (e.Grave) { }
        if (Prova(out var esito) && obj is Cliente cli && obj is { Nome: var nome }) { }
        Lista.Where(x => x.Ok).Select((v, k) => v);
        var q = from p in o.Righe let t = p.Totale where t > 0 select t;
        var (d1, d2) = Coppia();
        int Locale(int z) => z;
    } }"#;
    let l = local_types(src);
    let n: Vec<_> = l.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        n,
        ["o", "n", "a", "b", "c", "r", "s", "item", "riga", "i", "flusso", "lettore", "e", "esito", "cli", "nome", "x", "v", "k", "q", "p", "t", "d1", "d2", "Locale", "z"]
    );
    let ty = |name: &str| l.iter().find(|(n, _)| n == name).unwrap().1.clone();
    assert_eq!(ty("a").as_deref(), Some("Ordine"));
    assert_eq!(ty("b").as_deref(), Some("Cliente"));
    assert_eq!(ty("c").as_deref(), Some("Fattura"));
    assert_eq!(ty("s").as_deref(), Some("Riga"));
    assert_eq!(ty("item"), None);
    assert_eq!(ty("riga").as_deref(), Some("Riga"));
    assert_eq!(ty("flusso").as_deref(), Some("Flusso"));
    assert_eq!(ty("e").as_deref(), Some("Errore"));
    assert_eq!(ty("cli").as_deref(), Some("Cliente"));
}

/// La variabile di un `foreach` vale solo dentro il suo corpo; un braccio di switch espressione non è una lambda.
#[test]
fn variable_visibility() {
    let src = "class C { int Stato; void M() { foreach (var x in l) { Usa(x); } Usa(x); var r = v switch { Stato => 1, Riga q => 2, _ => 0 }; } }";
    let s = parse(src);
    let l = locals(&s);
    let x = l.iter().find(|l| s.toks[l.tok as usize].t == "x").unwrap();
    let usi: Vec<usize> = s.toks.iter().enumerate().filter(|(_, t)| t.t == "x").map(|(i, _)| i).collect();
    assert!(x.scope.0 as usize <= usi[1] && usi[1] < x.scope.1 as usize);
    assert!(usi[2] >= x.scope.1 as usize);
    let n: Vec<_> = l.iter().map(|l| s.toks[l.tok as usize].t).collect();
    assert_eq!(n, ["x", "r", "q"]);
}
