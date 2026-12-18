// Navigazione nei file Razor nella finestra reale (REQ-541 - REQ-546), con progetto, dati e schermate temporanei.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

assert(process.env.FANTINO_EXE && process.env.FANTINO_DATA, "Impostare FANTINO_EXE e FANTINO_DATA");
const base = mkdtempSync(join(tmpdir(), "fantino-goto-razor-"));
const out = resolve(process.env.FANTINO_SHOTS ?? base);
mkdirSync(out, { recursive: true });

const repo = join(base, "shop");
mkdirSync(repo);
const write = (path, text) => writeFileSync(join(repo, path), text);
write("Shop.csproj", '<Project Sdk="Microsoft.NET.Sdk.Razor"><PropertyGroup><TargetFramework>net10.0</TargetFramework><RootNamespace>Shop</RootNamespace></PropertyGroup></Project>');
write("_Imports.razor", "@using Shop.Models\n");
write("Card.razor", [
  '<div class="card">',
  "    <h2>@Title</h2>",
  "    @ChildContent",
  "    @Footer",
  "</div>",
  "@code {",
  "    [Parameter] public string Title { get; set; }",
  "    [Parameter] public RenderFragment ChildContent { get; set; }",
  "    [Parameter] public RenderFragment Footer { get; set; }",
  "    [Parameter] public int Value { get; set; }",
  "    [Parameter] public EventCallback<int> ValueChanged { get; set; }",
  "}",
].join("\n"));
write("Card.razor.cs", "namespace Shop;\n\npublic partial class Card\n{\n    public void Open() { }\n}\n");
const home = [
  '@page "/"',
  '<Card Title="Ordini" @bind-Value="count">',
  "    <Footer>fine</Footer>",
  "</Card>",
  '<Card class="riquadro" />',
  '<button @onclick="Save">Salva</button>',
  "@code {",
  "    int count;",
  "    Card card;",
  "    void Save() { card.Open(); count++; }",
  "}",
].join("\n");
write("Home.razor", home);
write("Summary.cshtml", '@model Shop.Models.Order\n<input asp-for="Total" />\n');
write("Order.cs", "namespace Shop.Models;\npublic class Order { public decimal Total { get; set; } }\n");

