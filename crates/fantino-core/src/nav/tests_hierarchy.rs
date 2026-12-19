//! Prove di classe madre e derivate (REQ-571 - REQ-573) sui casi della revisione del blocco 5: overload e catene di
//! `override`, implementazioni esplicite, più tipi sulla stessa riga, alias, tipi annidati in generici, annullamento.
use super::result::Lookup;
use super::tests_util::{SampleProject, brief, position, sample_project};
use std::collections::HashMap;

fn up(p: &SampleProject, path: &str, mark: &str) -> Lookup {
    let (l, c) = position(&p.dir, path, mark);
    p.idx.bases(path, l, c, &HashMap::new(), &|| false)
}

fn down(p: &SampleProject, path: &str, mark: &str) -> Lookup {
    let (l, c) = position(&p.dir, path, mark);
    p.idx.derived(path, l, c, &HashMap::new(), &|| false)
}

/// Risultati con riga e colonna.
fn places(l: &Lookup) -> String {
    match l {
        Lookup::Found { certain, targets, .. } => {
            let t: Vec<String> = targets.iter().map(|t| format!("{}:{}:{}", t.path, t.line, t.column)).collect();
            format!("{} {}", if *certain { "certo" } else { "possibile" }, t.join(", "))
        }
        other => brief(other),
    }
}

/// Un override vale solo se la sua catena arriva al membro di partenza: overload con lo stesso numero di parametri e
/// `new virtual` che interrompe la catena.
#[test]
fn override_chain_reaches_the_member() {
    let p = sample_project(
        "catena",
        &[(
            "A.cs",
            "namespace N;\n\
             public class A { public virtual void F(int x) { } public virtual void F(string s) { } }\n\
             public class B : A { public override void F(string s) { } }\n\
             public class S : B { public override void F(string s) { } }\n\
             public class P { public virtual void H() { } }\n\
             public class Q : P { public new virtual void H() { } }\n\
             public class R : Q { public override void H() { } }\n",
        )],
    );
    assert_eq!(brief(&down(&p, "A.cs", "public virtual void |F(int x)")), "nessuno: Nessun override o implementazione di F nel progetto");
    assert_eq!(brief(&down(&p, "A.cs", "public virtual void |F(string s) { } }")), "certo A.cs:3 Method, A.cs:4 Method");
    assert_eq!(brief(&down(&p, "A.cs", "class P { public virtual void |H")), "nessuno: Nessun override o implementazione di H nel progetto");
    assert_eq!(brief(&down(&p, "A.cs", "public new virtual void |H")), "certo A.cs:7 Method");
}

/// `void IA.F()` implementa solo `IA.F`, nei due versi.
#[test]
fn explicit_implementations_keep_their_interface() {
    let p = sample_project(
        "esplicite",
        &[(
            "C.cs",
            "namespace N;\n\
             public interface IA { void F(); }\n\
             public interface IB { void F(); }\n\
             public class C : IA, IB { void IA.F() { } void IB.F() { } }\n",
        )],
    );
    assert_eq!(brief(&up(&p, "C.cs", "void IA.|F() { }")), "certo C.cs:2 Method");
    assert_eq!(brief(&up(&p, "C.cs", "void IB.|F() { } }")), "certo C.cs:3 Method");
    assert_eq!(places(&down(&p, "C.cs", "interface IB { void |F")), "certo C.cs:4:51");
    assert_eq!(places(&down(&p, "C.cs", "interface IA { void |F")), "certo C.cs:4:35");
}

/// Più tipi sulla stessa riga restano distinti; un alias, anche Razor, porta alle derivate.
#[test]
fn same_line_and_aliases() {
    let p = sample_project(
        "righe",
        &[
            ("Base.cs", "namespace N;\npublic class Base { }\npublic class X1 : Base { } public class X2 : Base { }\n"),
            ("Alias.cs", "using Madre = N.Base;\nnamespace M;\npublic class Figlia : Madre { }\n"),
            ("Pagina.razor", "@using Madre = N.Base\n@inherits Madre\n<p>ciao</p>\n"),
        ],
    );
    assert_eq!(places(&down(&p, "Base.cs", "public class |Base { }")), "certo Alias.cs:3:14, Base.cs:3:14, Base.cs:3:41, Pagina.razor:1:1");
}

/// In `Outer<int>.Inner` la parte prima del punto è il tipo generico, non quello senza parametri di tipo.
#[test]
fn generic_qualifier_keeps_its_arity() {
    let p = sample_project(
        "generici",
        &[
            (
                "Outer.cs",
                "namespace O;\n\
                 public class Outer { public class Inner { } }\n\
                 public class Outer<T> { public class Inner { } }\n\
                 public class D : Outer<int>.Inner { }\n",
            ),
        ],
    );
    assert_eq!(brief(&up(&p, "Outer.cs", "public class |D")), "certo Outer.cs:3 Class");
    assert_eq!(brief(&down(&p, "Outer.cs", "class Outer<T> { public class |Inner")), "certo Outer.cs:4 Class");
    assert_eq!(brief(&down(&p, "Outer.cs", "class Outer { public class |Inner")), "nessuno: Nessuna classe derivata da Inner nel progetto");
}

