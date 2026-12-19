// Prova dei nomi da sottolineare con Ctrl (ui/src/nav/names.ts), senza finestra: node tools/e2e/navigation/names.mjs
// Node importa il file TypeScript togliendo i tipi.
import assert from "node:assert/strict";

const { nameAt } = await import(new URL("../../../ui/src/nav/names.ts", import.meta.url).href);

/** Nome sotto la prima occorrenza di `word` (o la `nth`-esima) nel testo; `kind` è "cs", "razor" o "cshtml". */
function at(src, word, nth = 1, kind = "cs") {
  let pos = -1;
  for (let i = 0; i < nth; i++) pos = src.indexOf(word, pos + 1);
  assert(pos >= 0, `«${word}» non trovato`);
  const name = nameAt({ toString: () => src }, pos, false, kind);
  return name ? src.slice(name.from, name.to) : undefined;
}

// REQ-520: `@"""` apre una stringa verbatim che comincia con una virgoletta; senza `@` tre virgolette aprono una raw.
assert.equal(at('var a = @"""Uno" + Due;', "Uno"), undefined);
assert.equal(at('var a = @"""Uno" + Due;', "Due"), "Due");
assert.equal(at('var a = """Raw "x" """ + Tre;', "Tre"), "Tre");
assert.equal(at('var a = """Raw "x" """ + Tre;', "Raw"), undefined);

// REQ-556: `new (` e `: this(` sono nomi anche con commenti in mezzo; `new /*a*/ T /*b*/ ()` no, il nome è `T`.
assert.equal(at("object o = new /* c */ ();", "new"), "new");
assert.equal(at("object o = new // riga\n ();", "new"), "new");
assert.equal(at("A() : this /* x */ (1) { }", "this"), "this");
assert.equal(at("object o = new /*a*/ T /*b*/ ();", "new"), undefined);
assert.equal(at("object o = new /*a*/ T /*b*/ ();", "T"), "T");

// Molti commenti dopo `new`: la scansione è lineare e resta sotto i 5 ms.
const many = "object o = new " + "/**/".repeat(1000) + " Type();";
const started = performance.now();
assert.equal(at(many, "new"), undefined);
assert.equal(at(many, "Type"), "Type");
const ms = performance.now() - started;
assert(ms < 5, `1.000 commenti in ${ms.toFixed(1)} ms`);

// REQ-541 - REQ-545: nei file Razor sono nomi le parti C#, i tag dei componenti e i loro attributi; il markup no.
const page = `@page "/ordini"
@using Sample.Data
@inherits BasePage
@inject Service Svc
<h1 class="titolo">Ordini @Title</h1>
<Card Title="Ciao" @bind-Valore="numero" Valore:after="Aggiorna" @bind-Valore:after="Ricarica" Items="lista" class="x" @onclick="Salva">
    <ChildContent>@context.Nome</ChildContent>
</Card>
<p>posta@esempio.it @(totale + 1) @Calcola(2).Campo</p>
@* commento Nascosto *@
<!-- Commento -->
@if (mostra) { <span>@numero</span> } else { <b>@altro</b> }
@foreach (var x in Elenco) { <li>@x.Nome</li> }
<Sample.Comuni.Riepilogo />
<input @onfocus="@(() => Pulisci("Testo"))" />
@code {
    int numero; // Commento
    RenderFragment F => @<b>@Interno</b>;
    void Salva() { if (a < b) { <p>Dentro</p> } }
    string s = "Stringa";
}
`;
const razor = (word, nth = 1) => at(page, word, nth, "razor");
const names = {
  Title: "Title", Card: "Card", Ciao: "Ciao", Ricarica: "Ricarica", lista: "lista", Salva: "Salva", ChildContent: "ChildContent",
  context: "context", totale: "totale", Calcola: "Calcola", Campo: "Campo", mostra: "mostra", altro: "altro", Elenco: "Elenco",
  Riepilogo: "Sample.Comuni.Riepilogo", Pulisci: "Pulisci", Interno: "Interno", Sample: "Sample", BasePage: "BasePage", Service: "Service",
  Svc: "Svc",
};
for (const [word, name] of Object.entries(names)) assert.equal(razor(word), name, word);
for (const word of ["page", "ordini", "titolo", "Ordini", "h1", "bind", "after", "Aggiorna", "esempio", "Nascosto", "Commento", "span", "Testo", "Dentro", "Stringa"]) {
  assert.equal(razor(word), undefined, word);
}
assert.equal(razor("Title", 2), "Title");
assert.equal(razor("Card", 2), "Card");
assert.equal(razor("ChildContent", 2), "ChildContent");
assert.equal(razor("Valore"), "Valore");
assert.equal(razor("Valore", 2), "Valore");
assert.equal(razor("Valore", 3), "Valore");
assert.equal(razor("class"), undefined);
assert.equal(razor("class", 2), "class");
assert.equal(razor("numero", 2), "numero");
assert.equal(razor("numero", 3), "numero");
assert.equal(razor("Commento", 2), undefined);
assert.equal(razor("Nome"), "Nome");
// `.cshtml`: i valori di `asp-for` sono espressioni sul modello.
assert.equal(at('@model Ordine\n<input asp-for="Totale" class="Largo" />', "Totale", 1, "cshtml"), "Totale");
assert.equal(at('@model Ordine\n<input asp-for="Totale" class="Largo" />', "Largo", 1, "cshtml"), undefined);
assert.equal(at('@model Ordine\n<input asp-for="Totale" />', "Ordine", 1, "cshtml"), "Ordine");

