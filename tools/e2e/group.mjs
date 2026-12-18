// Prova dal vivo della vista Modifiche ad albero (REQ-303, REQ-304, REQ-300). Solo Windows, su repository finti in una
// cartella temporanea.
// Uso: node tools/e2e/group.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-group-"));
const out = process.env.FANTINO_SHOTS ?? base;
const repo = join(base, "Officina");
const other = join(base, "Magazzino");
const data = join(base, "dati");
const write = (dir, rel, text) => { mkdirSync(join(dir, rel, ".."), { recursive: true }); writeFileSync(join(dir, rel), text); };
const git = (dir, ...args) => execFileSync("git", ["-C", dir, "-c", "user.name=Anna Rossi", "-c", "user.email=anna@example.invalid", "-c", "core.autocrlf=false", ...args], { encoding: "utf8" });
const start = (dir, files) => {
  mkdirSync(dir);
  git(dir, "init", "-q", "-b", "main");
  for (const f of files) write(dir, f, "uno\ndue\n");
  git(dir, "add", ".");
  git(dir, "commit", "-qm", "base");
};
start(repo, ["leggimi.md", "src/Web/Pagine/Cassa.cs", "src/Web/Pagine/banco.cs", "src/Web/Pagine/via.cs", "docs/guida.md", "Zeta/z.txt"]);
write(repo, "leggimi.md", "uno\ndue\ntre\n");
write(repo, "src/Web/Pagine/Cassa.cs", "uno\n");
write(repo, "src/Web/Pagine/banco.cs", "uno\ndue\ntre\nquattro\n");
rmSync(join(repo, "src/Web/Pagine/via.cs"));
write(repo, "src/Web/Dati/Ordini.cs", "nuovo\n");
write(repo, "docs/guida.md", "uno\ndue\naltro\n");
write(repo, "alfa.bin", Buffer.from([0, 1, 2, 0]));
start(other, ["lib/uno/Scorte.cs"]);
write(other, "lib/uno/Scorte.cs", "uno\n");
write(other, "lib/due/Altro.cs", "uno\n");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.lines = () => [...document.querySelectorAll("#tree .rows > .change")].sort((a, b) => parseInt(a.style.top) - parseInt(b.style.top));
  window.nameOf = (r) => r.querySelector(".name").textContent;
  window.mark = (r) => { const c = r.querySelector(".check"); return !c ? "" : c.classList.contains("on") ? "[x]" : c.classList.contains("mixed") ? "[-]" : "[ ]"; };
  window.names = () => lines().map((r) => (r.querySelector("i.closed") ? "+" : r.querySelector("i.open") ? "-" : "") + nameOf(r));
  window.row = (n) => lines().find((r) => nameOf(r) === n);
  window.marks = () => lines().filter((r) => !r.matches(".other")).map((r) => mark(r) + nameOf(r));
  window.sel = () => { const r = qs("#tree .change.sel"); return r ? nameOf(r) : ""; };
  window.count = () => qs("#commit-count").textContent;
  window.filter = (t) => { const i = qs("#filter-text"); i.value = t; i.dispatchEvent(new Event("input")); };
  window.menuOf = (n) => { const b = row(n).getBoundingClientRect(); row(n).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: b.left + 60, clientY: b.top + 5 })); return [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.firstChild.textContent).join("|"); };
  window.errors = []; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;
const TREE = ["Officina", "-docs", "guida.md", "-src/Web", "-Dati", "Ordini.cs", "-Pagine", "banco.cs", "Cassa.cs", "via.cs", "alfa.bin", "leggimi.md"];
const run = { repo, out, data, recent: [repo, other] };

