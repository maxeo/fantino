// Classe madre e derivate nella finestra reale (REQ-571 - REQ-573, REQ-578 - REQ-580), con progetto, dati e schermate
// temporanei.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { launchApp } from "../driver.mjs";

assert(process.env.FANTINO_EXE && process.env.FANTINO_DATA, "Impostare FANTINO_EXE e FANTINO_DATA");
const base = mkdtempSync(join(tmpdir(), "fantino-hierarchy-"));
const out = resolve(process.env.FANTINO_SHOTS ?? base);
mkdirSync(out, { recursive: true });

const repo = join(base, "sample");
mkdirSync(repo, { recursive: true });
const write = (path, text) => writeFileSync(join(repo, path), text);
write("Sample.csproj", '<Project Sdk="Microsoft.NET.Sdk.Razor"><PropertyGroup><TargetFramework>net10.0</TargetFramework><RootNamespace>Sample</RootNamespace></PropertyGroup></Project>');
write("Shapes.cs", [
  "namespace Sample;",
  "public interface IShape { double Surface(); }",
  "public interface ILabel { string Describe(); }",
  "public abstract class Shape : IShape",
  "{",
  "    public abstract double Surface();",
  '    public virtual string Describe() => "forma";',
  "}",
  "public class Circle : Shape",
  "{",
  "    public override double Surface() => 3;",
  "}",
  "public class Ring : Circle { }",
  "public sealed class Square : Shape, ILabel",
  "{",
  "    public override double Surface() => 4;",
  '    public override string Describe() => "quadrato";',
  "}",
].join("\n"));
// Due tipi con lo stesso nome in due namespace importati: la base è possibile (REQ-573).
write("Twins.cs", [
  "namespace Left { public class Twin { } }",
  "namespace Right { public class Twin { } }",
  "namespace Pair { using Left; using Right; public class Duo : Twin { } }",
].join("\n"));
write("Base.cs", [
  "using Microsoft.AspNetCore.Components;",
  "namespace Sample;",
  "public class PageBase : ComponentBase { }",
  "public interface IMark { }",
].join("\n"));
write("Home.razor", ['@page "/"', "@inherits PageBase", "@implements IMark", "<h1>Ciao</h1>"].join("\n"));
write("Other.razor", "<Home />\n");
write("README.md", "# Forme\n");
write("Big.cs", "namespace Sample;\npublic class Big { }\n" + "// riga\n".repeat(10));
write("Kid.cs", "namespace Sample; public class Kid2 : Big { }\n" + "// riga\n".repeat(28) + "public class Kid : Big { }\n");

