// Utilizzi nella finestra reale (REQ-567 - REQ-570), con progetto, dati e schermate temporanei.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchApp } from "../driver.mjs";

assert(process.env.FANTINO_EXE && process.env.FANTINO_DATA, "Impostare FANTINO_EXE e FANTINO_DATA");
const base = mkdtempSync(join(tmpdir(), "fantino-usages-"));
const out = resolve(process.env.FANTINO_SHOTS ?? base);
mkdirSync(out, { recursive: true });

const repo = join(base, "sample");
mkdirSync(join(repo, "Many"), { recursive: true });
const write = (path, text) => writeFileSync(join(repo, path), text);
write("Sample.csproj", '<Project Sdk="Microsoft.NET.Sdk.Razor"><PropertyGroup><TargetFramework>net10.0</TargetFramework><RootNamespace>Sample</RootNamespace></PropertyGroup></Project>');
write("Target.cs", [
  "namespace Sample;",
  "public class Target",
  "{",
  "    public static int Count;",
  "    public static int Once;",
  "    public int Common;",
  "    public int Rare;",
  "}",
].join("\n"));
write("Use.cs", [
  "namespace Sample;",
  "class Use",
  "{",
  "    int A() => Target.Count;",
  "    int B() => Target.Count + Target.Once;",
  "    int C(System.Collections.Generic.List<Target> all) => all[0].Count;",
  "    int D(Target t) => t.Rare;",
  "}",
].join("\n"));
write("Other.cs", "namespace Sample;\nclass Other\n{\n}\n");
write("Card.razor", [
  "<h2>@Title</h2>",
  "@code {",
  "    [Parameter] public string Title { get; set; }",
  "}",
].join("\n"));
write("Home.razor", [
  '@page "/"',
  '<Card Title="Uno" />',
  '<Card Title="Due" />',
].join("\n"));
// Molti usi di `Common`: quasi tutti di un altro simbolo, che costano tempo ma non compaiono, per vedere la tabella che
// si riempie e fermarla con Esc. `Rare` ha un solo utilizzo, ma la ricerca dura perché il nome compare ovunque.
write("Decoy.cs", "namespace Sample;\npublic class Decoy { public int Common; public int Rare; }\n");
const MANY = 3000;
for (let i = 0; i < MANY; i++) {
  write(`Many/Many${i}.cs`, `namespace Sample;\nclass Many${i}\n{\n    int T(Target t) => t.Common;\n` +
    Array.from({ length: 150 }, (_, k) => `    int M${k}(Decoy d) => d.Common + d.Common + d.Rare + d.Rare;\n`).join("") + "}\n");
}

