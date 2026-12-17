// Prova dal vivo l'avvio, la riga di comando e la finestra unica su progetti finti in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/startup.mjs
import { execFileSync, spawn } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-avvio-"));
const shots = process.env.FANTINO_SHOTS ?? base;
const workshop = join(base, "Officina");
const warehouse = join(base, "Magazzino");
const files = {
  "Officina/Beta.sln": "",
  "Officina/alfa.slnx": `<Solution><Project Path="App/App.csproj" /></Solution>`,
  "Officina/App/App.csproj": "<Project />",
  "Officina/App/Program.cs": "class Program {}\n",
  "Magazzino/a.txt": "primo\n",
  "Magazzino/scorte/Articolo.cs": "class Articolo {}\n",
  "note.txt": "non è un progetto\n",
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(base, p, ".."), { recursive: true });
  writeFileSync(join(base, p), t);
}
writeFileSync(join(warehouse, "grande.txt"), "x".repeat(10 * 1024 * 1024 + 10));

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

/** Lancio successivo: termina da solo se c'è già un Fantino con gli stessi dati. `code` è null se dopo `wait` è ancora aperto. */
function launch(argv, { data, cwd = base, wait = 5000 }) {
  const env = { ...process.env, FANTINO_DATA: data, WEBVIEW2_USER_DATA_FOLDER: join(data, "webview") };
  delete env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS;
  const started = performance.now();
  const p = spawn(exe(), argv, { cwd, env });
  return new Promise((ok) => {
    const timer = setTimeout(() => { p.kill(); ok({ code: null, ms: wait }); }, wait);
    p.on("exit", (code) => { clearTimeout(timer); ok({ code, ms: Math.round(performance.now() - started) }); });
  });
}

const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.active = () => qs(".tab.on .name")?.textContent ?? "";
  window.tabs = () => [...document.querySelectorAll(".tab .name")].map((t) => t.textContent);
  window.win = (cmd) => window.__TAURI_INTERNALS__.invoke("plugin:window|" + cmd, { label: "main" });
  window.errors = [];
  addEventListener("error", (e) => errors.push(String(e.message)));
  addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