await launchApp({ repo, out, data: join(process.env.FANTINO_DATA, "sample") }, async (app) => {
  const { js, cdp, key, until, click, shot } = app;
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.q = (selector) => document.querySelector(selector);
    window.active = () => q(".ftab.on .name")?.textContent;
    window.line = () => q("#editor .cm-activeLineGutter")?.textContent;
    window.openRow = (path) => [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === path);
    window.rows = () => q("#nav-results:popover-open")?.querySelectorAll(".nav-results-list button").length ?? -1;
    window.title = () => q("#nav-results:popover-open strong")?.textContent;
    window.listed = () => [...q("#nav-results").querySelectorAll(".nav-results-list button .nav-location")].map((b) => b.textContent);
    window.point = (word, row, host = "#editor") => {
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
  /** Cursore sul nome alla riga indicata, con un clic. */
  const at = async (word, row) => {
    await mouse(await point(word, row));
    await until(`line() === "${row}"`);
  };
  const up = () => key("u", { ctrl: true });
  const down = () => key("b", { ctrl: true, alt: true });
  const status = (phrase) => until(`q("#status").textContent.includes(${JSON.stringify(phrase)})`)
    .catch(async (e) => { throw new Error(`${e.message}\nbarra di stato: ${await js(`q("#status").textContent`)}`); });
  const landed = (file, row, name) => until(`active() === ${JSON.stringify(file)} && line() === "${row}" && q(".cm-nav-target")?.textContent === ${JSON.stringify(name)}`)
    .catch(async (e) => { throw new Error(`${e.message}\nstato: ${await js(`JSON.stringify([active(), line(), title(), q("#status").textContent])`)}`); });
  const table = (heading, count) => until(`title() === ${JSON.stringify(heading)} && rows() === ${count}`)
    .catch(async (e) => { throw new Error(`${e.message}\ntabella: ${await js(`JSON.stringify([title(), rows(), q("#status").textContent, active(), line()])`)}`); });
  const closed = () => until(`rows() === -1`);

  // REQ-571: Ctrl+U su un tipo con una sola classe madre salta subito.
  await open("Shapes.cs");
  await at("Ring", 13);
  await up();
  await landed("Shapes.cs", 9, "Circle");
  // Su un membro con override: il membro sovrascritto.
  await at("Surface", 11);
  await up();
  await landed("Shapes.cs", 6, "Surface");
  console.log("OK Ctrl+U su un tipo e su un override, con salto immediato");

  // Più risultati: tabella con la classe madre prima delle interfacce, frecce e Invio.
  await at("Square", 14);
  await up();
  await table("Tipi da cui eredita Square", 2);
  assert.deepEqual(await js(`listed()`), ["Shapes.cs · 4", "Shapes.cs · 3"]);
  await shot("hierarchy-01-madre");
  await key("ArrowDown");
  await key("Enter");
  await landed("Shapes.cs", 3, "ILabel");
  await at("Describe", 17);
  await up();
  await table("Membri base di Describe", 2);
  await key("Escape");
  await closed();
  console.log("OK tabelle «Tipi da cui eredita» e «Membri base», frecce, Invio ed Esc");

  // REQ-572: derivate dirette prima delle indirette; override di un membro astratto.
  await at("Shape", 4);
  await down();
  await table("Derivate di Shape", 3);
  assert.deepEqual(await js(`listed()`), ["Shapes.cs · 9", "Shapes.cs · 14", "Shapes.cs · 13"]);
  await shot("hierarchy-02-derivate");
  await key("Enter");
  await landed("Shapes.cs", 9, "Circle");
  await at("Surface", 6);
  await down();
  await table("Derivate di Surface", 2);
  await key("Escape");
  await closed();
  // Su X11 Ctrl+Alt+<tasto> può arrivare con un `key` diverso: vale il codice del tasto.
  await at("Shape", 4);
  const x11 = { modifiers: 3, key: "Unidentified", code: "KeyB", windowsVirtualKeyCode: 66, nativeVirtualKeyCode: 66 };
  for (const type of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, ...x11 });
  await table("Derivate di Shape", 3);
  await key("Escape");
  await closed();
  console.log("OK Ctrl+Alt+B su un tipo e su un membro astratto, anche come può arrivare su X11");

  // Messaggi senza risultati.
  await at("IShape", 2);
  await up();
  await status("IShape non ha tipi da cui eredita");
  await at("Ring", 13);
  await down();
  await status("Nessuna classe derivata da Ring nel progetto");
  console.log("OK messaggi senza tipi da cui eredita e senza derivate");

  // REQ-573: una base con lo stesso nome in due namespace dà risultati possibili, nel gruppo «Possibili».
  await open("Twins.cs");
  await at("Duo", 3);
  await up();
  await table("Tipi da cui eredita Duo", 2);
  assert((await js(`q("#nav-results").textContent`)).includes("Possibili"));
  await key("Escape");
  await closed();
  console.log("OK base possibile nel gruppo «Possibili»");

  // REQ-578: menu «Vai»; REQ-579: clic destro sul nome sotto il mouse.
  await open("Shapes.cs");
  await at("Ring", 13);
  await js(`q("#btn-menu").click()`);
  await click("#menubar button", "Vai");
  const keys = await js(`[...document.querySelectorAll("#menu button")].map((b) => b.textContent)`);
  assert(keys.some((k) => k.includes("Classe madre") && k.includes("Ctrl+U")), JSON.stringify(keys));
  assert(keys.some((k) => k.includes("Classi derivate") && k.includes("Ctrl+Alt+B")), JSON.stringify(keys));
  await shot("hierarchy-03-menu-vai");
  await click("#menu button:enabled", "Classe madre");
  await landed("Shapes.cs", 9, "Circle");
  await js(`q("#btn-menu").click()`);
  await click("#menubar button", "Vai");
  await click("#menu button:enabled", "Classi derivate");
  await landed("Shapes.cs", 13, "Ring");
  await mouse(await point("Square", 14), 0, "right");
  await until(`[...document.querySelectorAll("#menu button span")].some((s) => s.textContent === "Classi derivate")`);
  await shot("hierarchy-04-clic-destro");
  await click("#menu button", "Classe madre");
  await table("Tipi da cui eredita Square", 2);
  await key("Escape");
  await closed();
  await mouse(await point("Circle", 9), 0, "right");
  await until(`[...document.querySelectorAll("#menu button span")].some((s) => s.textContent === "Classi derivate")`);
  await click("#menu button", "Classi derivate");
  await landed("Shapes.cs", 13, "Ring");
  console.log("OK menu «Vai» e clic destro");

  // REQ-513: fuori dal codice C# e Razor le voci sono disattivate e Ctrl+U lo dice.
  await open("README.md");
  await js(`q("#btn-menu").click()`);
  await click("#menubar button", "Vai");
  assert(await js(`[...document.querySelectorAll("#menu button")].filter((b) => /Classe madre|Classi derivate/.test(b.textContent)).every((b) => b.disabled)`));
  await key("Escape");
  await js(`q("#editor .cm-content").focus()`);
  await up();
  await status("La navigazione vale solo per il codice C# e Razor");
  console.log("OK voci disattivate e messaggio fuori dal codice");

  // REQ-531: con un solo risultato il salto resta in attesa fino all'attivazione della scheda e al posizionamento. Esc
  // dopo la risposta, nel momento in cui parte una richiesta del salto (`read_doc` per un file da leggere, `file_version`
  // per una scheda già aperta), lo annulla. Le richieste a Rust passano da `fetch`, che qui si osserva.
  const escAt = (command) => js(`(() => {
    const original = window.fetch;
    let answered = false;
    window.fetch = (input, ...rest) => {
      const url = String(input?.url ?? input);
      if (answered && url.endsWith("/${command}")) {
        window.fetch = original;
        window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      }
      const reply = original.call(window, input, ...rest);
      if (url.endsWith("/nav_hierarchy")) reply.then(() => { answered = true; }, () => {});
      return reply;
    };
  })()`);
  const settled = async () => {
    await new Promise((r) => setTimeout(r, 1500));
    assert.equal(await js(`window.fetch.name`), "fetch", "richiesta del salto mai partita: la prova non ha verificato nulla");
  };
  const closeTab = (name) => js(`[...document.querySelectorAll(".ftab")].find((t) => t.querySelector(".name")?.textContent === ${JSON.stringify(name)})?.querySelector(".x")?.click()`);
  const hasTab = (name) => js(`[...document.querySelectorAll(".ftab .name")].some((n) => n.textContent === ${JSON.stringify(name)})`);
  // Cronologia con una posizione «Avanti»: da Kid (riga 30) a Big, poi indietro; la scheda di Big si chiude.
  await open("Kid.cs");
  await at("Kid", 30);
  await up();
  await landed("Big.cs", 2, "Big");
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Kid.cs" && line() === "30"`);
  await closeTab("Big.cs");
  await until(`![...document.querySelectorAll(".ftab .name")].some((n) => n.textContent === "Big.cs")`);
  // Salto annullato da un'altra riga, a più di 20 righe: la scheda non si apre e «Avanti» resta (REQ-575).
  await at("Kid2", 1);
  await escAt("read_doc");
  await up();
  await settled();
  assert.equal(await js(`active()`), "Kid.cs", "salto annullato che apre lo stesso la scheda");
  assert(!(await hasTab("Big.cs")), "scheda aggiunta da un salto annullato");
  await key("ArrowRight", { ctrl: true, alt: true });
  await until(`active() === "Big.cs" && line() === "2"`)
    .catch(async (e) => { throw new Error(`${e.message}\n«Avanti» perso dopo un salto annullato: ${await js(`JSON.stringify([active(), line()])`)}`); });
  // Scheda già aperta con il cursore altrove: il salto annullato durante il controllo del file non sposta il cursore.
  await at("riga", 8);
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Kid.cs"`);
  await at("Kid", 30);
  await escAt("file_version");
  await up();
  await settled();
  assert(!(await js(`active() === "Big.cs" && line() === "2"`)), "salto annullato che sposta il cursore");
  await open("Kid.cs");
  await at("Kid", 30);
  await up();
  await landed("Big.cs", 2, "Big");
  // Dall'anteprima della ricerca: un salto annullato lascia aperta la ricerca.
  await closeTab("Big.cs");
  await open("Kid.cs");
  await key("f", { ctrl: true, shift: true });
  await until(`q("#search").open`);
  await js(`q("#q").value = "class Kid2"; q("#q").dispatchEvent(new Event("input", { bubbles: true }))`);
  await until(`!!q("#hits .hit")`);
  await click("#hits .hit", "class Kid2");
  await until(`q("#preview .cm-content")?.textContent.includes("class Kid2")`);
  for (let stable = false; !stable;) {
    await js(`q("#preview .cm-line").dataset.probe = "1"`);
    await new Promise((r) => setTimeout(r, 250));
    stable = await js(`q("#preview .cm-line")?.dataset.probe === "1"`);
  }
  await mouse(await js(`point("Kid2", 1, "#preview")`));
  await escAt("read_doc");
  await up();
  await settled();
  assert(await js(`q("#search").open`), "ricerca chiusa da un salto annullato");
  assert(!(await hasTab("Big.cs")), "scheda aggiunta da un salto annullato dall'anteprima");
  await up();
  await until(`active() === "Big.cs" && line() === "2" && !q("#search").open`);
  console.log("OK salto annullato: nessuna scheda, cursore fermo, «Avanti» e ricerca conservati");

  // REQ-573: `@inherits` e `@implements` in Razor.
  await open("Base.cs");
  await at("PageBase", 3);
  await down();
  await until(`active() === "Home.razor" && line() === "1"`);
  // REQ-574, REQ-575: il salto ricorda la posizione di partenza.
  await key("ArrowLeft", { ctrl: true, alt: true });
  await until(`active() === "Base.cs" && line() === "3"`);
  await key("ArrowRight", { ctrl: true, alt: true });
  await until(`active() === "Home.razor" && line() === "1"`);
  await at("PageBase", 2);
  await up();
  await status("PageBase eredita solo da tipi fuori dal progetto: ComponentBase");
  await at("IMark", 3);
  await down();
  await until(`active() === "Home.razor" && line() === "1"`);
  await open("Other.razor");
  await at("Home", 1);
  await up();
  await table("Tipi da cui eredita Home", 2);
  assert.deepEqual(await js(`listed()`), ["Base.cs · 3", "Base.cs · 4"]);
  await shot("hierarchy-05-razor");
  await key("Escape");
  await closed();
  console.log("OK @inherits e @implements in Razor, con indietro e avanti");
});

console.log("Schermate: " + out);
