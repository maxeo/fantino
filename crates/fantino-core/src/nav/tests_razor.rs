//! Prove della risoluzione nei file Razor (REQ-541 - REQ-546, REQ-573).
use super::tests_util::{SampleProject, sample_project, position};
use std::collections::HashMap;

const SCHEDA: &str = r#"<div>@Titolo</div>
@ChildContent
@code {
    [Parameter] public string Titolo { get; set; }
    [Parameter] public RenderFragment ChildContent { get; set; }
    [Parameter] public RenderFragment Piede { get; set; }
    [Parameter] public int Valore { get; set; }
    [Parameter] public EventCallback<int> ValoreChanged { get; set; }
}
"#;

const HOME: &str = r#"@page "/"
@inject Carrello Carrello
@inherits BasePagina
<Scheda Titolo="Ciao" @bind-Valore="numero">
    <Piede>fine</Piede>
</Scheda>
<p>@Carrello.Conta() @Comune</p>
<button @onclick="@(() => Carrello.Svuota("x"))">Svuota</button>
@code {
    int numero;
    Scheda scheda;
    void Usa() { scheda.Apri(); }
}
"#;

const PAGINA: &str = r#"@model Negozio.Modelli.Prodotto
<input asp-for="Nome" />
<p>@Model.Nome</p>
"#;

fn shop() -> SampleProject {
    sample_project(
        "razor",
        &[
            ("App/App.csproj", r#"<Project Sdk="Microsoft.NET.Sdk.Razor"><PropertyGroup><RootNamespace>Negozio</RootNamespace></PropertyGroup></Project>"#),
            ("App/_Imports.razor", "@using Negozio.Servizi\n"),
            ("App/Componenti/Scheda.razor", SCHEDA),
            ("App/Componenti/Scheda.razor.cs", "namespace Negozio.Componenti;\npublic partial class Scheda { public void Apri() { } }\n"),
            ("App/Componenti/_Imports.razor", "@using Negozio.Pagine\n"),
            ("App/Servizi/Carrello.cs", "namespace Negozio.Servizi;\npublic class Carrello { public int Conta() => 0; public void Svuota(string motivo) { } }\n"),
            ("App/Pagine/Home.razor", HOME),
            ("App/Pagine/_Imports.razor", "@using Negozio.Componenti\n"),
            ("App/Pagine/BasePagina.cs", "namespace Negozio.Pagine;\npublic class BasePagina : Microsoft.AspNetCore.Components.ComponentBase { protected int Comune; }\n"),
            ("App/Modelli/Prodotto.cs", "namespace Negozio.Modelli;\npublic class Prodotto { public string Nome { get; set; } }\n"),
            ("App/Pages/Prodotto.cshtml", PAGINA),
        ],
    )
}

#[test]
fn razor_resolution_rules() {
    let p = shop();
    let h = "App/Pagine/Home.razor";
    let cases: &[(&str, &str, &str)] = &[
        // REQ-543, REQ-546: tag di un componente, nel namespace dato da `_Imports.razor` e dalle cartelle.
        (h, "<|Scheda Titolo", "certo App/Componenti/Scheda.razor:1 Component"),
        (h, "</|Scheda>", "certo App/Componenti/Scheda.razor:1 Component"),
        // REQ-544: parametri come attributi, anche con `@bind-`.
        (h, "Scheda |Titolo=", "certo App/Componenti/Scheda.razor:4 Property"),
        (h, "@bind-|Valore", "certo App/Componenti/Scheda.razor:7 Property"),
        // REQ-545: tag figlio che è un parametro `RenderFragment`.
        (h, "<|Piede>", "certo App/Componenti/Scheda.razor:6 Property"),
        // REQ-542: `@inject` dichiara una proprietà; il tipo viene dagli `@using` di `_Imports.razor`.
        (h, "@inject |Carrello Carrello", "certo App/Servizi/Carrello.cs:2 Class"),
        (h, "@|Carrello.Conta()", "certo App/Pagine/Home.razor:2 Property"),
        (h, "@Carrello.|Conta()", "certo App/Servizi/Carrello.cs:2 Method"),
        // REQ-541: espressione `@(...)` in un attributo, con una stringa dentro.
        (h, "Carrello.|Svuota(", "certo App/Servizi/Carrello.cs:2 Method"),
        // REQ-546: membro del code-behind `partial`.
        (h, "scheda.|Apri()", "certo App/Componenti/Scheda.razor.cs:2 Method"),
        // REQ-573: `@inherits` è la classe madre, con i suoi membri.
        (h, "@inherits |BasePagina", "certo App/Pagine/BasePagina.cs:2 Class"),
        (h, "@|Comune", "certo App/Pagine/BasePagina.cs:2 Field"),
        // Membri del componente usati nel suo markup.
        ("App/Componenti/Scheda.razor", "<div>@|Titolo", "certo App/Componenti/Scheda.razor:4 Property"),
        // Pagine cshtml: `@model` e `asp-for`.
        ("App/Pages/Prodotto.cshtml", "asp-for=\"|Nome\"", "certo App/Modelli/Prodotto.cs:2 Property"),
        ("App/Pages/Prodotto.cshtml", "@Model.|Nome", "certo App/Modelli/Prodotto.cs:2 Property"),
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

/// REQ-568, REQ-573: utilizzi nei tag e negli attributi; un componente con `@inherits` tra le derivate.
#[test]
fn razor_usages_and_derived() {
    let p = shop();
    let empty = HashMap::new();
    let (l, c) = position(&p.dir, "App/Componenti/Scheda.razor", "public string |Titolo");
    let u = p.idx.usages("App/Componenti/Scheda.razor", l, c, &empty, &|| false, &|_| {}).unwrap();
    let rows: Vec<String> = u.targets.iter().map(|t| format!("{}:{}:{}", t.path, t.line, t.column)).collect();
    assert_eq!(rows, ["App/Componenti/Scheda.razor:1:7", "App/Pagine/Home.razor:4:9"]);
    let (l, c) = position(&p.dir, "App/Componenti/Scheda.razor.cs", "partial class |Scheda");
    let u = p.idx.usages("App/Componenti/Scheda.razor.cs", l, c, &empty, &|| false, &|_| {}).unwrap();
    let rows: Vec<String> = u.targets.iter().map(|t| format!("{}:{}:{}", t.path, t.line, t.column)).collect();
    assert_eq!(rows, ["App/Pagine/Home.razor:4:2", "App/Pagine/Home.razor:6:3", "App/Pagine/Home.razor:11:5"]);
    let (l, c) = position(&p.dir, "App/Pagine/BasePagina.cs", "class |BasePagina");
    assert_eq!(super::tests_util::brief(&p.idx.derived("App/Pagine/BasePagina.cs", l, c, &empty, &|| false)), "certo App/Pagine/Home.razor:1 Component");
}

/// REQ-541: un valore senza virgolette che comincia con `@(` arriva alla parentesi che chiude l'espressione, letta come
/// C#, anche con spazi, `=>` e una parentesi dentro una stringa; il tag continua dopo.
#[test]
fn unquoted_expression_values() {
    for value in ["@(() => F(count))", "@(()=> F(count))", "@(() => F(\")\", count))"] {
        let src = format!("<Card OnClick={value} Value=\"x\" />\n@code {{ int count; }}\n");
        let (s, info) = super::razor::parse(&src, "P", true);
        let attrs: Vec<&str> = info.tags[0].attrs.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(attrs, ["OnClick", "Value"], "{value}");
        assert!(s.toks.iter().any(|t| t.t == "count" && (t.s as usize) < src.find("Value").unwrap()), "{value}: count non è codice");
    }
}
