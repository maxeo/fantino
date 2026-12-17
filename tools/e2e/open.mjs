// Prova dal vivo della finestra «Apri» (REQ-16, REQ-17) e delle sue scorciatoie (REQ-7, REQ-180), su cartelle finte. Solo Windows.
// Uso: node tools/e2e/open.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-apri-")));
const out = process.env.FANTINO_SHOTS ?? base;
const folder = (...p) => { const d = join(base, ...p); mkdirSync(d, { recursive: true }); return d; };
const file = (text, ...p) => { folder(...p.slice(0, -1)); writeFileSync(join(base, ...p), text); };
// Come fa Git, su Windows la cartella .git è nascosta.
const repo = (...p) => {
  file("ref: refs/heads/main\n", ...p, ".git", "HEAD");
  if (process.platform === "win32") execFileSync("attrib", ["+h", join(base, ...p, ".git")]);
};
const SLN = "Microsoft Visual Studio Solution File, Format Version 12.00\n";
file("uno\n", "Primo", "uno.txt");
file(SLN, "lavoro", "Officina", "Officina.sln");
file("# note\n", "lavoro", "Officina", "leggimi.md");
file("testo\n", "lavoro", "nota 2.txt");
file("testo\n", "lavoro", "nota 10.txt");
folder("lavoro", "banco");
folder("lavoro", "Àncora");
repo("lavoro", "Officina");
folder("lavoro", "Officina", "src", "Dati");
file("a\n", "lavoro", "Officina", "src", "Dati", "a.txt");
repo("raccolta", "uno");
repo("raccolta", "gruppo", "due");
folder("vuota");
for (let i = 0; i < 10_000; i++) (i % 4 ? writeFileSync(join(folder("tanti"), `file ${i}.txt`), "") : folder("tanti", `cartella ${i}`));

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