// Casi della revisione: escape, commenti, chiamate nei valori, confronti nel codice, email, tag helper, `@class`, `@bind:`.
const R = (src, word, nth = 1) => at(src, word, nth, "razor");
assert.equal(R('<Card Title="@@count" />', "count"), undefined);
assert.equal(R('<Card Title="@* count *@" />', "count"), undefined);
assert.equal(R('<button @onclick="@@count" />', "count"), undefined);
assert.equal(R('<Card Title="@Format("abc", count)" Value="x" />', "count"), "count");
assert.equal(R('<Card Title="@Format("abc", count)" Value="x" />', "Value"), "Value");
const compare = "@code { bool C() { if (Get()<count) { return true; } return Get() <count; } int After; }";
assert.equal(R(compare, "count"), "count");
assert.equal(R(compare, "count", 2), "count");
assert.equal(R(compare, "After"), "After");
assert.equal(R("<p>ID@(count)</p>", "count"), "count");
assert.equal(R("<p>test@@count</p>", "count"), undefined);
assert.equal(R('<div class="ID@(count)"></div>', "count"), "count");
assert.equal(R('<div class="a@@count"></div>', "count"), undefined);
assert.equal(R('<label for="count">x</label>', "count"), undefined);
assert.equal(at('<label for="count">x</label>', "count", 1, "cshtml"), "count");
assert.equal(R("@code { int @class; int F() => @class; }", "class", 2), "@class");
assert.equal(R('<input @bind:culture="@cultura" @bind:format="yyyy" />', "cultura"), "cultura");
assert.equal(R('<input @bind:culture="@cultura" @bind:format="yyyy" />', "yyyy"), undefined);

// La fine del valore di un attributo si trova una volta sola, saltando le stringhe C# e i commenti che ci sono dentro.
assert.equal(R('<Card Title="@* "Value" *@" />', "Value"), undefined);
assert.equal(R('<Card Title="@Format(" /> <Grid />', "Grid"), "Grid");
assert.equal(R('<Card Title="@await Format("abc", count)" Value="x" />', "count"), "count");
assert.equal(R('<Card Title="@await Format("abc", count)" Value="x" />', "Value"), "Value");
assert.equal(R('<Card Title="ID@(Format("abc", count))" Value="x" />', "count"), "count");
assert.equal(R('<Card Title="ID@(Format("abc", count))" Value="x" />', "Value"), "Value");
assert.equal(R('<Card Title="@Format(@* count *@ 0)" />', "count"), undefined);
assert.equal(R('<Card Title="a > b" Value="x" />', "Value"), undefined, "senza chiusura prima del primo > il tag finisce lì");
// Il `>` di `=>` non chiude il tag: dopo il valore il tag e il blocco `@code` si leggono come prima.
assert.equal(R('<Card OnClick="(_) => Fai()" Value="x" />', "Value"), "Value");
const arrow = '<A>\n@if (x)\n{\n    <B OnClick="(_) => F(c)" />\n}\n</A>\n@code {\n    private List<int> items;\n    int N() => items.Count;\n}\n';
assert.equal(R(arrow, "items", 2), "items");
// Anche senza virgolette: `OnClick=@(()=>F())` arriva fino allo spazio; un `>` che non segue `=` chiude ancora il tag.
assert.equal(R('<Card OnClick=@(()=>F(count)) Value="x" />', "count"), "count");
assert.equal(R('<Card OnClick=@(()=>F(count)) Value="x" />', "Value"), "Value");
assert.equal(R('<Card Note=a>b Value="x" />', "Value"), undefined, "senza virgolette il tag finisce al primo > che non segue =");
// Un valore senza virgolette che comincia con `@(` arriva alla parentesi che chiude l'espressione, anche con spazi.
for (const v of ['@(() => F(count))', '@(()=> F(count))', '@(() => F(")", count))']) {
  assert.equal(R(`<Card OnClick=${v} Value="x" />`, "count"), "count", v);
  assert.equal(R(`<Card OnClick=${v} Value="x" />`, "Value"), "Value", v);
}

