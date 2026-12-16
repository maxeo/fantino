// Prove di sovrapposizione fra letture, cambi di progetto e chiusure (solo Windows).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pilota, sleep } from "../pilota.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-stato-"));
const repo = join(base, "Primo");
const other = join(base, "Secondo");
const data = join(base, "dati");
const file = join(repo, "A.txt");
const git = (...args) => execFileSync("git", ["-C", repo, ...args]);

async function steps({ js, click, until, key, type, cdp }) {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = s => document.querySelector(s);
    window.tab = name => [...document.querySelectorAll(".tab")].find(t => t.textContent.includes(name));
    window.pick = name => [...document.querySelectorAll("#menu button")].find(b => b.textContent.startsWith(name)).click();
    window.menu = name => { qs("#btn-menu").click(); pick(name); };
    window.active = name => qs(".tab.on .name")?.textContent === name;
    window.row = name => [...document.querySelectorAll("#tree .row")].find(r => r.dataset.path === name);
    window.openRow = name => row(name).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    window.listTop = () => qs("#tree").scrollTop;
    // Si trattiene una sola risposta reale e la si consegna su richiesta.
    window.delay = match => {
      const callbacks = window.__TAURI_INTERNALS__.callbacks;
      window.release = null;
      callbacks.set = function(id, fn) {
        return Map.prototype.set.call(this, id, result => {
          if (window.release || !match(result)) return fn(result);
          delete callbacks.set;
          window.release = () => fn(result);
        });
      };
    };
  `);
  const change = async name => {
    await js(`tab("${name}").click()`);
    await until(`active("${name}")`);
  };
  const cancel = async title => {
    await until(`qs("dialog.confirm[open] .title")?.textContent.includes("${title}")`);
    await key("Escape");
    await until('!qs("dialog.confirm") && !document.body.inert');
  };

  await js('qs("#btn-menu").focus()');
  for (const type of ["rawKeyDown", "keyUp"]) {
    await cdp("Input.dispatchKeyEvent", { type, key: " ", code: "Space", windowsVirtualKeyCode: 32 });
  }
  await until('document.activeElement === qs("#menu button")');
  await key("Escape");
  assert.ok(await js('document.activeElement === qs("#btn-menu")'));
  console.log("OK REQ-180 menu da tastiera ed Esc");
  await click("#btn-project");
  await until('qs("#projects:popover-open .project")');
  await click("#projects .project", "Secondo");
  await until('active("Secondo")');
  await change("Primo");
  await until('row("A.txt")');
  await js('Object.defineProperty(navigator, "clipboard", { value: undefined }); row("A.txt").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); pick("Copia percorso")');
  await until('qs("#status").textContent.includes("Impossibile copiare")');
  console.log("OK REQ-176 segnalazione con appunti non disponibili");
  await click('[data-view="changes"]');
  await until('qs("#tree .change[title$=\'B.bin\']")');
  await js('qs("#tree .change[title$=\'B.bin\']").click()');
  assert.ok(await js('!qs(".ftab") && qs("#status").textContent.includes("file binario")'));
  console.log("OK REQ-165 nessun confronto aperto per il binario");
  await click('[data-view="folders"]');
  await click("#btn-filter");
  await type("interno");
  await until('!!row("src/interno.txt")');
  await click("#tree .row", "Primo");
  await until('document.querySelectorAll("#tree .row").length === 1');
  await click("#btn-collapse");
  await until('document.querySelectorAll("#tree .row").length === 2');
  await click("#filter-close");
  await until('!!row("B.bin")');
  console.log("OK REQ-60 Comprimi tutto riapre la radice con filtro");
  writeFileSync(join(repo, ".gitignore"), "B.bin\n");
  await until('!row("B.bin")');
  writeFileSync(join(repo, ".gitignore"), "");
  await until('!!row("B.bin")');
  console.log("OK REQ-45/52 aggiornamento dopo modifica di .gitignore");
  await js('openRow("A.txt")');
  await until('qs(".ftab.on") && qs("#file").textContent.includes("A.txt")');
  await js('qs("#tree").scrollTop = 1700');
  await until('row("R080.txt")');
  await js('row("R080.txt").click()');
  const top = await js("listTop()");
  await change("Secondo");
  await change("Primo");
  await until('qs("#file").textContent.includes("A.txt")');
  assert.equal(await js("listTop()"), top);
  assert.equal(await js('qs("#tree .sel")?.dataset.path'), "R080.txt");
  console.log("OK REQ-23 selezione e posizione indipendenti dalla scheda attiva");

  await click('[data-view="changes"]');
  await until('qs("#tree .change")');
  await js('qs("#tree").scrollTop = 1700');
  await until('qs("#tree .change[title$=\'R080.txt\']")');
  await js('qs("#tree").focus(); qs("#tree .change[title$=\'R080.txt\']").click()');
  await until('qs("#file").textContent.includes("R080.txt")');
  await until('!!qs("#editor .cm-changedLine")');
  git("add", "R080.txt");
  git("-c", "user.name=Prova", "-c", "user.email=prova@example.invalid", "commit", "-q", "-m", "iniziale");
  await until('!qs("#editor .cm-changedLine") && !qs("#tree .change.sel")');
  await js('qs("#tree .change[title$=\'R081.txt\']").click()');
  await until('qs("#file").textContent.includes("R081.txt")');
  console.log("OK REQ-168 confronto di un file nuovo dopo il commit");
  await click("#btn-filter");
  await type("inesistente");
  await until('qs("#tree .empty")');
  await key("Escape");
  await until('qs("#tree .change.sel") && listTop() === 1700');
  await change("Secondo");
  await js('delay(r => r?.changes?.some(c => c.path === "R081.txt"))');
  await click('[data-view="changes"]');
  await until("!!window.release");
  await click("#btn-expand");
  await js("release()");
  await until('!!qs("#tree .change.added")');
  console.log("OK REQ-58 Espandi tutto mentre si leggono gli altri progetti");
  await change("Primo");
  await until('qs("#tree .change.sel") && listTop() === 1700');
  await click("#strip-changes");
  await click("#strip-changes");
  await until('qs("#tree .change.sel") && listTop() === 1700');
  console.log("OK REQ-23/65/172 Modifiche dopo filtro, cambio progetto e riapertura");

  await click('[data-view="folders"]');
  await js('delay(r => Array.isArray(r) && r.some(e => e?.name === "A.txt")); qs("#btn-all").click()');
  await until("!!window.release");
  await change("Secondo");
  await click('[data-view="folders"]');
  await until('row("B.txt")');
  await js('release()');
  await click("#btn-collapse");
  assert.ok(await js('!!row("B.txt") && !row("A.txt")'));
  const entries = await js(`window.__TAURI_INTERNALS__.invoke("list_dir", { root: ${JSON.stringify(repo)}, path: "" })`);
  assert.ok(entries.some(e => e.name === "A.txt"));
  console.log("OK REQ-23/43 risposta tardiva e lettura con radice esplicita");
  await change("Primo");
  await until('qs("#btn-all.on") && qs("#tree .row")');
  await js('delay(r => Array.isArray(r) && r.some(e => e?.name === "interno.txt")); qs("#btn-expand").click()');
  await until("!!window.release");
  await click('[data-view="changes"]');
  await js("release()");
  await sleep(150);
  assert.ok(await js('!!qs("#tree .change") && !qs("#tree .row")'));
  console.log("OK REQ-61 Espandi tutto interrotto dal cambio di vista");

  await click('[data-view="folders"]');
  await click(".ftab", "A.txt");
  await until('qs("#file").textContent.includes("A.txt")');
  await js('qs("#editor .cm-content").focus()');
  await type("salvato");
  await js('delay(r => r?.kind === "saved"); menu("Chiudi progetto")');
  await until("!!window.release");
  assert.ok(await js('document.body.inert && active("Primo")'));
  await js('tab("Secondo").querySelector("button").click(); release()');
  await until('qs("dialog.confirm[open] .title")?.textContent === "Chiudere il progetto Primo?"');
  await click("dialog.confirm button", "Chiudi");
  await until('active("Secondo") && !document.body.inert');
  assert.equal(await js('document.querySelectorAll(".tab").length'), 1);
  assert.ok(readFileSync(file, "utf8").includes("salvato"));
  console.log("OK REQ-26/27 una sola chiusura durante il salvataggio");
  await click("#btn-project");
  await until('qs("#projects:popover-open .project")');
  await click("#projects .project", "Primo");
  await until('active("Primo") && row("A.txt")');
  await js('openRow("A.txt")');
  await until('qs("#file").textContent.includes("A.txt")');
  await js('qs("#editor .cm-content").focus()');
  await type("mio");
  writeFileSync(file, "esterno");
  await until('qs("#notice").textContent.includes("cambiato")');
  await js('menu("Chiudi progetto"); tab("Secondo").querySelector("button").click()');
  await until('qs("dialog.confirm[open]")');
  await key("f", { ctrl: true, shift: true });
  assert.ok(await js('!qs("#search").open'));
  await cancel("Il progetto Primo");
  assert.equal(await js('document.querySelectorAll(".tab").length'), 2);
  await js('menu("Esci")');
  await cancel("Ci sono file non salvati");
  await js('tab("Secondo").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); pick("Chiudi le altre")');
  await cancel("Il progetto Primo");
  await change("Primo");
  await until('qs("#editor").textContent.includes("mio")');
  assert.equal(readFileSync(file, "utf8"), "esterno");
  console.log("OK REQ-27/31/178/180 chiusure concorrenti, Annulla e testo sospeso");

  rmSync(other, { recursive: true, maxRetries: 10, retryDelay: 200 });
  await js('menu("Chiudi progetto")');
  await until('!!qs("dialog.confirm[open]")');
  await click("dialog.confirm button", "Chiudi senza salvare");
  await until('!document.body.inert && !tab("Secondo")');
  assert.ok(await js('active("Primo") && qs("#editor").textContent.includes("mio")'));
  console.log("OK REQ-26 ultima scheda conservata se il progetto vicino non esiste più");
}

try {
  mkdirSync(join(repo, "src"), { recursive: true });
  mkdirSync(other);
  writeFileSync(join(other, "B.txt"), "altro");
  writeFileSync(file, "inizio");
  writeFileSync(join(repo, "B.bin"), Buffer.from([0, 1, 0]));
  writeFileSync(join(repo, "src", "interno.txt"), "file");
  git("init", "-q");
  for (let i = 0; i < 160; i++) writeFileSync(join(repo, "R" + String(i).padStart(3, "0") + ".txt"), "riga");
  await pilota({ repo, data, recent: [repo, other] }, steps);
  const folder = join(base, "Demo");
  const solution = join(folder, "Demo.slnx");
  mkdirSync(join(folder, "Lib"), { recursive: true });
  writeFileSync(solution, '<Solution><Project Path="Lib/Lib.csproj" /></Solution>');
  writeFileSync(join(folder, "Lib", "Lib.csproj"), "<Project />");
  writeFileSync(join(folder, "Lib", "Uno.cs"), "class Uno {}");
  await pilota({ repo: solution, data: join(base, "dati-soluzione") }, async ({ cdp, click, js, key, type, until }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    const row = path => `document.querySelector("#tree .row[data-path='${path}']")`;
    const sign = path => js(`${row(path)}.querySelector(".ic").className + ${row(path)}.querySelector(".ic").textContent`);
    const project = "Lib/Lib.csproj";
    await js('[...document.querySelectorAll("#tree .row")].find(r => r.textContent.startsWith("C#Lib")).click()');
    await until(`!!${row("Lib/Uno.cs")}`);
    assert.ok(await js(`!${row(project)}`));
    await click("#btn-filter");
    await type("csproj");
    await until('!!document.querySelector("#tree .empty")');
    await click("#btn-all");
    await until(`!!${row(project)}`);
    await click("#filter-close");
    await until(`!!${row(project)} && !!${row("Lib/Uno.cs")}`);
    assert.notEqual(await sign(project), await sign("Lib/Uno.cs"));
    for (const path of ["Lib/Uno.cs", project]) {
      await js(`${row(path)}.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
      await until(`document.querySelector(".ftab.on")?.textContent.includes("${path.slice(4)}")`);
    }
    await click("#btn-all");
    await until(`!${row(project)}`);
    await click(".ftab", "Uno.cs");
    await until(`${row("Lib/Uno.cs")}.classList.contains("sel")`);
    await click(".ftab", "Lib.csproj");
    await until('document.querySelector("#file").textContent.includes("Lib.csproj") && !document.querySelector("#tree .sel")');
    await click('[data-view="folders"]');
    await until(`!!${row(project)}`);
    await click('[data-view="solution"]');
    console.log("OK REQ-183 file di progetto nascosto, con icona propria");
    await js('document.querySelector("#editor .cm-content").focus()');
    await key("F4", { ctrl: true });
    await until('document.querySelectorAll(".ftab").length === 1 && !document.body.inert');
    assert.ok(await js('document.querySelector("#editor").contains(document.activeElement)'));
    console.log("OK REQ-7 dopo Ctrl+F4 il cursore resta nell'editor");
    await click("#btn-all");
    await until('!!document.querySelector("#tree .row[data-path=\'Demo.slnx\']")');
    assert.equal(await js('[...document.querySelectorAll("#tree .label")].filter(l => l.textContent === "Lib").length'), 1);
    console.log("OK REQ-54 progetto senza duplicato in Mostra tutti i file");
  });
  console.log("Tutte le verifiche riuscite");
} finally {
  await sleep(500);
  rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