await launchApp({ repo: join(base, "Primo"), out, data: join(base, "dati") }, async ({ js, until, key, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.opened = () => qs("#open").open;
    window.items = () => [...document.querySelectorAll("#open-list .item")].sort((a, b) => a.dataset.at - b.dataset.at);
    window.item = (n) => items().find((i) => i.querySelector(".name").textContent === n);
    window.names = () => items().map((i) => i.querySelector(".name").textContent).join("|");
    window.sel = () => qs("#open-list .sel .name")?.textContent ?? "";
    window.nodes = () => [...document.querySelectorAll("#open-tree .node")].sort((a, b) => a.dataset.at - b.dataset.at);
    window.shown = () => qs("#open-tree .node.sel .name")?.textContent ?? "";
    window.dbl = (n) => item(n).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    window.asked = () => qs("dialog.confirm[open]");
    window.answer = (t) => [...asked().querySelectorAll("button")].find((b) => b.textContent === t).click();
    window.project = () => qs("#tabs .tab.on .name")?.textContent;
    window.errors = []; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  const eq = async (name, expr, want) => { const got = await js(expr); check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got)); };
  const path = () => js(`qs("#open-path").value`);
  const go = async (dir, wait = dir) => {
    await js(`qs("#open-path").value = ${JSON.stringify(dir)}; qs("#open-path").focus()`);
    await key("Enter");
    await until(`qs("#open-path").value === ${JSON.stringify(wait)} && document.activeElement.id === "open-list"`);
  };
  const open = async () => { await key("o", { ctrl: true }); await until(`opened() && !!qs("#open-path").value && !!qs("#open-tree .node.sel, #open-error:not(:empty)")`); };
  const done = async (name) => { await until(`!opened() && project() === ${JSON.stringify(name)}`); await sleep(300); };
  const lavoro = join(base, "lavoro"), officina = join(lavoro, "Officina");

  // Apertura: la prima volta sulla cartella personale.
  await js(`qs("#btn-project").click()`);
  await until(`!!qs("#projects button")`);
  await eq("REQ-15 un solo «Apri...»", `qs("#projects").querySelector("button").textContent + "|" + [...qs("#projects").children].filter((e) => e.tagName === "BUTTON").length`, "Apri...|1");
  await js(`qs("#projects button").click()`);
  await until(`opened() && !!qs("#open-tree .node.sel")`);
  const home = await js(`qs("#open-path").value`);
  check("REQ-16 la prima volta sulla cartella personale", home === (process.env.USERPROFILE ?? process.env.HOME), "altra cartella");
  check("REQ-16 posti dell'utente e poi i dischi", await js(`(() => { const all = [...document.querySelectorAll("#open-tree .rows > *")].sort((a, b) => parseInt(a.style.top) - parseInt(b.style.top)); const at = all.findIndex((r) => r.className === "gap"); return at > 0 && all.slice(at + 1).every((r) => /\\(.:\\)$|^\\/|\\w/.test(r.textContent)) && all.slice(at + 1).some((r) => r.title.includes("liberi su")); })()`));
  if (process.platform === "win32") check("REQ-16 disco con nome e lettera", await js(`nodes().some((n) => /^.+ \\(C:\\)$/.test(n.textContent))`));

  // Percorso, ordine, icone.
  await go(lavoro);
  await eq("REQ-16 prima le cartelle e poi i file, in ordine alfabetico", `names()`, "Àncora|banco|Officina|nota 2.txt|nota 10.txt");
  await until(`!!item("Officina").querySelector(".ic.box")`);
  check("REQ-16 cartella con una soluzione segnata, le altre no", await js(`!item("banco").querySelector(".ic.box")`));
  await until(`shown() === "lavoro"`);
  check("REQ-16 l'albero si apre fino alla cartella mostrata", true);
  await shot("apri");
  await js(`dbl("Officina")`);
  await until(`names() === "src|leggimi.md|Officina.sln" && shown() === "Officina"`);
  check("REQ-16 doppio clic mostra la cartella; la soluzione è evidenziata", await js(`item("Officina.sln").classList.contains("solution") && !item("leggimi.md").classList.contains("solution")`));
  await key("Backspace");
  await until(`sel() === "Officina" && shown() === "lavoro"`);
  check("REQ-16 Backspace torna sopra, con la cartella di prima scelta", (await path()) === lavoro);
  await key("ArrowUp", { alt: true });
  await until(`qs("#open-path").value === ${JSON.stringify(base)}`);
  check("REQ-16 Alt+freccia su", (await js(`sel()`)) === "lavoro");
  await key("Enter");
  await until(`qs("#open-path").value === ${JSON.stringify(lavoro)}`);
  for (const k of ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"]) await key(k);
  await eq("REQ-16 le frecce scelgono l'elemento", `sel()`, "banco");
  await js(`qs("#open-up").click()`);
  await until(`qs("#open-path").value === ${JSON.stringify(base)}`);
  check("REQ-16 pulsante «Cartella superiore»", true);

  // Percorsi scritti.
  await go(`"${join(officina, "leggimi.md")}"`, officina);
  await eq("REQ-16 incollando il percorso di un file lo si trova scelto", `sel()`, "leggimi.md");
  const missing = join(base, "manca");
  await js(`qs("#open-path").value = ${JSON.stringify(missing)}; qs("#open-path").focus()`);
  await key("Enter");
  await until(`qs("#open-error").textContent === ${JSON.stringify(`${missing} non esiste`)}`);
  check("REQ-16 percorso che non esiste", (await js(`names()`)) === "src|leggimi.md|Officina.sln");

  // Filtro e nascosti.
  await go(lavoro);
  await js(`qs("#open-filter").focus()`);
  await cdp("Input.insertText", { text: "NOTA" });
  await until(`names() === "nota 2.txt|nota 10.txt"`);
  check("REQ-16 filtro", true);
  await js(`qs("#open-filter").value = "zzz"; qs("#open-filter").dispatchEvent(new Event("input"))`);
  await eq("REQ-16 filtro senza risultati", `qs("#open-list .empty").textContent`, "Nessun elemento trovato");
  await go(join(base, "vuota"));
  await eq("REQ-16 cartella vuota", `qs("#open-list .empty").textContent`, "La cartella è vuota");
  await go(officina);
  check("REQ-16 i nascosti non compaiono", !(await js(`!!item(".git")`)));
  await js(`qs("#open-hidden").click()`);
  check("REQ-16 «Mostra nascosti»", await js(`!!item(".git")`));
  await js(`item(".git").click(); qs("#open-hidden").click()`);
  check("REQ-16 un nascosto scelto sparisce togliendo la casella", !(await js(`!!item(".git") || !!sel()`)));

  // Cartella grande.
  const tanti = join(base, "tanti");
  const ms = await js(`(async () => { const p = qs("#open-path"); p.value = ${JSON.stringify(tanti)}; p.focus(); const t = performance.now(); p.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); while (items()[0]?.querySelector(".name").textContent !== "cartella 0") await new Promise(requestAnimationFrame); return Math.round(performance.now() - t); })()`);
  check(`REQ-16 10.000 elementi in ${ms} ms`, ms < 500);

  // Albero: freccia, clic, tastiera.
  await go(base);
  await until(`shown() === ${JSON.stringify(basename(base))}`);
  await js(`qs("#open-tree .node.sel i").click()`);
  await until(`!nodes().some((n) => n.textContent === "raccolta")`);
  await js(`qs("#open-tree .node.sel i").click()`);
  await until(`nodes().some((n) => n.textContent === "raccolta")`);
  check("REQ-16 la freccia chiude e apre le sottocartelle", true);
  await js(`nodes().find((n) => n.textContent === "raccolta").querySelector(".name").click()`);
  await until(`names() === "gruppo|uno" && shown() === "raccolta"`);
  check("REQ-16 un clic nell'albero mostra la cartella", true);
  await js(`qs("#open-tree").focus()`);
  await key("ArrowUp");
  await key("ArrowUp");
  await key("Enter");
  await until(`qs("#open-path").value === ${JSON.stringify(lavoro)}`);
  check("REQ-16 tastiera nell'albero", true);

  // Esc non cambia nulla.
  await key("Escape");
  await until(`!opened()`);
  check("REQ-16 Esc chiude senza cambiare progetto", (await js(`project()`)) === "Primo");
  await open();
  check("REQ-16 si riapre sull'ultima cartella", (await path()) === lavoro);

  // REQ-17: cartella dentro un repository.
  await go(join(officina, "src"));
  await js(`item("Dati").click(); qs("#open-ok").click()`);
  await until(`!!asked()`);
  await eq("REQ-17 domanda per una cartella dentro un repository", `asked().querySelector(".title").textContent + "|" + document.activeElement.textContent`, "Dati fa parte del repository Git Officina. Aprire tutto il repository?|Apri il repository");
  await shot("apri-repository");
  await key("Escape");
  await until(`!asked()`);
  check("REQ-17 Esc nella domanda non apre nulla", await js(`opened() && project() === "Primo"`));
  await js(`qs("#open-ok").click()`);
  await until(`!!asked()`);
  await js(`answer("Apri solo la cartella")`);
  await done("Dati");
  check("REQ-17 «Apri solo la cartella»", true);
  await open();
  await js(`qs("#open-list").focus(); item("Dati").click(); qs("#open-ok").click()`);
  await until(`!!asked()`);
  // Il tasto simulato non preme i pulsanti: si preme quello già attivo.
  await js(`document.activeElement.click()`);
  await done("Officina");
  check("REQ-17 il repository si apre con la sua soluzione", await js(`qs("[data-view=solution]").classList.contains("on")`));

  // Repository nelle sottocartelle.
  await open();
  await go(join(base, "raccolta"));
  await js(`qs("#open-ok").click()`);
  await until(`!!asked()`);
  await eq("REQ-17 repository nelle sottocartelle", `asked().querySelector(".title").textContent + "|" + [...asked().querySelectorAll(".item")].map((i) => i.textContent).join()`, "In raccolta ci sono 2 repository Git|gruppo/due,uno");
  await shot("apri-repository-dentro");
  await key("ArrowDown");
  await key("Enter");
  await done("uno");
  check("REQ-17 si apre il repository scelto", true);
  await open();
  await go(join(base, "raccolta"));
  await js(`qs("#open-ok").click()`);
  await until(`!!asked()`);
  await js(`answer("Apri la cartella")`);
  await done("raccolta");
  check("REQ-17 «Apri la cartella»", true);

  // Soluzione e altro file.
  await open();
  await go(officina);
  await js(`dbl("Officina.sln")`);
  await done("Officina");
  check("REQ-16 una soluzione si apre senza domande", true);
  await open();
  await go(lavoro);
  await js(`item("nota 2.txt").click()`);
  await key("Enter");
  await done("lavoro");
  await until(`qs(".ftab.on .name")?.textContent === "nota 2.txt"`);
  check("REQ-16 un altro file apre la sua cartella e poi il file", true);

  // Risposte lente: vale l'ultima azione, e una finestra chiusa non apre più nulla.
  await open();
  await go(lavoro);
  await js(`
    window.hold = (match) => {
      const callbacks = window.__TAURI_INTERNALS__.callbacks;
      window.release = null;
      callbacks.set = function (id, fn) {
        return Map.prototype.set.call(this, id, (result) => {
          if (window.release || !match(result)) return fn(result);
          delete callbacks.set;
          window.release = () => fn(result);
        });
      };
    };
    hold((r) => r?.name === "leggimi.md");
    qs("#open-path").value = ${JSON.stringify(join(officina, "leggimi.md"))}; qs("#open-path").focus()`);
  await key("Enter");
  await until(`!!window.release`);
  await until(`(() => { const n = nodes().find((n) => n.textContent === "raccolta"); n?.querySelector(".name").click(); return !!n; })()`);
  await until(`names() === "gruppo|uno"`);
  await js(`release()`);
  await sleep(300);
  await eq("REQ-16 una risposta in ritardo non sostituisce la cartella scelta dopo", `names() + "|" + qs("#open-path").value.endsWith("raccolta")`, "gruppo|uno|true");
  await js(`hold((r) => Array.isArray(r?.below)); qs("#open-ok").click()`);
  await until(`!!window.release`);
  await eq("REQ-16 attesa segnalata", `(async () => { await new Promise((r) => setTimeout(r, 300)); return qs("#open-error").textContent; })()`, "Caricamento...");
  await key("Escape");
  await until(`!opened()`);
  await open();
  await js(`release()`);
  await sleep(300);
  check("REQ-16 la scelta annullata non apre nulla nella finestra dopo", await js(`opened() && !asked() && project() === "lavoro"`));
  await key("Escape");

  await open();
  await js(`hold((r) => r?.name === "leggimi.md"); qs("#open-path").value = ${JSON.stringify(join(officina, "leggimi.md"))}; qs("#open-path").focus()`);
  await key("Enter");
  await until(`!!window.release`);
  await js(`qs("#open-path").value = ""`);
  await cdp("Input.insertText", { text: "altro" });
  await js(`release()`);
  await sleep(300);
  await eq("REQ-16 scrivendo un altro percorso, la risposta al primo non lo cancella", `qs("#open-path").value + "|" + document.activeElement.id`, "altro|open-path");
  await key("Escape");

  // Scorciatoie e menu.
  await key("o", { ctrl: true, shift: true });
  await until(`qs("#projects").matches(":popover-open") && document.activeElement.className === "find"`);
  await eq("REQ-180 Ctrl+Shift+O apre i progetti recenti, senza «Apri...»", `qs("#menubar .on").textContent + "|" + qs("#menubar .on").title + "|" + qs("#projects").textContent.includes("Apri...")`, "Progetti recenti|Ctrl+Shift+O|false");
  await key("Escape");
  await js(`qs("#btn-menu").click()`);
  await eq("REQ-180 «Apri...» nel menu File", `[...qs("#menu button").children].map((c) => c.textContent).join("|") || qs("#menu button").textContent`, "Apri...|Ctrl+O");
  await key("Escape");
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));
});

await sleep(300);
if (dirname(base) !== base) rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