// REQ-34, REQ-39: `fantino .` dalla cartella del progetto, poi lanci successivi nella stessa finestra.
const data = join(base, "dati");
await launchApp({ argv: ["."], cwd: warehouse, out: shots, data }, async ({ js, until, key, type, shot, text }) => {
  await js(HELPERS);
  await until(`active() === "Magazzino"`);
  check("REQ-34 la scheda mostra il nome vero della cartella", (await js(`active()`)) === "Magazzino" && (await js(`qs(".tab.on").title`)) === warehouse, await js(`qs(".tab.on").title`));
  const recents = JSON.parse(readFileSync(join(data, "progetti.json"), "utf8"));
  check("REQ-34 i recenti hanno il percorso assoluto", recents[0] === warehouse, JSON.stringify(recents));

  // Stessa chiave di instance_key. Un client che non invia nulla deve essere scollegato.
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from((data + "\n" + process.env.USERNAME).toLowerCase())) {
    hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  }
  const pipe = "fantino-" + hash.toString(16).padStart(16, "0");
  const silent = execFileSync("powershell", ["-NoProfile", "-Command", `
    $ErrorActionPreference = 'Stop'
    $p = [IO.Pipes.NamedPipeClientStream]::new('.', '${pipe}', [IO.Pipes.PipeDirection]::Out)
    $p.Connect(2000)
    Start-Sleep -Milliseconds 2600
    try { $p.WriteByte(1) } catch { 'scollegato' } finally { $p.Dispose() }
  `], { encoding: "utf8", windowsHide: true, timeout: 8000 });
  check("REQ-39 la pipe scollega chi non scrive", silent.trim() === "scollegato");

  // Secondo lancio con un percorso relativo alla sua cartella: termina subito e il primo apre la soluzione (REQ-18).
  let r = await launch(["../Officina"], { data, cwd: warehouse });
  check("REQ-39 il secondo lancio termina subito", r.code === 0 && r.ms < 2000, JSON.stringify(r));
  await until(`active() === "alfa"`);
  check("REQ-18 REQ-39 il progetto si apre in una scheda della stessa finestra", (await js(`tabs().join()`)) === "Magazzino,alfa", await js(`tabs().join()`));

  // Progetto che ha già una scheda: la attiva senza crearne un'altra.
  const lock = join(data, "istanza.lock");
  chmodSync(lock, 0o444);
  try {
    r = await launch([warehouse], { data });
  } finally {
    chmodSync(lock, 0o666);
  }
  await until(`active() === "Magazzino"`);
  check("REQ-39 con lucchetto in sola lettura un progetto già aperto attiva la sua scheda", r.code === 0 && (await js(`tabs().length`)) === 2, JSON.stringify(r));

  // Senza percorso la finestra torna solo in primo piano, anche se ridotta a icona.
  await js(`qs("#win-min").click()`);
  await until(`win("is_minimized")`);
  r = await launch([], { data });
  await until(`win("is_minimized").then((m) => !m)`);
  check("REQ-39 senza percorso la finestra ridotta a icona torna visibile", r.code === 0 && (await js(`active()`)) === "Magazzino" && (await js(`win("is_visible")`)));

  // Con la finestra ridotta a icona il progetto si apre lo stesso.
  await js(`qs("#win-min").click()`);
  await until(`win("is_minimized")`);
  r = await launch([workshop], { data });
  await until(`active() === "alfa"`);
  check("REQ-39 il progetto si apre anche con la finestra ridotta a icona", r.code === 0 && !(await js(`win("is_minimized")`)));

  // Percorso che non esiste: la barra di stato lo dice e il progetto non cambia (REQ-37).
  r = await launch(["manca"], { data });
  await until(`qs("#status").textContent.includes("non esiste")`);
  check("REQ-37 REQ-39 il percorso che non esiste resta nella barra di stato", (await text("#status")) === `Il percorso ${join(base, "manca")} non esiste` && (await js(`active()`)) === "alfa", await text("#status"));

  // Con una conferma aperta la richiesta aspetta: nessun testo perso, nessun controllo saltato.
  await js(`[...document.querySelectorAll(".tab")].find((t) => t.textContent.includes("Magazzino")).click()`);
  await until(`active() === "Magazzino" && !!document.querySelector('#tree .row[data-path="a.txt"]')`);
  await js(`qs('#tree .row[data-path="a.txt"]').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`qs(".ftab.on .name")?.textContent === "a.txt" && qs("#editor .cm-content")?.contentEditable === "true"`);
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("scritto prima della conferma ");
  await js(`qs('#tree .row[data-path="grande.txt"]').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`!!qs("dialog.confirm[open]")`);
  r = await launch([workshop], { data });
  await sleep(1500);
  await shot("avvio-conferma");
  check("REQ-39 con una conferma aperta il progetto aspetta", r.code === 0 && (await js(`active()`)) === "Magazzino" && (await js(`!!qs("dialog.confirm[open]")`)));
  await key("Escape");
  await until(`active() === "alfa"`);
  await sleep(500);
  check("REQ-39 chiusa la conferma si apre il progetto e il testo è salvato", readFileSync(join(warehouse, "a.txt"), "utf8") === "scritto prima della conferma primo\n", readFileSync(join(warehouse, "a.txt"), "utf8"));

  await js(`qs("#btn-menu").click()`);
  await until(`!!qs("#menu:popover-open")`);
  await launch([warehouse], { data });
  await until(`active() === "Magazzino"`);
  check("REQ-39 il menu del progetto precedente si chiude", await js(`!qs(":popover-open")`));
  await until(`qs("#editor .cm-content")?.contentEditable === "true"`);
  await js(`qs("#editor .cm-content").focus()`);
  await type("testo sospeso");
  writeFileSync(join(warehouse, "a.txt"), "testo esterno");
  await until(`qs("#notice").textContent.includes("cambiato")`);
  await js(`qs("#win-close").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  await launch([workshop], { data });
  await sleep(350);
  check("REQ-31 REQ-39 la richiesta aspetta la conferma di uscita", await js(`active() === "Magazzino" && document.body.inert`));
  await key("Escape");
  await until(`active() === "alfa"`);
  await launch([warehouse], { data });
  await until(`active() === "Magazzino" && qs("#editor").textContent.includes("testo sospeso")`);
  check("REQ-39 REQ-99 dopo Annulla restano entrambe le versioni", readFileSync(join(warehouse, "a.txt"), "utf8") === "testo esterno");
  await js(`qs("#btn-search").click()`);
  const many = Array.from({ length: 8 }, (_, i) => join(base, "Città nuova " + i));
  for (const dir of many) mkdirSync(dir);
  await Promise.all(many.map((dir) => launch([dir + "\\"], { data })));
  await until(`tabs().length === 10`);
  check("REQ-39 lanci simultanei, spazi, accenti e barra finale", await js(`!qs("#search").open && new Set(tabs()).size === 10`));

  // Un'altra cartella dei dati è un altro Fantino: non termina.
  r = await launch([workshop], { data: join(base, "altri-dati"), wait: 4000 });
  check("REQ-39 con dati diversi parte un altro Fantino", r.code === null, JSON.stringify(r));
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
});

// REQ-36: nessun percorso e nessun recente.
const empty = join(base, "dati-vuoti");
await launchApp({ argv: [], out: shots, data: empty, recent: [join(base, "cancellato")] }, async ({ js, until, key, shot, text }) => {
  await js(HELPERS);
  await shot("avvio-senza-progetto");
  check("REQ-36 compaiono Apri soluzione e Apri cartella", (await js(`!qs("#welcome").hidden && [...qs("#welcome").children].map((b) => b.textContent).join()`)) === "Apri soluzione...,Apri cartella...");
  check("REQ-36 l'albero è vuoto e non c'è nessuna scheda", (await js(`qs("#tree").children.length + tabs().length`)) === 0);
  check("REQ-36 la barra di stato non mostra percorsi", (await text("#file")) === "" && (await text("#status")) === "", await text("#status"));
  check("REQ-36 i comandi del progetto sono disattivati", await js(`["btn-search", "btn-filter", "btn-all", "btn-expand", "btn-collapse", "btn-locate"].every((id) => qs("#" + id).disabled) && [...document.querySelectorAll("[data-view]")].every((b) => b.disabled)`));
  await key("f", { ctrl: true, shift: true });
  await key("n", { ctrl: true, shift: true });
  await sleep(200);
  check("REQ-36 Ctrl+Shift+F e Ctrl+Shift+N non aprono nulla", await js(`!qs("#search").open && qs("#names").hidden`));
  await js(`qs("#btn-menu").click()`);
  const items = await js(`Object.fromEntries([...document.querySelectorAll("#menu button")].map((b) => [b.firstChild.textContent, b.disabled]))`);
  await js(`[...document.querySelectorAll("#menubar button")].find((b) => b.textContent === "Cerca").click()`);
  const found = await js(`[...document.querySelectorAll("#menu button")].every((b) => b.disabled)`);
  check("REQ-36 nei menu le ricerche e Chiudi progetto sono disattivati", found && items["Chiudi progetto"] && !items["Apri soluzione..."], JSON.stringify(items));
  await key("Escape");
  for (const id of ["strip-project", "strip-changes", "file"]) await js(`qs("#${id}").click()`);
  await js(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "1", code: "Digit1", altKey: true }))`);
  await key("s", { ctrl: true });
  await sleep(300);
  check("REQ-36 striscia, Alt+1 e Ctrl+S non danno errori", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  mkdirSync(join(base, "cancellato"));
  await js(`qs("#btn-project").click()`);
  await until(`!!qs("#projects:popover-open .project")`);
  check("REQ-36 recenti disponibili senza progetto", await js(`!errors.length`));
  rmSync(join(base, "cancellato"), { recursive: true });
  // Un lancio successivo apre un progetto e la finestra esce dallo stato senza progetto.
  const r = await launch([warehouse], { data: empty });
  await until(`active() === "Magazzino"`);
  check("REQ-36 REQ-39 aperto un progetto i pulsanti spariscono e i comandi tornano", r.code === 0 && (await js(`qs("#welcome").hidden && !qs("#btn-search").disabled && !qs("#btn-filter").disabled`)));
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
});