await launchApp(run, async ({ js, until, key, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  const eq = async (name, expr, want) => { const got = await js(expr); check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got)); };
  const space = async () => { for (const type of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, key: " ", code: "Space", windowsVirtualKeyCode: 32 }); };
  const mine = `names().slice(0, names().findIndex((n) => n.endsWith("Progetti recenti")))`;
  check("REQ-303 nelle altre viste il pulsante non c'è", await js(`qs("#btn-group").hidden`));
  await js(`qs('[data-view="changes"]').click()`);
  // I progetti recenti si leggono solo con la loro sezione aperta (REQ-169).
  await until(`!!row("Progetti recenti")`);
  await sleep(500);
  await eq("REQ-169 progetti recenti chiusi all'inizio e non letti; senza altre schede «Altri progetti» non c'è", `names().slice(-1).concat(qs("#tree .other") ? "letti" : "")`, ["+Progetti recenti", ""]);
  await js(`row("Progetti recenti").click()`);
  await until(`!!row("Magazzino") && !!row("banco.cs")`);

  await eq("REQ-303 attivo all'inizio: cartelle prima dei file, ordine alfabetico, catene su una riga", mine, TREE);
  check("REQ-303 pulsante evidenziato, con il suggerimento", await js(`qs("#btn-group").classList.contains("on") && !qs("#btn-group").hidden && qs("#btn-group").title === "Raggruppa per cartella"`));
  await eq("REQ-303 numero dei file e somme di una cartella", `[".dir", ".plus", ".minus"].map((s) => row("src/Web").querySelector(s).textContent)`, ["4 file", "+3", "-3"]);
  await eq("REQ-303 un file mostra i suoi numeri, senza la cartella", `[".dir", ".plus", ".minus"].map((s) => row("banco.cs").querySelector(s).textContent)`, ["", "+2", "-0"]);
  check("REQ-303 rientro per livello", await js(`parseInt(row("Dati").style.paddingLeft) > parseInt(row("src/Web").style.paddingLeft) && row("alfa.bin").style.paddingLeft === row("docs").style.paddingLeft`));
  await shot("modifiche-albero");

  // Caselle.
  await js(`row("Cassa.cs").querySelector(".check").click()`);
  await eq("REQ-304 trattino sulle cartelle e sul progetto", `marks().slice(0, 10)`, ["[-]Officina", "[x]docs", "[x]guida.md", "[-]src/Web", "[x]Dati", "[x]Ordini.cs", "[-]Pagine", "[x]banco.cs", "[ ]Cassa.cs", "[x]via.cs"]);
  await js(`row("Pagine").querySelector(".check").click()`);
  await eq("REQ-304 un clic sulla casella con il trattino seleziona tutti", `mark(row("Cassa.cs")) + mark(row("Pagine")) + mark(row("Officina"))`, "[x][x][x]");
  check("REQ-304 la casella non apre e non chiude la cartella", await js(`names().includes("-Pagine")`));
  await js(`row("src/Web").querySelector(".check").click()`);
  await eq("REQ-304 un clic sulla casella piena toglie tutti, a ogni livello", `[mark(row("Dati")), mark(row("Ordini.cs")), mark(row("via.cs")), mark(row("docs")), count()]`, ["[ ]", "[ ]", "[ ]", "[x]", "3 di 7 file"]);

  // Apertura e chiusura.
  await js(`row("Pagine").querySelector(".name").click()`);
  await eq("REQ-304 un clic sul nome chiude la cartella", mine, TREE.filter((n) => !["banco.cs", "Cassa.cs", "via.cs"].includes(n)).map((n) => (n === "-Pagine" ? "+Pagine" : n)));
  await js(`row("docs").querySelector("i").click()`);
  check("REQ-304 un clic sulla freccia chiude la cartella", await js(`names().includes("+docs") && !row("guida.md")`));
  await js(`row("docs").querySelector("i").click()`);
  check("REQ-304 un altro clic la riapre", await js(`names().includes("-docs") && !!row("guida.md")`));

  // Tastiera.
  await js(`qs("#tree").focus(); row("src/Web").querySelector(".name").click()`);
  await eq("REQ-304 cartella scelta e chiusa", `sel() + names().includes("+src/Web")`, "src/Webtrue");
  await key("ArrowRight");
  check("REQ-304 freccia destra apre la cartella chiusa", await js(`sel() === "src/Web" && names().includes("-src/Web")`));
  await key("ArrowRight");
  await eq("REQ-304 freccia destra va al primo elemento di quella aperta", `sel()`, "Dati");
  await key("ArrowRight");
  await eq("REQ-304 e poi al file", `sel()`, "Ordini.cs");
  await key("ArrowLeft");
  await eq("REQ-304 freccia sinistra va alla cartella che contiene il file", `sel()`, "Dati");
  await key("ArrowLeft");
  check("REQ-304 freccia sinistra chiude la cartella aperta", await js(`sel() === "Dati" && names().includes("+Dati")`));
  await key("ArrowLeft");
  await eq("REQ-304 e poi va alla cartella superiore", `sel()`, "src/Web");
  await key("Enter");
  check("REQ-304 Invio chiude la cartella", await js(`names().includes("+src/Web")`));
  await key("Enter");
  check("REQ-304 Invio la riapre, e quelle dentro restano com'erano", await js(`names().includes("-src/Web") && names().includes("+Dati") && names().includes("+Pagine")`));
  await space();
  await eq("REQ-304 Spazio sceglie tutti i file della cartella, anche chiusa dentro", `mark(row("src/Web")) + count()`, "[x]7 di 7 file");

  // Aggiornamento dell'elenco.
  write(repo, "src/Web/Pagine/nuova.cs", "x\n");
  write(repo, "src/Web/Stili/a.css", "x\n");
  write(repo, "src/unico.cs", "x\n");
  await until(`!!row("Stili")`);
  await eq("REQ-304 una cartella chiusa resta chiusa, quella nuova è aperta, la catena si divide", mine, ["Officina", "-docs", "guida.md", "-src", "-Web", "+Dati", "+Pagine", "-Stili", "a.css", "unico.cs", "alfa.bin", "leggimi.md"]);
  await eq("REQ-303 il numero dei file si aggiorna", `row("Pagine").querySelector(".dir").textContent`, "4 file");

  // Filtro.
  await js(`qs("#btn-filter").click(); filter(".cs")`);
  await eq("REQ-304 con il filtro restano le cartelle dei file trovati, tutte aperte", mine, ["Officina", "-src", "-Web", "-Dati", "Ordini.cs", "-Pagine", "banco.cs", "Cassa.cs", "nuova.cs", "via.cs", "-Stili", "a.css", "unico.cs"]);
  await js(`filter("banco")`);
  await js(`row("src/Web/Pagine").querySelector(".check").click()`);
  await js(`filter("")`);
  await js(`qs("#filter-close").click()`);
  await eq("REQ-304 chiuso il filtro le cartelle tornano com'erano", `names().includes("+Pagine") && names().includes("+Dati")`, true);
  await eq("REQ-304 con il filtro la casella agisce solo sui file visibili", `mark(row("Pagine")) + count()`, "[-]9 di 10 file");

  // Espandi e comprimi tutto, altri progetti.
  await js(`qs("#btn-expand").click()`);
  check("REQ-304 «Espandi tutto» apre tutte le cartelle, anche degli altri progetti", await js(`!names().some((n) => n.startsWith("+")) && !!row("Scorte.cs") && !!row("banco.cs")`), JSON.stringify(await js(`names()`)));
  await eq("REQ-303 altri progetti ad albero, senza caselle", `names().slice(names().indexOf("-Magazzino")).concat(row("lib").querySelector(".check") ? "casella" : "")`, ["-Magazzino", "-lib", "-due", "Altro.cs", "-uno", "Scorte.cs", ""]);
  await js(`row("due").querySelector(".name").click()`);
  await key("ArrowLeft"); await key("ArrowLeft"); await key("ArrowLeft");
  await eq("REQ-304 dalle cartelle di un altro progetto si risale alla sua riga", `sel()`, "Magazzino");
  await js(`qs("#btn-collapse").click()`);
  await eq("REQ-304 «Comprimi tutto» chiude tutto", `names()`, ["Officina", "+docs", "+src", "alfa.bin", "leggimi.md", "-Progetti recenti", "+Magazzino"]);
  await js(`row("Magazzino").querySelector(".name").click()`);
  await eq("REQ-304 anche le cartelle del progetto che era aperto", `names().slice(-2)`, ["-Magazzino", "+lib"]);

  // Menu.
  await eq("REQ-304 menu di una cartella", `menuOf("src")`, "Copia percorso|Mostra nella cartella|Mostra cronologia");
  await key("Escape");
  await eq("REQ-304 menu di una cartella di un altro progetto", `menuOf("lib")`, "Copia percorso|Mostra nella cartella");
  await key("Escape");
  await js(`menuOf("docs"); [...document.querySelectorAll("#menu button")].find((b) => b.firstChild.textContent === "Mostra cronologia").click()`);
  await until(`!qs("#history").hidden`);
  await eq("REQ-304 «Mostra cronologia» di una cartella", `qs("#history-file span").textContent`, "Cartella: docs");
  await js(`qs("#strip-history").click()`);

  // Cambio di progetto.
  await js(`row("docs").querySelector("i").click()`);
  await js(`row("Magazzino").querySelector("button").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Magazzino"`);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`row("Magazzino")?.matches(".head") && !!row("Officina")`);
  await eq("REQ-304 le cartelle chiuse valgono anche quando il progetto diventa attivo", `names().slice(0, 2)`, ["Magazzino", "+lib"]);
  await eq("REQ-169 il progetto aperto nell'altra scheda sta in «Altri progetti», sopra i recenti", `names().filter((n) => /rogetti|Officina/.test(n))`, ["-Altri progetti", "+Officina", "-Progetti recenti"]);
  await js(`[...document.querySelectorAll(".tab")].find((t) => t.textContent.includes("Officina")).querySelector("button").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  await js(`[...document.querySelectorAll("dialog.confirm[open] button")].find((b) => b.textContent === "Chiudi").click()`);
  await until(`!names().includes("-Altri progetti") && names().includes("+Officina")`).catch(() => {});
  await eq("REQ-169 chiudendo la scheda il progetto passa tra i recenti", `names().filter((n) => /rogetti|Officina/.test(n))`, ["-Progetti recenti", "+Officina"]);
  await js(`row("Officina").querySelector("button").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Officina"`);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`row("Officina")?.matches(".head") && !!row("docs")`);
  await eq("REQ-304 cambiando progetto le cartelle restano com'erano", `names().slice(0, 4)`, ["Officina", "-docs", "guida.md", "+src"]);

  // Elenco unico.
  await js(`qs("#btn-group").click()`);
  await eq("REQ-303 disattivato, torna l'elenco unico in ordine di percorso, con la cartella", `lines().filter((r) => !r.matches(".head, .other") && !r.querySelector("i")).slice(0, 3).map((r) => nameOf(r) + "|" + r.querySelector(".dir").textContent)`, ["alfa.bin|", "guida.md|docs", "leggimi.md|"]);
  check("REQ-303 pulsante non evidenziato", !(await js(`qs("#btn-group").classList.contains("on")`)));
  await eq("nessun errore nella pagina", `errors`, []);
});