/// Con l'annullamento l'esito è «Richiesta annullata», anche con il testo non salvato da leggere.
#[test]
fn hierarchy_stops_when_cancelled() {
    let p = sample_project("annullata", &[("A.cs", "namespace N;\npublic class A { }\npublic class B : A { }\n")]);
    let (l, c) = position(&p.dir, "A.cs", "class |B");
    let mut unsaved = HashMap::new();
    unsaved.insert("A.cs".to_string(), "namespace N;\npublic class A { }\npublic class B : A { }\n// nuovo\n".to_string());
    for text in [HashMap::new(), unsaved] {
        assert_eq!(brief(&p.idx.bases("A.cs", l, c, &text, &|| true)), "nessuno: Richiesta annullata");
        assert_eq!(brief(&p.idx.derived("A.cs", l, c, &text, &|| true)), "nessuno: Richiesta annullata");
    }
}

/// Seconda revisione, punto 2: la scelta per tipi dei parametri vale per ogni tipo derivato.
#[test]
fn implementation_keeps_the_parameter_types() {
    let p = sample_project("impl-tipi", &[("A.cs", "namespace N;\npublic interface I { void F(int x); }\npublic class C : I { public void F(int x) { } public void F(string x) { } }\n")]);
    assert_eq!(places(&down(&p, "A.cs", "interface I { void |F")), "certo A.cs:3:34");
    assert_eq!(brief(&up(&p, "A.cs", "public void F(int x) { } public void |F(string x)")), "nessuno: F non sovrascrive né implementa membri del progetto");
}

/// Punto 3: un candidato unico con parametri certamente diversi non vale e la ricerca sale; il parametro di tipo `T`
/// scritto `int` nel tipo derivato resta compatibile.
#[test]
fn override_skips_members_with_other_parameters() {
    let p = sample_project(
        "override-tipi",
        &[(
            "A.cs",
            "namespace N;\n\
             public class A { public virtual void G(int x) { } public virtual void G(string x) { } }\n\
             public class B : A { public override void G(string x) { } }\n\
             public class D : B { public override void G(int x) { } }\n\
             public class Box<T> { public virtual void K(T v) { } }\n\
             public class IntBox : Box<int> { public override void K(int v) { } }\n",
        )],
    );
    assert_eq!(places(&up(&p, "A.cs", "class D : B { public override void |G")), "certo A.cs:2:38");
    assert_eq!(brief(&down(&p, "A.cs", "public virtual void |G(int x)")), "certo A.cs:4 Method");
    assert_eq!(brief(&up(&p, "A.cs", "public override void |K")), "certo A.cs:5 Method");
}

/// Punto 4: un membro dell'interfaccia implementato esplicitamente non lo implementa il membro pubblico.
#[test]
fn explicit_member_wins_over_the_public_one() {
    let p = sample_project(
        "esplicito-pubblico",
        &[("A.cs", "namespace N;\npublic interface IA { void H(); }\npublic interface IB { void H(); }\npublic class E : IA, IB { void IA.H() { } public void H() { } }\n")],
    );
    assert_eq!(places(&down(&p, "A.cs", "interface IA { void |H")), "certo A.cs:4:35");
    assert_eq!(brief(&up(&p, "A.cs", "public void |H() { } }")), "certo A.cs:3 Method");
    // Due versioni della stessa interfaccia generica: il membro pubblico implementa l'altra.
    let p = sample_project(
        "generica-due-volte",
        &[("C.cs", "namespace N;\npublic interface IConv<T> { T Back(string s); }\npublic class C : IConv<bool>, IConv<bool?> { public bool Back(string s) => true; bool? IConv<bool?>.Back(string s) => null; }\n")],
    );
    assert_eq!(brief(&up(&p, "C.cs", "public bool |Back")), "certo C.cs:2 Method");
}

/// Punto 6: un namespace globale `Outer` non prende il posto di `N.Outer<T>` in `Outer<int>.Inner`.
#[test]
fn generic_qualifier_is_not_a_namespace() {
    let p = sample_project(
        "qualificatore",
        &[
            ("Global.cs", "namespace Outer { public class Inner { } }\n"),
            ("N.cs", "namespace N;\npublic class Outer<T> { public class Inner { } }\npublic class D : Outer<int>.Inner { }\n"),
        ],
    );
    assert_eq!(brief(&up(&p, "N.cs", "public class |D")), "certo N.cs:2 Class");
}

/// Punto 7: un evento esplicito conserva l'interfaccia.
#[test]
fn explicit_event() {
    let p = sample_project(
        "evento",
        &[("Ev.cs", "using System;\nnamespace E;\npublic interface IA { event Action Changed; }\npublic class C : IA { event Action IA.Changed { add { } remove { } } }\n")],
    );
    assert_eq!(brief(&up(&p, "Ev.cs", "event Action IA.|Changed")), "certo Ev.cs:3 Event");
    assert_eq!(brief(&down(&p, "Ev.cs", "interface IA { event Action |Changed")), "certo Ev.cs:4 Event");
}

/// Punto 8: `@using` con il `;` finale vale come alias.
#[test]
fn razor_alias_with_semicolon() {
    let p = sample_project(
        "alias-razor",
        &[("Base.cs", "namespace R;\npublic class Base { }\n"), ("Pagina.razor", "@using Madre = R.Base;\n@inherits Madre\n<p>ciao</p>\n")],
    );
    assert_eq!(brief(&down(&p, "Base.cs", "public class |Base")), "certo Pagina.razor:1 Component");
}
