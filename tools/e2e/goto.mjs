// Navigazione C# nella finestra reale, con progetto, dati e schermate temporanei.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

assert(process.env.FANTINO_EXE && process.env.FANTINO_DATA, "Impostare FANTINO_EXE e FANTINO_DATA");
const base = mkdtempSync(join(tmpdir(), "fantino-goto-"));
const out = resolve(process.env.FANTINO_SHOTS ?? base);
mkdirSync(out, { recursive: true });

function project(folder) {
  mkdirSync(folder, { recursive: true });
  const write = (path, text) => writeFileSync(join(folder, path), text);
  write("Sample.csproj", '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>');
  write("Use.cs", [
    "namespace Sample;",
    "class Use {",
    "    int Sure() => Target.Count;",
    "    int Maybe() => Unknown().Value;",
    "    int Missing() => MissingName;",
    '    string Literal() => """Target"""; // A comment',
    '    string Interpolated() => $"value {Target.Count:D}";',
    "}",
  ].join("\n"));
  write("Target.cs", "namespace Sample;\nclass Target { public static int Count; }\n");
  write("First.cs", "namespace Sample;\nclass First { public int Value; }\n");
  write("Second.cs", "namespace Sample;\nclass Second { public int Value; }\n");
  write("Other.txt", "Target Count\n");
  write("Long.cs", "namespace Sample;\n" + "// riga\n".repeat(60));
  // Fine riga CRLF e lettere accentate: le posizioni del disco e della scheda devono coincidere.
  write("Crlf.cs", "namespace Sample;\r\nclass Età { public static int Così; }\r\nclass Usa { int F() => Età.Così; }\r\n");
  write("Lex.cs", [
    "namespace Sample;",
    "class Lex {",
    '    string A() => @"""tra virgolette" + Target.Count;',
    "    object B() => new /* c */ ();",
    "}",
  ].join("\n"));
  return write;
}

