// Prova dal vivo della cronologia di righe scelte e di più elementi dell'albero (REQ-425 - REQ-427), su un repository finto.
// Uso: node tools/e2e/selection.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-selezione-"));
const out = process.env.FANTINO_SHOTS ?? base;
const repo = join(base, "Officina");
const git = (...args) => execFileSync("git", ["-C", repo, ...args], { encoding: "utf8" });
const write = (name, text) => { mkdirSync(dirname(join(repo, name)), { recursive: true }); writeFileSync(join(repo, name), text); };
const commit = (message) => { git("add", "-A"); git("commit", "-q", "-m", message); return git("rev-parse", "--short=8", "HEAD").trim(); };
writeFileSync(join(base, "globale.gitconfig"), "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: join(base, "globale.gitconfig"), GIT_CONFIG_NOSYSTEM: "1" });
execFileSync("git", ["init", "-q", repo]);
const rows = Array.from({ length: 200 }, (_, i) => `riga ${i + 1}`);
const save = (name) => write(name, rows.join("\n") + "\n");
save("Vecchio.txt");
write("Banco/uno.txt", "1\n");
write("Cassa/due.txt", "2\n");
write("altro.txt", "x\n");
commit("Nasce tutto");
rows[149] = "riga 150 cambiata";
save("Vecchio.txt");
commit("Cambiata la 150");
git("mv", "Vecchio.txt", "Testo.txt");
commit("Cambiato il nome");
rows[0] = "prima riga";
save("Testo.txt");
commit("Cambiata la prima");
write("Banco/uno.txt", "11\n");
commit("Cambiato il banco");
write("Cassa/due.txt", "22\n");
commit("Cambiata la cassa");
rows[2] = "terza riga";
rows[149] = "riga 150 ancora";
save("Testo.txt");
const last = commit("Cambiate la terza e la 150");
write("nuovo.txt", "nuovo\n");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

await launchApp({ repo, out, data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.row = (n) => [...document.querySelectorAll("#tree .rows > .row")].find((r) => r.querySelector(".label").textContent === n);
    window.picked = () => [...document.querySelectorAll("#tree .row.sel .label")].map((e) => e.textContent).sort().join("|");
    window.press = (n, o = {}) => row(n).querySelector(".label").dispatchEvent(new MouseEvent("click", { bubbles: true, ...o }));
    window.lines = () => [...document.querySelectorAll("#history-list .commit-line:not(.waiting)")].sort((a, b) => a.dataset.at - b.dataset.at);
    window.subjects = () => lines().map((l) => l.querySelector(".subject").textContent).join("|");
    window.label = () => qs("#history-file").hidden ? "" : qs("#history-file span").textContent;
    window.menu = () => [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.firstChild.textContent + (b.disabled ? " (no)" : ""));
    window.pickMenu = (t) => [...document.querySelectorAll("#menu button")].find((b) => b.firstChild.textContent === t).click();
    window.context = (e) => { const b = e.getBoundingClientRect(); e.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: b.left + 40, clientY: b.top + 5 })); };
    window.shownLines = () => { const b = qs("#editor .cm-scroller").getBoundingClientRect(); return [...document.querySelectorAll("#editor .cm-line")].filter((l) => { const r = l.getBoundingClientRect(); return r.top >= b.top && r.bottom <= b.bottom; }).map((l) => l.textContent); };
    window.errors = []; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  const eq = async (name, expr, want) => { const got = await js(expr); check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got)); };
  const open = async (name) => {
    await js(`row(${JSON.stringify(name)}).querySelector(".label").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`qs(".ftab.on .name")?.textContent === ${JSON.stringify(name)} && !!qs("#editor .cm-content").textContent`);
    await js(`qs("#editor .cm-content").focus()`);
  };
  const SELECTION = "Mostra cronologia della selezione";
  await until(`!!row("Testo.txt")`);

  // REQ-425: senza selezione c'è solo la cronologia del file.
  await open("Testo.txt");
  await key("Home", { ctrl: true });
  await js(`context(qs("#editor .cm-line"))`);
  await eq("REQ-425 senza selezione solo «Mostra cronologia»", `menu().slice(4)`, ["Mostra cronologia"]);
  await js(`pickMenu("Mostra cronologia")`);
  await until(`label() === "File: Testo.txt" && lines().length === 5`);
  check("REQ-425 cronologia del file dal testo", true);

  // Due righe nuove in cima, non ancora committate e nemmeno salvate: i numeri cambiano.
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("sopra");
  await key("Enter");
  await key("Home", { ctrl: true });
  await key("ArrowDown", { shift: true });
  await js(`context(qs("#editor .cm-line"))`);
  await eq("REQ-425 voce con una selezione", `menu().slice(4)`, [SELECTION, "Mostra cronologia"]);
  await js(`pickMenu(${JSON.stringify(SELECTION)})`);
  await until(`qs("#status").textContent === "Le righe scelte non sono ancora in nessun commit"`);
  check("REQ-425 righe mai committate", (await js(`label()`)) === "File: Testo.txt");
  check("REQ-425 il file si salva prima", readFileSync(join(repo, "Testo.txt"), "utf8").startsWith("sopra\nprima riga\n"));
  await js(`qs("#editor .cm-content").focus()`);
  await key("End", { ctrl: true });
  // Dalla fine si risale alla riga 151, che nell'ultimo commit è la 150.
  for (let i = 0; i < 51; i++) await key("ArrowUp");
  await key("ArrowDown", { shift: true });
  await js(`context(qs("#editor .cm-line"))`);
  await js(`pickMenu(${JSON.stringify(SELECTION)})`);
  await until(`label() === "Riga 151: Testo.txt" && lines().length === 3`);
  await eq("REQ-425 solo i commit di quella riga, anche con il vecchio nome", `lines().map((l) => l.querySelector(".subject").textContent + (l.querySelector(".was")?.textContent ?? "")).join("|")`,
    "Cambiate la terza e la 150|Cambiata la 150(come Vecchio.txt)|Nasce tutto(come Vecchio.txt)");
  await eq("REQ-425 «Tutti i branch» disattivato", `qs('[data-all="1"]').disabled + "|" + qs('[data-all="1"]').title`, "true|La cronologia di una selezione vale per il branch corrente");
  for (const split of [0, 1]) {
    await js(`document.querySelectorAll("#diffmodes button")[${split}].click(); lines()[0].click()`);
    await until(`qs(".ftab.on .name").textContent === "Testo.txt (${last})"`);
    await sleep(400);
    await eq(`REQ-425 il confronto si apre su quella riga (${split ? "affiancato" : "unificato"})`,
      `[...document.querySelectorAll("#content .cm-line")].some((l) => { const r = l.getBoundingClientRect(), b = qs("#content").getBoundingClientRect(); return l.textContent === "riga 150 ancora" && r.top > b.top && r.bottom < b.bottom; })`, true);
    await shot(`selezione-${split ? "affiancato" : "unificato"}`);
  }
  await js(`document.querySelectorAll("#diffmodes button")[0].click(); qs("#history-find").focus()`);
  await type("nasce");
  await until(`subjects() === "Nasce tutto"`);
  check("REQ-425 ricerca tra i commit della selezione", true);
  await key("Escape");
  await until(`lines().length === 3`);
  // Un commit che sposta le righe: l'elenco si aggiorna e le segue.
  git("commit", "-qam", "Una riga sopra");
  write("Testo.txt", readFileSync(join(repo, "Testo.txt"), "utf8").replace("riga 150 ancora", "riga 150 infine"));
  git("commit", "-qam", "Di nuovo la 150");
  await until(`subjects().startsWith("Di nuovo la 150|Cambiate")`);
  check("REQ-425 dopo altri commit le righe si ritrovano", (await js(`lines().length`)) === 4);
  await js(`qs("#history-file button").click()`);
  await until(`label() === "" && lines().length === 9`);
  check("REQ-425 × torna alla cronologia completa", !(await js(`qs('[data-all="1"]').disabled`)));

  // REQ-426: più righe scelte nell'albero.
  await js(`press("Banco", { ctrlKey: true })`);
  await js(`press("altro.txt"); press("Banco", { ctrlKey: true }); press("Cassa", { ctrlKey: true })`);
  await eq("REQ-426 Ctrl+clic aggiunge, senza aprire le cartelle", `picked() + "|" + !!row("uno.txt")`, "altro.txt|Banco|Cassa|false".split("|").slice(0, 3).sort().join("|") + "|false");
  await js(`press("altro.txt", { ctrlKey: true })`);
  await eq("REQ-426 Ctrl+clic toglie", `picked()`, "Banco|Cassa");
  await js(`context(row("Banco"))`);
  await eq("REQ-427 menu di più elementi", `menu()`, ["Mostra cronologia di 2 elementi"]);
  await shot("selezione-albero");
  await js(`pickMenu("Mostra cronologia di 2 elementi")`);
  await until(`label() === "2 elementi: Banco, Cassa"`);
  await until(`subjects() === "Cambiata la cassa|Cambiato il banco|Nasce tutto"`);
  check("REQ-427 commit che hanno cambiato almeno un elemento", true);
  await eq("REQ-427 suggerimento con un percorso per riga", `qs("#history-file").title`, "2 elementi:\nBanco\nCassa");
  await js(`qs("#tree").focus()`);
  await key("Delete");
  await key("F6");
  await sleep(200);
  check("REQ-426 Canc e F6 senza effetto con più elementi", await js(`!qs("dialog[open]")`));
  await js(`press("altro.txt"); press("nuovo.txt", { shiftKey: true })`);
  await eq("REQ-426 Maiusc+clic sceglie un intervallo", `picked()`, "altro.txt|nuovo.txt");
  await key("ArrowDown", { shift: true });
  await eq("REQ-426 Maiusc+freccia lo allunga", `picked()`, "altro.txt|nuovo.txt|Testo.txt".split("|").sort().join("|"));
  await key("ArrowUp");
  await eq("REQ-426 una freccia torna a una riga", `picked()`, "nuovo.txt");
  await js(`press("Officina", { ctrlKey: true })`);
  await eq("REQ-426 la radice non si aggiunge", `picked()`, "nuovo.txt");
  await js(`press("Officina", { shiftKey: true })`);
  await eq("REQ-426 un intervallo fino alla radice sceglie solo lei", `picked()`, "Officina");
  write("di troppo.txt", "x\n");
  await until(`!!row("di troppo.txt")`);
  await js(`press("di troppo.txt"); press("altro.txt", { ctrlKey: true })`);
  rmSync(join(repo, "di troppo.txt"));
  await until(`!row("di troppo.txt")`);
  await sleep(300);
  await js(`context(row("altro.txt"))`);
  check("REQ-426 un elemento eliminato esce dalla scelta", (await js(`menu()`)).includes("Rinomina..."), await js(`menu().join()`));
  await key("Escape");
  await js(`context(row("altro.txt"))`);
  check("REQ-426 su un elemento non scelto il menu è il suo", (await js(`menu()`)).includes("Rinomina..."));
  await key("Escape");
  await eq("nessun errore nella pagina", `errors`, []);
});
await sleep(300);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