await launchApp({ repo, out, data: join(process.env.FANTINO_DATA, "shop") }, async (app) => {
  const { js, cdp, key, until, click, shot, type } = app;
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.q = (selector) => document.querySelector(selector);
    window.active = () => q(".ftab.on .name")?.textContent;
    window.line = () => q("#editor .cm-activeLineGutter")?.textContent;
    window.openRow = (path) => [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === path);
    window.point = (word, row) => {
      const line = document.querySelectorAll("#editor .cm-line")[row - 1];
      if (!line) throw Error("Riga assente: " + row);
      const index = line.textContent.indexOf(word);
      if (index < 0) throw Error("Nome assente: " + word);
      const walk = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
      let offset = index + Math.min(word.length - 1, 2);
      for (let node; (node = walk.nextNode()); offset -= node.length) {
        if (offset >= node.length) continue;
        const range = document.createRange();
        range.setStart(node, offset);
        range.setEnd(node, offset + 1);
        const rect = range.getBoundingClientRect();
        return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
      }
    };
  `);
  const point = (word, row) => js(`point(${JSON.stringify(word)}, ${row})`);
  const mouse = async (position, modifiers = 0, button = "left") => {
    for (const type of ["mousePressed", "mouseReleased"]) {
      await cdp("Input.dispatchMouseEvent", { ...position, type, button, clickCount: 1, modifiers });
    }
  };
  const hover = async (word, row) => cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point(word, row), modifiers: 2 });
  const open = async (path) => {
    const literal = JSON.stringify(path);
    await until(`!!openRow(${literal})`);
    await js(`openRow(${literal}).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`active() === ${literal} && !!q("#editor .cm-activeLine")`);
  };
  const status = (phrase) => until(`q("#status").textContent.includes(${JSON.stringify(phrase)})`);
  /** Ctrl+clic su `word` alla riga `row` di Home.razor; arriva in `tab` alla riga `row2`, con `name` evidenziato. */
  const jump = async (word, row, tab, row2, name = word) => {
    await open("Home.razor");
    await mouse(await point(word, row), 2);
    await until(`active() === ${JSON.stringify(tab)} && line() === "${row2}"`);
    if (name) await until(`q(".cm-nav-target")?.textContent === ${JSON.stringify(name)}`);
  };
  const results = `q("#nav-results:popover-open")`;

  await open("Home.razor");
  await hover("Card", 2);
  await until(`q(".cm-nav-link")?.textContent === "Card"`);
  await shot("razor-01-sottolineatura-tag");
  await hover("Ordini", 2);
  await until(`q(".cm-nav-link")?.textContent === "Ordini"`);
  await hover("Salva", 6);
  await until(`!q(".cm-nav-link")`);
  await mouse(await point("Card", 2), 2);
  // REQ-546: dal tag si va al file `.razor`, alla prima riga, anche se il componente ha un code-behind.
  await until(`active() === "Card.razor" && line() === "1"`);
  await shot("razor-02-tag-componente");
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Home.razor" && line() === "2"`);
  console.log("OK sottolineatura nei tag, tag di componente al file .razor e ritorno indietro");

  await jump("Title", 2, "Card.razor", 7);
  await shot("razor-03-attributo-parametro");
  await jump("Value", 2, "Card.razor", 10);
  await jump("Footer", 3, "Card.razor", 9);
  await shot("razor-04-render-fragment");
  console.log("OK attributo-parametro, @bind-Value e RenderFragment");

  await jump("count", 2, "Home.razor", 8);
  await jump("Save", 6, "Home.razor", 10);
  await shot("razor-05-membro-code");
  await jump("Open", 10, "Card.razor.cs", 5);
  await shot("razor-06-code-behind");
  console.log("OK membri di @code e passaggio da .razor a .razor.cs");

  // REQ-560: da un uso C# del tipo si vede la tabella con le due parti; il file .razor viene prima.
  await open("Home.razor");
  await mouse(await point("Card", 9));
  await key("b", { ctrl: true });
  await until(`!!${results} && ${results}.querySelectorAll(".nav-results-list button").length === 2`);
  assert.match(await js(`${results}.querySelector(".nav-results-list button").textContent`), /Card\.razor\b/);
  await shot("razor-07-tabella-parti");
  await key("Enter");
  await until(`active() === "Card.razor"`);
  console.log("OK tabella delle parti del componente da un uso C#");

  // REQ-544: attributo senza parametro; REQ-513: markup e testo non sono codice.
  await open("Home.razor");
  await mouse(await point("class", 5), 2);
  await status("Nessun parametro class in Card");
  assert.equal(await js(`active()`), "Home.razor");
  await mouse(await point("Salva", 6), 2);
  await mouse(await point("Salva", 6));
  await key("b", { ctrl: true });
  await status("La navigazione vale solo per il codice C# e Razor");
  await shot("razor-08-markup");
  await open("Card.razor");
  await hover("div", 1);
  await sleep(150);
  assert.equal(await js(`!!q(".cm-nav-link")`), false);
  console.log("OK attributo senza parametro, markup e tag HTML");

  // REQ-578, REQ-579: menu «Vai» e menu del clic destro anche nei file Razor.
  await open("Home.razor");
  await mouse(await point("Footer", 3));
  await js(`q("#btn-menu").click()`);
  await click("#menubar button", "Vai");
  await click("#menu button:enabled", "Dichiarazione o utilizzi");
  await until(`active() === "Card.razor" && line() === "9"`);
  await open("Home.razor");
  await mouse(await point("Title", 2), 0, "right");
  await until(`q("#menu button span")?.textContent === "Vai alla dichiarazione"`);
  await shot("razor-09-menu-contestuale");
  await click("#menu button", "Vai alla dichiarazione");
  await until(`active() === "Card.razor" && line() === "7"`);
  console.log("OK menu Vai e menu del clic destro");

  // REQ-541: pagina .cshtml con `@model` e `asp-for`.
  await open("Summary.cshtml");
  await mouse(await point("Total", 2), 2);
  await until(`active() === "Order.cs" && line() === "2" && q(".cm-nav-target")?.textContent === "Total"`);
  await shot("razor-10-cshtml");
  console.log("OK asp-for nella pagina .cshtml");

  // REQ-515: il testo non salvato della scheda Razor vale per la navigazione.
  await open("Home.razor");
  await js(`q("#editor .cm-content").focus()`);
  await key("a", { ctrl: true });
  await type("<p>@fresh</p>\n@code {\n    int fresh = 1;\n}\n");
  await mouse(await point("fresh", 1), 2);
  await until(`line() === "3" && q(".cm-nav-target")?.textContent === "fresh"`);
  assert.equal(readFileSync(join(repo, "Home.razor"), "utf8"), home);
  console.log("OK testo non salvato del file Razor");
});
console.log("Schermate: " + out);