// REQ-37: percorso che non esiste, si apre il recente più nuovo che esiste ancora (REQ-35).
await launchApp({ argv: ["manca"], cwd: base, out: shots, data: join(base, "dati-37"), recent: [join(base, "cancellato"), join(base, "note.txt"), warehouse] }, async ({ js, until, text }) => {
  await js(HELPERS);
  await until(`active() === "Magazzino" && qs("#status").textContent.includes("non esiste")`);
  check("REQ-35 REQ-37 si apre il recente e la barra di stato dice che il percorso non esiste", (await text("#status")) === `Il percorso ${join(base, "manca")} non esiste`, await text("#status"));
});

// REQ-38: file che non è una soluzione, senza recenti: nessun progetto (REQ-36).
await launchApp({ argv: ["note.txt"], cwd: base, out: shots, data: join(base, "dati-38") }, async ({ js, text }) => {
  await js(HELPERS);
  check("REQ-38 il file non è una soluzione né una cartella", (await text("#status")) === `${join(base, "note.txt")} non è una soluzione né una cartella` && (await js(`!qs("#welcome").hidden`)), await text("#status"));
});

// REQ-35: senza percorso si apre il recente più nuovo che esiste; REQ-18 con la cartella che contiene più soluzioni.
await launchApp({ argv: [], out: shots, data: join(base, "dati-35"), recent: [join(base, "cancellato"), workshop, warehouse] }, async ({ js, until }) => {
  await js(HELPERS);
  await until(`active() !== ""`);
  check("REQ-35 REQ-18 si apre il recente più nuovo che esiste, con la prima soluzione", (await js(`active()`)) === "alfa", await js(`active()`));
});

await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