// Due soluzioni nella stessa cartella: i file dell'altra hanno gli stessi percorsi di quelli del progetto attivo.
const twins = join(base, "Gemelli");
start(twins, ["Prima.slnx", "Seconda.slnx", "src/a.cs"]);
for (const f of ["Prima.slnx", "Seconda.slnx"]) write(twins, f, "<Solution />\n");
git(twins, "commit", "-qam", "soluzioni");
write(twins, "src/a.cs", "uno\n");
await launchApp({ ...run, repo: join(twins, "Prima.slnx"), recent: [join(twins, "Prima.slnx"), join(twins, "Seconda.slnx")], data: join(base, "dati-gemelli") }, async ({ js, until, key, cdp }) => {
  await js(HELPERS);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`!!row("Progetti recenti")`);
  await js(`row("Progetti recenti").click()`);
  await until(`!!row("Seconda")`);
  await js(`qs("#tree").focus(); row("Seconda").querySelector(".name").click()`);
  const press = async () => { for (const type of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, key: " ", code: "Space", windowsVirtualKeyCode: 32 }); };
  for (const [step, name] of [["cartella", "src"], ["file", "a.cs"]]) {
    await key("ArrowDown");
    const at = await js(`(() => { const all = lines(); return [all.filter((r) => r.matches(".sel")).length, all.findIndex((r) => r.matches(".sel")) > all.indexOf(row("Seconda")), sel()]; })()`);
    check(`REQ-304 ${step} dell'altra soluzione nella stessa cartella: una sola riga scelta, la sua`, JSON.stringify(at) === JSON.stringify([1, true, name]), JSON.stringify(at));
    await press();
    check(`REQ-206 Spazio sulla ${step} dell'altra soluzione non cambia il commit`, (await js(`count()`)) === "1 di 1 file", await js(`count()`));
  }
  await key("z", { ctrl: true, alt: true });
  await sleep(300);
  check("REQ-223 Ctrl+Alt+Z sul file dell'altra soluzione non propone lo scarto", !(await js(`!!qs("dialog[open]")`)));
});