// I due generatori della revisione: transizioni dentro i valori e commenti non chiusi, migliore di tre giri sotto 50 ms.
const generators = {
  "blocchi annidati nei valori": "@{<p a=".repeat(256) + "@count" + " /> }".repeat(256) + " <Fine />",
  "commenti non chiusi in @(": '<p title="ID@(@*">'.repeat(4000) + " <Fine />",
};
for (const [label, src] of Object.entries(generators)) {
  let took = Infinity;
  for (let i = 0; i < 3; i++) {
    const started = performance.now();
    nameAt({ toString: () => src }, src.length - 3, false, "razor");
    took = Math.min(took, performance.now() - started);
  }
  assert(took < 50, `${label}: ${took.toFixed(1)} ms`);
}

// 32.000 elementi patologici, ognuno sotto i 50 ms: commenti e stringhe non chiusi negli attributi, file di `$`. Vale il
// migliore di tre giri, per togliere compilazione e pulizia della memoria: un errore quadratico costerebbe secondi.
const elements = {
  // Il commento non si chiude: il valore arriva alla fine della riga, cioè del testo, e `<Fine />` ne fa parte.
  "@* non chiuso in un attributo": ['<p title="@*">'.repeat(32000) + "<Fine />", "razor", undefined],
  "/* non chiuso in un attributo": ['<Card A="/*" />'.repeat(32000) + "<Fine />", "razor"],
  "stringa non chiusa in un attributo": ["<Card A='\"x' />".repeat(32000) + "<Fine />", "razor"],
  "new e commento in un attributo": ['<Card A="new /*" />'.repeat(32000) + "<Fine />", "razor"],
  "sequenza di $ nel C#": ["$".repeat(32000) + " Fine", "cs"],
  "sequenze di $@ nel C#": ["$$$@".repeat(32000) + " Fine", "cs"],
  "sequenza di $ in @code": ["@code { " + "$".repeat(32000) + " Fine }", "razor"],
};
let slowest = 0;
for (const [label, [src, kind, ...rest]] of Object.entries(elements)) {
  const expected = rest.length ? rest[0] : "Fine";
  let took = Infinity;
  for (let i = 0; i < 3; i++) {
    const started = performance.now();
    assert.equal(at(src, "Fine", 1, kind), expected, label);
    took = Math.min(took, performance.now() - started);
  }
  assert(took < 50, `${label}: ${took.toFixed(1)} ms`);
  slowest = Math.max(slowest, took);
}

// Testi Razor patologici: la scansione è lineare.
const heavy = [
  "<Card " + 'A="@(x)" B=1 '.repeat(20000) + "/>",
  "@if (a) { " + "<p>@b</p> ".repeat(20000) + "}",
  '<p title="' + "@".repeat(40000) + '">',
  "<Card " + "<Card ".repeat(20000),
  '<Card A="@(' + "(".repeat(20000),
  "@code { " + "<p> ".repeat(20000),
  "</Card> ".repeat(20000),
].join("\n") + "\n<Fine />";
// Annidamenti di migliaia di livelli non bloccano: i nomi oltre la pila non si riconoscono, senza errori.
assert.equal(at("@{ <p>".repeat(20000) + " Fine", "Fine", 1, "razor"), undefined);
assert.equal(at('$"{'.repeat(20000) + " Fine", "Fine"), undefined);
const razorStarted = performance.now();
assert.equal(at(heavy, "Fine", 1, "razor"), "Fine");
const razorMs = performance.now() - razorStarted;
assert(razorMs < 400, `${heavy.length} caratteri Razor in ${razorMs.toFixed(1)} ms`);
console.log(`Nomi: tutte le verifiche riuscite (1.000 commenti in ${ms.toFixed(2)} ms, 32.000 elementi patologici al più in ${slowest.toFixed(1)} ms, ${(heavy.length / 1000).toFixed(0)} mila caratteri Razor in ${razorMs.toFixed(1)} ms)`);