await launchApp({ repo, out, data: join(process.env.FANTINO_DATA, "sample") }, async (app) => {
  const { js, cdp, key, until, click, shot, type } = app;
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.q = (selector) => document.querySelector(selector);
    window.active = () => q(".ftab.on .name")?.textContent;
    window.line = () => q("#editor .cm-activeLineGutter")?.textContent;
    window.openRow = (path) => [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === path);
    window.rows = () => q("#nav-results:popover-open")?.querySelectorAll(".nav-results-list button").length ?? -1;
    window.title = () => q("#nav-results:popover-open strong")?.textContent;
    window.note = () => q("#nav-results:popover-open .nav-note")?.textContent;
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
  const open = async (path) => {
    const literal = JSON.stringify(path);
    await until(`!!openRow(${literal})`);
    await js(`openRow(${literal}).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`active() === ${literal} && !!q("#editor .cm-activeLine")`);
  };
  const status = (phrase) => until(`q("#status").textContent.includes(${JSON.stringify(phrase)})`);
  const table = (heading, count) => until(`title() === ${JSON.stringify(heading)} && rows() === ${count} && note() === ""`)
    .catch(async (e) => { throw new Error(`${e.message}\ntabella: ${await js(`JSON.stringify([title(), rows(), note(), q("#status").textContent, active(), line()])`)}`); });
  const closed = () => until(`rows() === -1`);

  // REQ-511, REQ-567: Ctrl+clic sulla dichiarazione apre gli utilizzi; l'uso su `dynamic` è possibile.
  await open("Target.cs");
  // Come in goto.mjs: subito dopo l'apertura si aspetta la sottolineatura con Ctrl prima del primo Ctrl+clic.
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point("Count", 4), modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "Count"`);
  await mouse(await point("Count", 4), 2);
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  const listed = await js(`[...q("#nav-results").querySelectorAll(".nav-results-list button")].map((b) => b.textContent)`);
  assert.match(listed[0], /Use\.cs · 4/);
  assert((await js(`q("#nav-results").textContent`)).includes("Possibili"));
  await shot("usages-01-tabella");
  await key("Enter");
  await until(`active() === "Use.cs" && line() === "4" && q(".cm-nav-target")?.textContent === "Count"`);
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Target.cs" && line() === "4"`);
  console.log("OK Ctrl+clic sulla dichiarazione, tabella, salto e ritorno indietro");

  // Alt+F7 e Ctrl+Alt+F7 su un uso; menu «Vai» e menu del clic destro.
  await open("Use.cs");
  await mouse(await point("Count", 5));
  await key("F7", { alt: true });
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  await key("Escape");
  await closed();
  await key("F7", { ctrl: true, alt: true });
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  await type("all[0]");
  await until(`rows() === 1`);
  await shot("usages-02-filtro");
  await key("Escape");
  await closed();
  // Su Linux con X11 Ctrl+Alt+F7 arriva come tasto di cambio console, con un `key` che non è "F7": vale il codice.
  const console7 = { modifiers: 3, key: "Unidentified", code: "F7", windowsVirtualKeyCode: 118, nativeVirtualKeyCode: 118 };
  for (const type of ["keyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, ...console7 });
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  await key("Escape");
  await closed();
  await js(`q("#btn-menu").click()`);
  await click("#menubar button", "Vai");
  await click("#menu button:enabled", "Trova utilizzi");
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  await key("Escape");
  await closed();
  await mouse(await point("Count", 4), 0, "right");
  await until(`[...document.querySelectorAll("#menu button span")].some((s) => s.textContent === "Trova utilizzi")`);
  await shot("usages-03-menu-contestuale");
  await click("#menu button", "Trova utilizzi");
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  await key("Escape");
  await closed();
  // Riga della tabella premuta, lista ridisegnata prima del rilascio e nessun `click`, come con WebKitGTK quando arrivano
  // righe nuove: si apre la riga premuta.
  await mouse(await point("Count", 5));
  await key("F7", { alt: true });
  await table("Utilizzi di Count: 2 + 1 possibili", 3);
  await js(`(() => {
    const first = () => q("#nav-results .nav-results-list button");
    const init = { bubbles: true, cancelable: true, button: 0 };
    first().dispatchEvent(new MouseEvent("mousedown", init));
    q("#nav-results input").dispatchEvent(new Event("input", { bubbles: true }));
    first().dispatchEvent(new MouseEvent("mouseup", init));
  })()`);
  await until(`active() === "Use.cs" && line() === "4" && q(".cm-nav-target")?.textContent === "Count" && rows() === -1`);
  console.log("OK Alt+F7, Ctrl+Alt+F7 (anche come arriva su X11), filtro, menu Vai, menu del clic destro e riga premuta mentre la tabella si ridisegna");

  // REQ-569: un solo utilizzo certo salta subito; nessun utilizzo lo dice la barra di stato.
  await open("Target.cs");
  await mouse(await point("Once", 5), 2);
  await until(`active() === "Use.cs" && line() === "5" && q(".cm-nav-target")?.textContent === "Once"`);
  // REQ-531: solo Esc, un clic nel testo o un altro comando annullano l'attesa. Con alcuni ambienti la finestra perde il
  // fuoco durante il clic stesso: Ctrl+clic e perdita del fuoco nello stesso istante, e il salto avviene lo stesso.
  await open("Target.cs");
  await js(`(() => {
    const p = point("Once", 5);
    const init = { bubbles: true, cancelable: true, button: 0, ctrlKey: true, clientX: p.x, clientY: p.y };
    document.elementFromPoint(p.x, p.y).dispatchEvent(new PointerEvent("pointerdown", init));
    window.dispatchEvent(new Event("blur"));
  })()`);
  await until(`active() === "Use.cs" && line() === "5" && q(".cm-nav-target")?.textContent === "Once"`);
  assert.equal(await js(`rows()`), -1);
  // Con WebKitGTK la pressione può arrivare solo come `mousedown`, sul nome sottolineato, con il rilascio su un altro
  // elemento perché CodeMirror ridisegna le decorazioni, e senza `click`: il salto avviene lo stesso.
  await open("Target.cs");
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point("Once", 5), modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "Once"`);
  await js(`(() => {
    // Alla pressione la sottolineatura si toglie e lo span esce dal DOM: il rilascio va sulla riga.
    const p = point("Once", 5), link = q(".cm-nav-link"), line = link.closest(".cm-line");
    const init = { bubbles: true, cancelable: true, button: 0, ctrlKey: true, clientX: p.x, clientY: p.y };
    link.dispatchEvent(new MouseEvent("mousedown", init));
    if (link.isConnected) throw new Error("sottolineatura ancora presente dopo la pressione");
    line.dispatchEvent(new MouseEvent("mouseup", init));
  })()`);
  await until(`active() === "Use.cs" && line() === "5" && q(".cm-nav-target")?.textContent === "Once"`);
  await open("Other.cs");
  await js(`q("#editor .cm-content").focus()`);
  await key("a", { ctrl: true });
  await type("namespace Sample;\nclass Other\n{\n    int Lonely;\n}\n");
  await mouse(await point("Lonely", 4), 2);
  await status("Nessun utilizzo di Lonely nel progetto");
  console.log("OK un solo utilizzo con salto immediato, anche se la finestra perde il fuoco o arriva solo il mousedown, e nessun utilizzo");

  // REQ-570: gli utilizzi si cercano anche nel testo non salvato. Le altre schede si salvano da sole al cambio di
  // scheda (REQ-94): il testo non salvato è quello della scheda attiva, nei 2 secondi prima del salvataggio.
  await key("a", { ctrl: true });
  await type("namespace Sample;\nclass Other\n{\n    int D() => Target.Count;\n}\n");
  await mouse(await point("Count", 4));
  await key("F7", { alt: true });
  await table("Utilizzi di Count: 3 + 1 possibili", 4);
  assert(!readFileSync(join(repo, "Other.cs"), "utf8").includes("Target.Count"), "il testo è già stato salvato");
  assert((await js(`q("#nav-results").textContent`)).includes("Other.cs · 4"));
  await shot("usages-04-non-salvato");
  await key("Escape");
  await closed();
  console.log("OK utilizzi nel testo non salvato");

  // REQ-568: parametro di un componente Razor, dalla dichiarazione e dal tag.
  await open("Card.razor");
  await mouse(await point("Title", 3), 2);
  await table("Utilizzi di Title: 3", 3);
  await shot("usages-05-razor");
  await key("Escape");
  await closed();
  await open("Home.razor");
  await mouse(await point("Card", 2));
  await key("F7", { alt: true });
  await table("Utilizzi di Card: 2", 2);
  await key("Escape");
  await closed();
  console.log("OK utilizzi di un parametro Razor e di un componente");

  // REQ-570, REQ-591: la tabella si apre con «Ricerca...» e si riempie man mano; Esc ferma la ricerca.
  await open("Target.cs");
  let started = performance.now();
  await mouse(await point("Common", 6), 2);
  await until(`note() === "Ricerca..." && rows() > 0`);
  const firstRows = performance.now() - started;
  const before = await js(`Number(title().match(/: (\\d+)/)[1])`);
  await shot("usages-06-ricerca");
  await until(`Number(title().match(/: (\\d+)/)[1]) > ${before}`);
  await key("Escape");
  await until(`note() === "Ricerca fermata: risultati parziali"`);
  const stopped = await js(`Number(title().match(/: (\\d+)/)[1])`);
  assert(stopped < MANY, `ricerca non fermata: ${stopped}`);
  await shot("usages-07-fermata");
  await key("Escape");
  await closed();
  console.log(`OK tabella progressiva (prime righe dopo ${Math.round(firstRows)} ms) e Esc che ferma la ricerca a ${stopped} utilizzi`);

  // Un Ctrl+clic non aspetta la fine di una ricerca degli utilizzi in corso.
  await open("Target.cs");
  await mouse(await point("Common", 6), 2);
  await until(`note() === "Ricerca..."`);
  await open("Use.cs");
  started = performance.now();
  await mouse(await point("Once", 5), 2);
  await until(`active() === "Target.cs" && line() === "5"`);
  const jumped = performance.now() - started;
  assert(jumped < 1000, `Ctrl+clic in ${jumped} ms durante la ricerca`);
  console.log(`OK Ctrl+clic durante una ricerca: salto in ${Math.round(jumped)} ms`);

  // La ricerca completa: tutte le righe, con il limite di 500 visibili (REQ-566).
  started = performance.now();
  await mouse(await point("Common", 6), 2);
  await until(`note() === "" && title() === "Utilizzi di Common: ${MANY}"`);
  console.log(`OK ricerca completa di ${MANY} utilizzi in ${Math.round(performance.now() - started)} ms`);
  // Il titolo cambia subito, le righe al fotogramma successivo.
  await until(`q("#nav-results").textContent.includes("Altri ${MANY - 500} risultati: restringi scrivendo")`);
  await shot("usages-08-completa");
  await key("Escape");
  await closed();

  // Il file di partenza cambia su disco durante la ricerca e si ricarica: la tabella si chiude, mentre con Esc resta
  // con i risultati parziali. Il testo cambia solo in fondo, così le righe dei passi dopo restano quelle.
  await mouse(await point("Common", 6), 2);
  await until(`note() === "Ricerca..."`);
  write("Target.cs", readFileSync(join(repo, "Target.cs"), "utf8") + "\n// cambiato\n");
  await until(`q("#editor .cm-content").textContent.includes("// cambiato") && rows() === -1`)
    .catch(async (e) => { throw new Error(`${e.message}\nstato: ${await js(`JSON.stringify([title(), rows(), note(), active()])`)}`); });
  await new Promise((r) => setTimeout(r, 500));
  assert.equal(await js(`rows()`), -1, "tabella riaperta dopo il cambio del file");
  console.log("OK tabella chiusa quando il file di partenza cambia durante la ricerca");

  // Una risposta calcolata sul testo di prima non apre la tabella e non salta: prima la ricerca senza scrivere, per
  // sapere quanto dura (salta all'unico utilizzo, o apre la tabella se dura più di 100 ms), poi la stessa con Alt+F7,
  // che la avvia subito, e una lettera scritta appena dopo. Con Ctrl+clic la lettera arriverebbe prima della risposta
  // della dichiarazione, che già non vale più.
  await open("Target.cs");
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point("Rare", 7), modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "Rare"`);
  started = performance.now();
  await mouse(await point("Rare", 7), 2);
  await until(`active() === "Use.cs" && line() === "7" || title() === "Utilizzi di Rare: 1" && note() === ""`);
  const searched = performance.now() - started;
  if (await js(`rows()`) !== -1) {
    await key("Escape");
    await closed();
  } else await open("Target.cs");
  await mouse(await point("Rare", 7));
  await key("F7", { alt: true });
  await type("x");
  assert(await js(`q("#editor .cm-content").textContent.includes("x")`), "lettera non scritta nell'editor");
  await new Promise((r) => setTimeout(r, Math.max(1000, 2 * searched)));
  assert.equal(await js(`active()`), "Target.cs", "salto con il testo cambiato");
  assert.equal(await js(`rows()`), -1, "tabella aperta con il testo cambiato");
  await key("z", { ctrl: true });
  await until(`!q("#editor .cm-content").textContent.includes("x")`);
  console.log(`OK nessun salto né tabella da una risposta sul testo di prima (ricerca di ${Math.round(searched)} ms)`);

  // REQ-565: la riga scelta con le frecce durante la ricerca resta quella quando arrivano le altre, e Invio apre quella.
  await mouse(await point("Common", 6), 2);
  await until(`note() === "Ricerca..." && rows() > 3`);
  await key("ArrowDown");
  await key("ArrowDown");
  const picked = await js(`q("#nav-results .sel .nav-location").textContent`);
  await until(`note() === ""`);
  await until(`q("#nav-results .sel .nav-location")?.textContent === ${JSON.stringify(picked)}`);
  const [file, row] = picked.split(" · ");
  // Invio dopo la fine del ridisegno, con l'elemento attivo registrato per capire un'eventuale prova fallita.
  await js(`new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))`);
  const focused = await js(`document.activeElement?.outerHTML.slice(0, 80)`);
  await key("Enter");
  await until(`active() === ${JSON.stringify(file)} && line() === ${JSON.stringify(row)}`)
    .catch(async (e) => { throw new Error(`${e.message}\nattivo prima di Invio: ${focused}\nstato: ${await js(`JSON.stringify([active(), line(), title(), rows(), q("#status").textContent, document.activeElement?.outerHTML.slice(0, 80)])`)}`); });
  console.log(`OK riga scelta durante la ricerca conservata fino alla fine e aperta con Invio (${picked})`);
});

rmSync(join(repo, "Many"), { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
console.log("Schermate: " + out);