for (let i = 0; i < 5000; i++) write(repo, `generati/g${i % 50}/f${i}.txt`, "x\n");
await launchApp(run, async ({ js, until }) => {
  await js(HELPERS);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`!!row("guida.md")`);
  check("REQ-303 la scelta resta riaprendo Fantino", await js(`!qs("#btn-group").classList.contains("on") && !row("docs")`));
  await until(`count().includes("5010")`);
  const timed = (code) => js(`(async () => { const t = performance.now(); ${code}; await new Promise((r) => requestAnimationFrame(() => setTimeout(r))); return Math.round(performance.now() - t); })()`);
  const on = await timed(`qs("#btn-group").click()`);
  check(`REQ-300 raggruppati 5.010 file in ${on} ms`, on < 500 && (await js(`!!row("generati")`)));
  const all = await timed(`row("Officina").querySelector(".check").click()`);
  check(`REQ-300 «Seleziona tutti» con le cartelle in ${all} ms`, all < 500 && (await js(`mark(row("generati"))`)) === "[ ]");
  const worst = await js(`(async () => { const l = qs("#tree"); let worst = 0, last = performance.now(); for (let i = 0; i < 200; i++) { l.scrollTop += 90; await new Promise(requestAnimationFrame); const n = performance.now(); worst = Math.max(worst, n - last); last = n; } return Math.round(worst); })()`);
  check(`REQ-300 scorrimento: fotogramma più lungo ${worst} ms`, worst < 60);
});

await sleep(300);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
