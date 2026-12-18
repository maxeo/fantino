//! Prove dei file Razor scritti a metà o costruiti per esaurire la pila: un panic o una pila esaurita chiuderebbero
//! Fantino, e lo stack overflow non si cattura.
use super::file::{Lang, parse};
use super::razor;
use super::tests_util::{brief, position, sample_project};
use std::collections::HashMap;

/// Pila piccola: se torna una ricorsione proporzionale al testo, la prova si ferma davvero.
const SMALL_STACK: usize = 64 * 1024;
/// Pila dei thread di Fantino che leggono i file (2 MiB, quella predefinita di Rust). I 256 livelli di blocchi Razor
/// letti come codice ricorrono ancora: ognuno occupa circa 1 KB in release e 4,5 KB nella build di prova, quindi non
/// stanno in 64 KB; 20.000 livelli senza limite ne chiederebbero 20 o 90 MB.
const APP_STACK: usize = 2 * 1024 * 1024;

fn on_stack<R: Send>(size: usize, f: impl FnOnce() -> R + Send) -> R {
    std::thread::scope(|s| std::thread::Builder::new().stack_size(size).spawn_scoped(s, f).unwrap().join().unwrap())
}

fn on_small_stack<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    on_stack(SMALL_STACK, f)
}

const SAMPLE: &str = r#"@page "/più"
@using Sistema.Ordini
@inject Carrello Carrello
@section Più { <p>sezione</p> }
<Scheda Titolo="Città" @bind-Valore="numero" @bind-Valore:after="Aggiorna" Valore:after="x" class="a @b">
    <Piede>@context.Nome è già qui</Piede>
</Scheda>
<p>posta@esempio.it @(totale + 1) @Calcola("é", 2).Campo ID@(numero) test@@numero</p>
<!-- commento --> @* commento *@
@if (mostra) { <span>@numero</span> } else { <b>@altro</b> }
@foreach (var x in Elenco) { <li>@x.Nome</li> @: testo @x }
<input @onclick="@(() => Salva("è"))" @bind:culture="@cultura" />
@code {
    int numero; // Commento
    RenderFragment F => @<b>@Interno</b>;
    void Salva(string s) { if (a < b) { <p>Dentro</p> } var t = $"{numero:D}"; }
}
"#;

/// REQ-541: un file Razor letto a ogni punto della scrittura, carattere per carattere, non fa cadere l'indice.
#[test]
fn incomplete_razor_texts_do_not_panic() {
    for (i, _) in SAMPLE.char_indices().chain([(SAMPLE.len(), ' ')]) {
        let part = &SAMPLE[..i];
        parse("P.razor", Lang::Razor, part);
        parse("P.cshtml", Lang::Cshtml, part);
    }
    // Una `@` alla fine di un tag, una sezione senza graffa e una con il nome accentato.
    for text in ["<Card @", "<Card A=@", "<Card @\u{a0}", "@section Scripts", "@section Più {", "@section Più { <p>x</p> }"] {
        parse("P.razor", Lang::Razor, text);
    }
}

/// Migliaia di blocchi annidati: oltre 256 livelli il blocco si salta fino alla sua chiusura e non è codice.
#[test]
fn deep_razor_blocks_fit_the_app_stack() {
    let text = "@{ <p>".repeat(20_000) + "@x" + &"</p> }".repeat(20_000) + " @y";
    let (s, _) = on_stack(APP_STACK, || razor::parse(&text, "P", true));
    let names: Vec<&str> = s.toks.iter().filter(|t| !t.synth()).map(|t| t.t).collect();
    assert!(!names.contains(&"x"), "il codice oltre 256 livelli non è codice");
    assert!(names.contains(&"y"), "dopo i blocchi saltati il codice riprende");
    // Le graffe di `@if` nello stesso blocco si contano senza ricorsione: bastano 64 KB.
    let text = "@if (a) { ".repeat(20_000) + "@x" + &"}".repeat(20_000) + " @y";
    let (s, _) = on_small_stack(|| razor::parse(&text, "P", true));
    assert!(s.toks.iter().any(|t| t.t == "y"));
}

/// Migliaia di tag annidati e un alias con migliaia di parti si risolvono senza ricorsione.
#[test]
fn deep_tags_and_long_aliases_fit_a_small_stack() {
    let page = "<Card>".repeat(20_000) + "<Interno />" + &"</Card>".repeat(20_000);
    let alias = format!("@using Lungo = {}.Fine\n<p>@typeof(Lungo)</p>\n", vec!["X"; 4_000].join("."));
    let p = sample_project(
        "razor-deep",
        &[
            ("App/App.csproj", r#"<Project Sdk="Microsoft.NET.Sdk.Razor"><PropertyGroup><RootNamespace>Negozio</RootNamespace></PropertyGroup></Project>"#),
            ("App/Card.razor", "@code { [Parameter] public RenderFragment ChildContent { get; set; } }\n"),
            ("App/Pagina.razor", &page),
            ("App/Alias.razor", &alias),
        ],
    );
    let empty = HashMap::new();
    let (l, c) = position(&p.dir, "App/Pagina.razor", "<|Interno");
    let tag = on_small_stack(|| brief(&p.idx.declaration("App/Pagina.razor", l, c, &empty)));
    assert_eq!(tag, "nessuno: Nessuna dichiarazione di Interno nel progetto: può venire da .NET o da un pacchetto");
    let (l, c) = position(&p.dir, "App/Alias.razor", "typeof(|Lungo)");
    let long = on_small_stack(|| brief(&p.idx.declaration("App/Alias.razor", l, c, &empty)));
    assert!(long.starts_with("nessuno: "), "{long}");
}

/// Lettura di `text` in un thread a parte, con un tempo massimo: se tornasse una lettura esponenziale o quadratica
/// la prova fallisce invece di restare ferma.
fn parse_within(text: String, limit: std::time::Duration) -> std::time::Duration {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let started = std::time::Instant::now();
        razor::parse(&text, "P", true);
        let _ = tx.send(started.elapsed());
    });
    let took = rx.recv_timeout(limit * 10).expect("lettura troppo lenta");
    assert!(took < limit, "lettura in {took:?}");
    took
}

/// La fine del valore di un attributo si trova una volta sola: le transizioni dentro il valore non la superano.
#[test]
fn attribute_values_are_read_once() {
    let nested = |n: usize| "@{<p a=".repeat(n) + "@count" + &" /> }".repeat(n) + " <Fine />";
    let comments = |n: usize| "<p title=\"ID@(@*\">".repeat(n) + " <Fine />";
    let limit = std::time::Duration::from_millis(500);
    parse_within(nested(256), limit);
    parse_within(comments(4_000), limit);
}

/// Oltre 256 livelli il blocco saltato finisce alla sua vera graffa: quelle in stringhe, caratteri e commenti non
/// contano.
#[test]
fn skipped_blocks_ignore_braces_in_strings_and_comments() {
    let inner = format!("@{{ var s = \"{}\"; var c = '}}'; /* }} */ @* }} *@ // }}\n }} @z ", "}".repeat(60));
    let text = "@{ <p>".repeat(300) + &inner + &"</p> }".repeat(300) + " @y";
    let (s, _) = on_stack(APP_STACK, || razor::parse(&text, "P", true));
    let names: Vec<&str> = s.toks.iter().filter(|t| !t.synth()).map(|t| t.t).collect();
    assert!(!names.contains(&"z") && !names.contains(&"s"), "il blocco saltato non è codice: {names:?}");
    assert!(names.contains(&"y"), "dopo il blocco il codice riprende");
}