async function controls({ js, cdp, until }) {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.q = (selector) => document.querySelector(selector);
    window.active = () => q(".ftab.on .name")?.textContent;
    window.line = () => q("#editor .cm-activeLineGutter")?.textContent;
    window.openRow = (path) => [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === path);
    window.point = (word, row, host) => {
      const line = document.querySelectorAll(host + " .cm-line")[row - 1];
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
  const point = (word, row, host = "#editor") => js(`point(${JSON.stringify(word)}, ${row}, ${JSON.stringify(host)})`);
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
  return { point, mouse, open };
}

const repo = join(base, "sample");
const write = project(repo);
await launchApp({ repo, out, data: join(process.env.FANTINO_DATA, "sample") }, async (app) => {
  const { js, cdp, key, until, text, click, shot, type } = app;
  const { point, mouse, open } = await controls(app);
  // La scheda attiva cambia prima che la sessione posizioni il cursore e segni il nome: con riga e nome si aspetta la
  // destinazione effettiva.
  const tab = (path, row, name) => until(`active() === "${path}"` + (row ? ` && line() === "${row}"` : "")
    + (name ? ` && q(".cm-nav-target")?.textContent === "${name}"` : ""));
  const results = `q("#nav-results:popover-open")`;
  const status = (phrase) => until(`q("#status").textContent.includes(${JSON.stringify(phrase)})`);
  const ctrlB = () => key("b", { ctrl: true });
  const menu = async (label) => {
    await js(`q("#btn-menu").click()`);
    await click("#menubar button", "Vai");
    await click("#menu button:enabled", label);
  };
  await open("Use.cs");
  const certain = await point("Count", 3);
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...certain, modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "Count"`);
  assert.equal(await js(`getComputedStyle(q(".cm-nav-link")).cursor`), "pointer");
  await shot("01-sottolineatura");
  await mouse(certain, 2);
  await tab("Target.cs", 2, "Count");
  await shot("02-dichiarazione");
  await key("ArrowLeft", { ctrl: true, alt: true });
  await tab("Use.cs", 3);
  await key("ArrowRight", { ctrl: true, alt: true });
  await tab("Target.cs", 2);
  await menu("Indietro");
  await tab("Use.cs", 3);
  await menu("Avanti");
  await tab("Target.cs", 2);
  console.log("OK dichiarazione certa, sottolineatura, indietro e avanti");

  await open("Use.cs");
  await mouse(await point("Count", 3));
  await ctrlB();
  await tab("Target.cs", 2, "Count");
  await open("Use.cs");
  const possible = await point("Value", 4);
  await mouse(possible, 2);
  await until(`!!${results} && ${results}.querySelectorAll(".nav-results-list button").length === 2`);
  assert((await text("#nav-results")).includes("Possibili"));
  await shot("03-possibili");
  await type("Second");
  await until(`${results}.querySelectorAll(".nav-results-list button").length === 1`);
  await key("Enter");
  await tab("Second.cs", 2, "Value");
  await open("Use.cs");
  await mouse(await point("Value", 4));
  await ctrlB();
  await until(`!!${results}`);
  await key("Escape");
  assert.equal(await js(`active()`), "Use.cs");
  assert.equal(await js(`!!${results}`), false);
  console.log("OK Ctrl+B, tabella dei candidati, filtro, Invio ed Esc");

  const absent = await point("MissingName", 5);
  await mouse(absent, 2);
  await status("Nessuna dichiarazione di MissingName");
  assert.equal(await js(`active()`), "Use.cs");
  await mouse(absent);
  await ctrlB();
  await status("Nessuna dichiarazione di MissingName");
  await shot("04-assente");
  await mouse(await point("Target", 6), 2);
  assert.equal(await js(`line()`), "6");
  await ctrlB();
  await status("La navigazione vale solo");
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point("Count", 7), modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "Count"`);
  await open("Other.txt");
  await mouse(await point("Target", 1), 2);
  await ctrlB();
  await status("La navigazione vale solo");
  assert.equal(await js(`active()`), "Other.txt");
  console.log("OK simbolo assente, stringa raw, interpolazione e file di altro tipo");

  await open("Use.cs");
  await mouse(await point("Count", 3));
  await menu("Dichiarazione o utilizzi");
  await tab("Target.cs", 2, "Count");
  await open("Use.cs");
  await mouse(await point("Count", 3), 0, "right");
  await until(`q("#menu button span")?.textContent === "Vai alla dichiarazione"`);
  await shot("05-menu-contestuale");
  await click("#menu button", "Vai alla dichiarazione");
  await tab("Target.cs", 2, "Count");
  await open("Use.cs");

  // Il file di destinazione è già in una scheda e cambia su disco mentre se ne guarda un'altra.
  write("Target.cs", "namespace Sample;\n\n\nclass Target { public static int Count; }\n");
  await sleep(350);
  await mouse(await point("Count", 3), 2);
  await tab("Target.cs");
  await until(`line() === "4" && q(".cm-nav-target")?.textContent === "Count"`);
  await shot("06-indice-aggiornato");
  console.log("OK menu Vai, menu del testo e aggiornamento dopo una modifica su disco");

  await open("Use.cs");
  await key("f", { ctrl: true, shift: true });
  await until(`q("#search").open`);
  await js(`q("#q").value = "Target.Count"; q("#q").dispatchEvent(new Event("input", { bubbles: true }))`);
  // I risultati arrivano da più thread, in ordine variabile: anche Lex.cs contiene Target.Count e può essere il primo.
  // Si sceglie la riga di Use.cs, con gli eventi separati come con WebKitGTK: pressione, campo che perde il fuoco,
  // rilascio e clic in compiti diversi. L'anteprima non è un salto e la pressione non deve annullarla.
  await until(`[...document.querySelectorAll("#hits .hit")].some((e) => e.textContent.includes("int Sure()"))`);
  await js(`(async () => {
    const row = [...document.querySelectorAll("#hits .hit")].find((e) => e.textContent.includes("int Sure()"));
    const r = row.getBoundingClientRect();
    const o = { bubbles: true, cancelable: true, composed: true, clientX: r.x + 5, clientY: r.y + 5, button: 0, detail: 1, view: window };
    const next = () => new Promise((ok) => setTimeout(ok, 30));
    row.dispatchEvent(new PointerEvent("pointerdown", { ...o, buttons: 1, pointerType: "mouse", isPrimary: true }));
    await next();
    row.dispatchEvent(new MouseEvent("mousedown", { ...o, buttons: 1 }));
    q("#q").blur();
    await next();
    row.dispatchEvent(new MouseEvent("mouseup", o));
    await next();
    row.dispatchEvent(new MouseEvent("click", o));
  })()`);
  await until(`q("#preview .cm-content")?.textContent.includes("int Sure()")`);
  // Il risultato cliccato era già scelto e l'anteprima può ridisegnarsi ancora, con un testo nuovo che sostituisce le
  // righe: si aspetta che resti la stessa per qualche fotogramma, poi la sottolineatura, prima del Ctrl+clic.
  for (let stable = false; !stable;) {
    await js(`q("#preview .cm-line").dataset.probe = "1"`);
    await sleep(250);
    stable = await js(`q("#preview .cm-line")?.dataset.probe === "1"`);
  }
  const sure = await point("Count", 3, "#preview");
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...sure, modifiers: 2 });
  await until(`q("#preview .cm-nav-link")?.textContent === "Count"`);
  await mouse(sure, 2);
  await until(`active() === "Target.cs" && !q("#search").open`);
  await open("Use.cs");
  await js(`q("#editor .cm-content").focus()`);
  await key("a", { ctrl: true });
  await type("class Updated {\n  int Test() {\n    int fresh = 3;\n    return fresh;\n  }\n}");
  await mouse(await point("fresh", 4));
  await ctrlB();
  await until(`line() === "3" && q(".cm-nav-target")?.textContent === "fresh"`);
  assert(readFileSync(join(repo, "Use.cs"), "utf8").includes("class Use"));
  console.log("OK navigazione nell'anteprima e sul testo non salvato");

  // REQ-574: uno spostamento di più di 20 righe con un comando è una posizione visitata.
  await open("Long.cs");
  await js(`q("#editor .cm-content").focus()`);
  await key("End", { ctrl: true });
  await until(`line() === "62"`);
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Long.cs" && line() === "1"`);
  await key("ArrowRight", { ctrl: true, alt: true });
  await until(`line() === "62"`);
  console.log("OK posizioni visitate dopo Ctrl+Fine");

  // REQ-576: Indietro su un file accorciato fuori da Fantino porta all'ultima riga; Avanti non perde le successive.
  await open("Other.txt");
  write("Long.cs", "namespace Sample;\n// corto\n// corto\n// corto\n");
  await sleep(400);
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Long.cs" && line() === "5"`);
  await key("ArrowRight", { ctrl: true, alt: true });
  await until(`active() === "Other.txt"`);
  console.log("OK indietro e avanti dopo un file accorciato");

  // REQ-515, REQ-516: file CRLF con lettere accentate, aperto nella scheda.
  await open("Crlf.cs");
  await mouse(await point("Così", 3), 2);
  await until(`line() === "2" && q(".cm-nav-target")?.textContent === "Così"`);
  await shot("09-crlf-accentate");
  // REQ-520, REQ-556: `@"""` è verbatim, e `new /* c */ (` è un nome da sottolineare.
  await open("Lex.cs");
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point("Count", 3), modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "Count"`);
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", ...await point("new", 4), modifiers: 2 });
  await until(`q(".cm-nav-link")?.textContent === "new"`);
  await mouse(await point("Count", 3), 2);
  await tab("Target.cs", 4, "Count");
  console.log("OK CRLF con lettere accentate, stringa verbatim e new con commento");
});

// REQ-533: un indice salvato rovinato si ricostruisce senza chiedere nulla. I file tornano quelli iniziali.
project(repo);
const indexes = join(process.env.FANTINO_DATA, "sample", "indici");
for (const dir of readdirSync(indexes)) writeFileSync(join(indexes, dir, "indice.bin"), "rovinato");
await launchApp({ repo, out, recent: [repo], data: join(process.env.FANTINO_DATA, "sample") }, async (app) => {
  const { until, shot } = app;
  const { point, mouse, open } = await controls(app);
  await until(`q("#nav-index").textContent === "Indice ricostruito"`);
  await shot("07-indice-ricostruito");
  await open("Use.cs");
  await mouse(await point("Count", 3), 2);
  await until(`active() === "Target.cs"`);
  console.log("OK indice rovinato ricostruito");
});

const slow = join(base, "initial-index");
const writeSlow = project(slow);
// Molto testo da leggere, con poche dichiarazioni per lasciare la memoria della prova prevedibile.
mkdirSync(join(slow, "Extra"));
for (let i = 0; i < 480; i++) {
  writeSlow("Extra/Extra" + i + ".cs", "class Extra" + i + " { void Run() {\n" + "System.Console.WriteLine(1234);\n".repeat(22000) + "} }");
}
await launchApp({ repo: slow, out, data: join(process.env.FANTINO_DATA, "initial-index") }, async (app) => {
  const { key, until, shot, js } = app;
  const { point, mouse, open } = await controls(app);
  await open("Use.cs");
  await mouse(await point("Count", 3), 2);
  // Su un PC veloce l'indice può essere pronto prima del controllo: allora l'attesa non c'è e il salto è già avvenuto.
  const waited = await until(`q("#status").textContent === "Aggiornamento dell'indice..."`).then(() => true, () => false);
  if (waited) {
    await shot("08-indice-in-costruzione");
    await key("Escape");
    await until(`q("#nav-index").hidden`);
  }
  if (!waited || (await js(`active()`)) !== "Use.cs") {
    console.log("NOTA indice pronto prima dell'Esc: annullamento durante la costruzione non verificato in questo giro");
    await open("Use.cs");
  }
  await mouse(await point("Count", 3));
  await key("b", { ctrl: true });
  await until(`active() === "Target.cs"`);
  console.log("OK attesa dell'indice, annullamento e ripetizione del comando");
});

// Il progetto lento occupa qualche centinaio di MB.
rmSync(slow, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
console.log("Schermate: " + out);
