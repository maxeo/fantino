// Prova dal vivo i comandi per gli agenti (REQ-372 - REQ-398, REQ-418): riga di comando e server MCP verso un Fantino
// avviato dalla prova, con una cartella dei dati temporanea e quindi un canale separato da quello dell'utente. Solo Windows.
// Uso: FANTINO_EXE=<eseguibile> FANTINO_PORT=<porta> node tools/e2e/agents.mjs
import { execFileSync, spawn } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, rmdirSync, writeFileSync } from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-agenti-")));
const data = join(base, "dati");
const workshop = join(base, "Officina");
const warehouse = join(base, "Magazzino");
const ORDERS = ["namespace Officina;", "", "class Ordini", "{", "    decimal Totale = 0;", "    void Somma() { Totale += 1; }", "}", ""].join("\n");
const files = {
  "Officina/src/Ordini.cs": ORDERS,
  "Officina/src/Righe.cs": "class Righe { }\n",
  "Officina/leggimi.md": "# Officina\nTotale delle righe\n",
  "Magazzino/scorte.txt": "scorte\n",
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(base, p, ".."), { recursive: true });
  writeFileSync(join(base, p), t);
}
writeFileSync(join(workshop, "src", "logo.bin"), Buffer.from([0, 1, 2, 3, 0, 0, 255]));
const git = (...args) => execFileSync("git", ["-c", "user.name=Prova", "-c", "user.email=prova@example.invalid", "-c", "init.defaultBranch=main", "-c", "core.autocrlf=false", ...args], { cwd: workshop, stdio: "pipe" });
git("init", "-q");
git("add", ".");
git("commit", "-qm", "base");
writeFileSync(join(workshop, "src", "Ordini.cs"), ORDERS.replace("Totale = 0", "Totale = 10"));
writeFileSync(join(workshop, "src", "Nuovo.cs"), "class Nuovo { }\n");
// Un file oltre 10 MB chiede una conferma (REQ-104); una junction porta fuori dal progetto.
writeFileSync(join(workshop, "grande.txt"), "y".repeat(10 * 1024 * 1024 + 10));
mkdirSync(join(base, "Segreti"));
writeFileSync(join(base, "Segreti", "chiave.txt"), "segreto\n");
execFileSync("cmd", ["/c", "mklink", "/J", join(workshop, "fuori"), join(base, "Segreti")], { stdio: "ignore" });

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

/** Ambiente dei comandi: sempre la cartella dei dati della prova, mai quella dell'utente. */
function env(dataDir = data) {
  if (!dataDir.startsWith(base)) throw new Error("cartella dei dati fuori dalla prova");
  const e = { FANTINO_UPDATES_URL: "http://127.0.0.1:9/", ...process.env, FANTINO_DATA: dataDir, WEBVIEW2_USER_DATA_FOLDER: join(dataDir, "webview") };
  delete e.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS;
  return e;
}

/** `fantino <args>`: codice, uscite e durata. */
function cli(args, { input, cwd = workshop, dataDir = data } = {}) {
  const started = performance.now();
  const p = spawn(exe(), args, { cwd, env: env(dataDir) });
  let out = "", err = "";
  p.stdout.on("data", (d) => (out += d));
  p.stderr.on("data", (d) => (err += d));
  if (input !== undefined) p.stdin.end(input);
  else p.stdin.end();
  return new Promise((ok) => p.on("exit", (code) => ok({ code, out: out.trim(), err: err.trim(), ms: Math.round(performance.now() - started) })));
}
const json = async (args, opts) => { const r = await cli([...args, "--json"], opts); return { ...r, reply: JSON.parse(r.out) }; };

/** PID del processo che ascolta sul canale della cartella dei dati, letto dalla pipe stessa. */
function serverPid(dataDir) {
  const ps = `Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Pipe { [DllImport("kernel32.dll")] public static extern bool GetNamedPipeServerProcessId(IntPtr h, out uint pid); }'
    $c = [IO.Pipes.NamedPipeClientStream]::new('.', '${pipeOf(dataDir).split("\\").pop()}', [IO.Pipes.PipeDirection]::Out); $c.Connect(3000)
    $server = 0; [void][Pipe]::GetNamedPipeServerProcessId($c.SafePipeHandle.DangerousGetHandle(), [ref]$server); $c.Dispose(); $server`;
  return Number(execFileSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" }).trim());
}

/** Chiude solo il Fantino `pid`, se è ancora quello avviato dopo `since` con l'eseguibile della prova. */
function closeStarted(pid, since) {
  const ps = `$p = Get-Process -Id ${pid} -ErrorAction SilentlyContinue
    if (-not $p -or $p.Path -ne '${exe().replaceAll("'", "''")}' -or $p.StartTime -lt [DateTimeOffset]::FromUnixTimeMilliseconds(${since}).LocalDateTime) { 'diverso'; exit }
    [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { $p.Kill(); 'fermato' } else { 'chiuso' }`;
  return execFileSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" }).trim();
}

/** Server MCP: una richiesta JSON-RPC per riga, la risposta con lo stesso id. */
function mcpServer() {
  const p = spawn(exe(), ["mcp"], { cwd: workshop, env: env() });
  let buffer = "";
  const waiting = new Map();
  p.stdout.on("data", (d) => {
    buffer += d;
    for (let i; (i = buffer.indexOf("\n")) >= 0;) {
      const m = JSON.parse(buffer.slice(0, i));
      buffer = buffer.slice(i + 1);
      waiting.get(m.id)?.(m);
    }
  });
  let id = 0;
  const call = (method, params) => new Promise((ok) => { waiting.set(++id, ok); p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n"); });
  const notify = (method) => p.stdin.write(JSON.stringify({ jsonrpc: "2.0", method }) + "\n");
  const tool = async (name, args = {}) => (await call("tools/call", { name, arguments: args })).result;
  /** Richiesta senza aspettare la risposta; `answered` dice se è arrivata. */
  const answered = new Set();
  const start = (method, params) => { const n = ++id; waiting.set(n, () => answered.add(n)); p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: n, method, params }) + "\n"); return n; };
  const notifyWith = (method, params) => p.stdin.write(JSON.stringify({ jsonrpc: "2.0", method, params }) + "\n");
  return { call, notify, tool, start, notifyWith, answered: (n) => answered.has(n), close: () => p.stdin.end(), process: p };
}

/** Canale della cartella dei dati, come `instance_key`. */
function pipeOf(dataDir) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from((dataDir + "\n" + process.env.USERNAME).toLowerCase())) hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  return `\\\\.\\pipe\\fantino-${hash.toString(16).padStart(16, "0")}`;
}

/** Richiesta scritta a mano sul canale, per le versioni diverse (REQ-375). */
function raw(request) {
  return new Promise((ok, ko) => {
    const s = connect(pipeOf(data));
    const body = Buffer.from(JSON.stringify(request));
    const len = Buffer.alloc(4);
    len.writeUInt32LE(body.length);
    let got = Buffer.alloc(0);
    s.on("data", (d) => {
      got = Buffer.concat([got, d]);
      if (got.length >= 4 && got.length >= 4 + got.readUInt32LE(0)) { s.end(); ok(JSON.parse(got.subarray(4, 4 + got.readUInt32LE(0)))); }
    });
    s.on("error", ko);
    s.write(Buffer.concat([Buffer.from("FANTINO A\n"), len, body]));
  });
}

const mcp = mcpServer();
await launchApp({ repo: workshop, data, recent: [workshop, warehouse], out: base }, async ({ js, until, key, type, click, cdp }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.tab = () => qs("#filetabs .ftab.on .name")?.textContent ?? "";
    window.line = () => Number(qs("#editor .cm-activeLineGutter")?.textContent ?? 0);
    window.project = () => qs("#tabs .tab.on .name")?.textContent;
    window.marked = () => [...document.querySelectorAll("#editor .cm-content > .cm-line")].map((e, i) => e.classList.contains("cm-agent-line") ? i + 1 : 0).filter(Boolean);
    window.errors = []; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  await until(`project() === "Officina"`);

  // Il canale è quello della prova: il Fantino che risponde ha il progetto della prova, e un'altra cartella dei dati non trova nessuno.
  check("canale separato: un nome diverso da quello dell'utente", pipeOf(data) !== pipeOf(join(process.env.LOCALAPPDATA ?? "", "net.maxeo.fantino")));
  let r = await json(["stato"]);
  check("REQ-392 `stato` raggiunge il Fantino della prova", r.code === 0 && r.reply.dati.progetto.percorso === workshop, r.out);
  r = await cli(["stato"], { dataDir: join(base, "altri-dati") });
  check("REQ-376 con un'altra cartella dei dati Fantino non è aperto (codice 2)", r.code === 2 && r.err === "Fantino non è aperto", JSON.stringify(r));

  // REQ-387, REQ-418: apri a riga e colonna; il tempo va dal lancio del comando alla prima volta che si vedono file e riga.
  const started = performance.now();
  const opening = cli(["apri", "src/Ordini.cs:5:5"]);
  while (!(await js(`tab() === "Ordini.cs" && line() === 5`))) if (performance.now() - started > 10000) break; else await sleep(5);
  const seen = Math.round(performance.now() - started);
  r = await opening;
  check("REQ-387 `apri` apre il file alla riga", r.code === 0 && r.out === "Aperto src/Ordini.cs:5", JSON.stringify(r));
  check(`REQ-418 \`apri\` mostra file e riga entro 0,5 s dal lancio (${seen} ms)`, seen < 500);
  check("REQ-379 la barra di stato dice il comando", (await js(`qs("#status").textContent`)) === "Agente: aperto Ordini.cs:5", await js(`qs("#status").textContent`));
  check("REQ-48 REQ-387 l'albero si apre sul file e lo stato attivo è nel testo", await js(`!!document.activeElement.closest(".cm-editor") && [...document.querySelectorAll("#tree .sel")].some((e) => e.textContent.includes("Ordini.cs"))`));
  r = await cli(["apri", "src/Ordini.cs:999"]);
  await until(`line() === 8`);
  check("REQ-387 una riga oltre la fine porta all'ultima", r.code === 0);
  for (const [name, file, want] of [["che non esiste", "src/Manca.cs", "File non trovato"], ["binario", "src/logo.bin", "file binario"], ["fuori dai progetti", join(base, "fuori.txt"), "non appartiene a nessun progetto"], ["oltre una junction", "fuori/chiave.txt", "porta fuori dal progetto"]]) {
    if (name === "fuori dai progetti") writeFileSync(file, "x");
    r = await cli(["apri", file]);
    check(`REQ-387 REQ-377 file ${name}: codice 1 e motivo`, r.code === 1 && r.err.includes(want) && (await js("tab()")) === "Ordini.cs", JSON.stringify(r));
  }
  r = await cli(["apri", "../Magazzino/scorte.txt"]);
  await until(`project() === "Magazzino" && tab() === "scorte.txt"`);
  check("REQ-377 REQ-387 un file di un progetto recente attiva quel progetto", r.code === 0);

  // REQ-388: evidenziazione con la nota, Esc la toglie, una nuova sostituisce la precedente.
  r = await cli(["evidenzia", "src/Ordini.cs", "5-6", "--nota", "Qui si somma il totale"]);
  await until(`project() === "Officina" && document.querySelectorAll(".cm-agent-line").length === 2`);
  check("REQ-388 righe evidenziate e nota «Agente»", r.code === 0 && (await js(`qs(".agent-note .who").textContent + "|" + qs(".agent-note .text").textContent`)) === "Agente|Qui si somma il totale");
  // Una riga nuova sopra sposta l'evidenziazione con le sue righe.
  await key("ArrowUp");
  await key("End");
  await key("Enter");
  await until(`marked().join() === "6,7"`);
  check("REQ-388 l'evidenziazione resta attaccata alle sue righe", true);
  await key("z", { ctrl: true });
  await until(`marked().join() === "5,6"`);
  await key("Escape");
  await until(`!qs(".cm-agent-line") && !qs(".agent-note")`);
  check("REQ-388 Esc nel testo toglie l'evidenziazione", true);
  await cli(["evidenzia", "src/Ordini.cs", "3", "--nota", "Prima"]);
  await cli(["evidenzia", "src/Ordini.cs", "6"]);
  await until(`document.querySelectorAll(".cm-agent-line").length === 1 && !qs(".agent-note")`);
  check("REQ-388 una nuova evidenziazione sostituisce la precedente", (await js(`line()`)) === 6);

  // REQ-389, REQ-390: confronti con l'ultimo commit, con una versione e con una proposta.
  r = await cli(["diff", "src/Ordini.cs"]);
  await until(`tab() === "Ordini.cs (modifiche)"`);
  check("REQ-389 `diff` apre il confronto con l'ultimo commit", r.code === 0);
  r = await cli(["diff", "src/Ordini.cs", "--rif", "HEAD"]);
  await until(`tab() === "Ordini.cs (HEAD)"`);
  check("REQ-389 `diff --rif` apre la scheda «<file> (<rif>)»", r.code === 0);
  r = await cli(["diff", "src/Ordini.cs", "--rif", "nessuno"]);
  check("REQ-389 versione inesistente", r.code === 1 && r.err === "Versione nessuno non trovata", JSON.stringify(r));
  r = await cli(["diff", "src/Nuovo.cs"]);
  check("REQ-389 file non in Git", r.code === 1 && r.err.includes("file non in Git"), JSON.stringify(r));
  const before = readFileSync(join(workshop, "src", "Ordini.cs"), "utf8");
  r = await cli(["diff", "src/Ordini.cs", "--proposta", "-"], { input: before.replace("Somma", "Aggiungi") });
  await until(`tab() === "Ordini.cs (proposta)" && !qs("#proposal").hidden`);
  check("REQ-390 proposta con la barra", r.code === 0 && (await js(`qs("#proposal").textContent`)) === "Modifica proposta da un agente: il file non è stato cambiato");
  // Scrivere e incollare non cambiano nulla, né nel confronto unificato né sui due lati di quello affiancato.
  const sides = `[...document.querySelectorAll("#content .cm-content")].filter((c) => c.offsetParent)`;
  const texts = () => js(`${sides}.map((c) => c.textContent)`);
  const attempt = async () => {
    for (let i = 0; i < (await js(`${sides}.length`)); i++) {
      await js(`${sides}[${i}].focus()`);
      await type("SCRITTO");
      await key("v", { ctrl: true });
    }
  };
  const unified = await texts();
  await attempt();
  await js(`[...document.querySelectorAll("button")].find((b) => b.title.startsWith("Affiancato")).click()`);
  await until(`${sides}.length === 2`);
  const split = await texts();
  await attempt();
  await sleep(1500);
  check("REQ-390 la proposta è in sola lettura e il file non cambia", JSON.stringify(await texts()) === JSON.stringify(split) && !split.join().includes("SCRITTO") && !unified.join().includes("SCRITTO")
    && readFileSync(join(workshop, "src", "Ordini.cs"), "utf8") === before);
  await js(`[...document.querySelectorAll("button")].find((b) => b.title.startsWith("Unificato")).click()`);
  r = await cli(["diff", "src/Futuro.cs", "--proposta", "-"], { input: "class Futuro { }\n" });
  await until(`tab() === "Futuro.cs (proposta)"`);
  check("REQ-390 proposta di un file nuovo", r.code === 0);

  // REQ-391: ricerca senza cambiare l'interfaccia, poi con --mostra.
  r = await json(["cerca", "Totale", "--filtro", "*.cs"]);
  const hits = r.reply.dati?.risultati ?? [];
  check("REQ-391 `cerca` risponde con file, riga, colonna e testo", r.code === 0 && hits.length === 2 && hits[0].file === "src/Ordini.cs" && hits[0].riga === 5 && hits[0].colonna === 13 && !(await js(`qs("#search").open`)), r.out);
  check("REQ-379 la ricerca si vede nella barra di stato", (await js(`qs("#status").textContent`)) === 'Agente: ricerca di "Totale"');
  r = await cli(["cerca", "Totale", "--mostra", "--parola"]);
  await until(`qs("#search").open && qs("#q").value === "Totale" && qs("#word").checked`);
  check("REQ-391 `cerca --mostra` apre la ricerca con testo e opzioni", r.code === 0 && r.out.startsWith("3 risultati"), r.out);
  await key("Escape");
  await until(`!qs("#search").open`);

  // REQ-392, REQ-393: stato e lettura, anche del testo non salvato.
  await cli(["apri", "src/Righe.cs:1:7"]);
  await until(`tab() === "Righe.cs"`);
  r = await json(["stato"]);
  const st = r.reply.dati;
  check("REQ-392 `stato` dice progetto, branch, file, cursore e schede", st.progetto.branch === "main" && st.file.percorso === "src/Righe.cs" && st.cursore.riga === 1 && st.cursore.colonna === 7 && st.schede.length >= 3, r.out);
  r = await cli(["leggi", "src/Ordini.cs", "--da", "3", "--a", "4"]);
  check("REQ-393 `leggi` con --da e --a", r.code === 0 && r.out === "class Ordini\n{" && r.err === "", JSON.stringify(r));
  chmodSync(join(workshop, "src", "Righe.cs"), 0o444);
  try {
    await key("End");
    await type(" // non salvato");
    await sleep(1500);
    r = await cli(["leggi", "src/Righe.cs"]);
    check("REQ-393 `leggi` dà il testo della scheda non salvato, con l'indicazione", r.code === 0 && r.out === "class Righe { } // non salvato" && r.err === "testo non salvato", JSON.stringify(r));
  } finally {
    chmodSync(join(workshop, "src", "Righe.cs"), 0o666);
  }
  r = await cli(["leggi", join(base, "fuori.txt")]);
  check("REQ-393 file fuori dai progetti", r.code === 1 && r.err === "Il file non appartiene a un progetto di Fantino", JSON.stringify(r));

  // REQ-394 - REQ-398: percorso a tappe.
  const tour = { titolo: "Giro degli ordini", tappe: [
    { file: "src/Ordini.cs", riga: 3, fine: 4, nota: "La classe\ncon due righe di nota" },
    { file: "src/Manca.cs", riga: 1, nota: "File che non c'è" },
    { file: "leggimi.md", riga: 2, nota: "Il totale nella guida" },
  ] };
  r = await cli(["percorso", "-"], { input: JSON.stringify({ ...tour, tappe: [tour.tappe[0], { file: "src/Ordini.cs", riga: 0 }] }) });
  check("REQ-394 una tappa non valida: numero e motivo, nulla si mostra", r.code === 1 && r.err === "Tappa 2: le righe partono da 1" && (await js(`qs("#tour").hidden`)), JSON.stringify(r));
  writeFileSync(join(base, "giro.json"), JSON.stringify(tour));
  r = await cli(["percorso", join(base, "giro.json")]);
  await until(`!qs("#tour").hidden && tab() === "Ordini.cs" && document.querySelectorAll(".cm-agent-line").length === 2`);
  check("REQ-395 barra del percorso sulla prima tappa", r.code === 0 && (await js(`qs("#tour .title").textContent + "|" + qs("#tour .count").textContent`)) === "Percorso: Giro degli ordini|Tappa 1 di 3" && (await js(`qs("#tour .note").textContent`)) === tour.tappe[0].nota && !(await js(`qs(".agent-note")`)));
  check("REQ-396 «Indietro» disattivato sulla prima tappa", await js(`[...document.querySelectorAll("#tour button")].find((b) => b.textContent === "Indietro").disabled`));
  await key("ArrowDown", { ctrl: true, alt: true });
  await until(`qs("#tour .count").textContent === "Tappa 2 di 3"`);
  check("REQ-397 tappa con un file che non esiste", (await js(`qs("#tour .missing").textContent`)) === "File non trovato: src/Manca.cs");
  await key("ArrowDown", { ctrl: true, alt: true });
  await until(`qs("#tour .count").textContent === "Tappa 3 di 3" && tab() === "leggimi.md"`);
  check("REQ-396 «Avanti» disattivato sull'ultima tappa", await js(`[...document.querySelectorAll("#tour button")].find((b) => b.textContent === "Avanti").disabled`));
  r = await json(["stato"]);
  check("REQ-392 `stato` dice la tappa corrente", [r.reply.dati.percorso?.titolo, r.reply.dati.percorso?.tappa, r.reply.dati.percorso?.tappe].join() === "Giro degli ordini,3,3" && r.reply.dati.schede.includes("src/Futuro.cs (proposta)"), r.out);
  await click("#tour button", "Elenco");
  await until(`document.querySelectorAll("#menu button").length === 3`);
  check("REQ-396 «Elenco» con numero, file, riga e nota, la corrente segnata", (await js(`qs("#menu button").textContent`)).startsWith("1. src/Ordini.cs:3 - La classe") && (await js(`[...document.querySelectorAll("#menu button")][2].textContent`)).includes("tappa corrente"));
  await js(`qs("#menu button").click()`);
  await until(`qs("#tour .count").textContent === "Tappa 1 di 3"`);
  await cli(["apri", "../Magazzino/scorte.txt"]);
  await until(`project() === "Magazzino" && qs("#tour").hidden`);
  await key("ArrowDown", { ctrl: true, alt: true });
  await cli(["apri", "src/Ordini.cs"]);
  await until(`project() === "Officina" && !qs("#tour").hidden`);
  check("REQ-398 il percorso resta tornando al progetto, sulla stessa tappa", (await js(`qs("#tour .count").textContent`)) === "Tappa 1 di 3");
  await click("#tour button", "×");
  await until(`qs("#tour").hidden`);

  // REQ-396: il file di una tappa si controlla di nuovo quando ci si arriva; se intanto la sua cartella è diventata una
  // junction che porta fuori, la tappa non si apre.
  mkdirSync(join(workshop, "sposta"));
  writeFileSync(join(workshop, "sposta", "chiave.txt"), "dentro\n");
  r = await cli(["percorso", "-"], { input: JSON.stringify({ titolo: "Scambio", tappe: [{ file: "src/Ordini.cs", riga: 1, nota: "a" }, { file: "sposta/chiave.txt", riga: 1, nota: "b" }] }) });
  await until(`!qs("#tour").hidden && qs("#tour .count").textContent === "Tappa 1 di 2"`);
  rmSync(join(workshop, "sposta"), { recursive: true });
  execFileSync("cmd", ["/c", "mklink", "/J", join(workshop, "sposta"), join(base, "Segreti")], { stdio: "ignore" });
  await key("ArrowDown", { ctrl: true, alt: true });
  await until(`qs("#tour .count").textContent === "Tappa 2 di 2" && qs("#status").textContent.includes("porta fuori dal progetto")`);
  check("REQ-396 una tappa diventata una junction esterna non si apre", r.code === 0 && (await js("tab()")) !== "chiave.txt", await js("tab()"));
  await click("#tour button", "×");
  rmdirSync(join(workshop, "sposta"));

  // REQ-380, REQ-381: un `apri` vero aspetta la conferma di un file grande; i comandi visivi arrivati intanto sono
  // rifiutati subito, `stato` risponde, e annullando il primo risponde che il file non è stato aperto.
  const big = cli(["apri", "grande.txt"]);
  await until(`!!qs("dialog.confirm[open]")`);
  const t0 = performance.now();
  r = await cli(["apri", "src/Righe.cs"]);
  const still = await json(["stato"]);
  check("REQ-381 durante una conferma `apri` è rifiutato subito, `stato` risponde", r.code === 1 && r.err === "Fantino sta aspettando una risposta dell'utente" && still.code === 0 && performance.now() - t0 < 3000 && (await js("tab()")) === "Ordini.cs", JSON.stringify(r));
  await click("dialog.confirm[open] button", "Annulla");
  r = await big;
  await sleep(500);
  check("REQ-380 il primo `apri` risponde dopo la conferma, e il comando rifiutato non si esegue dopo", r.code === 1 && r.err.includes("non è stato aperto") && (await js("tab()")) === "Ordini.cs", JSON.stringify(r));

  // REQ-377: un percorso con «..» scritto a mano sul canale non si legge.
  const sneaky = await raw({ versione: "9.0.0", comando: "leggi", argomenti: { file: join(workshop, "src") + "\\..\\..\\Segreti\\chiave.txt" } });
  check("REQ-377 «..» sul canale è rifiutato", !sneaky.ok && sneaky.testo.startsWith("Percorso non valido"), JSON.stringify(sneaky));
  r = await cli(["leggi", "fuori/chiave.txt"]);
  check("REQ-377 `leggi` oltre una junction è rifiutato", r.code === 1 && r.err.endsWith("porta fuori dal progetto"), JSON.stringify(r));

  // REQ-375: un comando o un parametro sconosciuto non si esegue.
  let raw1 = await raw({ versione: "9.0.0", comando: "pubblica", argomenti: {} });
  check("REQ-375 comando sconosciuto: versioni nel messaggio", !raw1.ok && /^Il Fantino aperto \(versione .+\) non è compatibile con questo comando \(versione 9\.0\.0\): chiudilo e riaprilo$/.test(raw1.testo), JSON.stringify(raw1));
  raw1 = await raw({ versione: "9.0.0", comando: "apri", argomenti: { file: join(workshop, "src", "Righe.cs"), futuro: 1 } });
  check("REQ-375 parametro sconosciuto: il comando non si esegue", !raw1.ok && raw1.testo.includes("non è compatibile") && (await js("tab()")) === "Ordini.cs", JSON.stringify(raw1));

  // REQ-372, REQ-384: server MCP con gli stessi comandi.
  const init = await mcp.call("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "prova", version: "1" } });
  mcp.notify("notifications/initialized");
  check("REQ-384 MCP: inizializzazione e versione", init.result?.protocolVersion === "2025-06-18" && init.result.serverInfo.name === "fantino");
  const list = await mcp.call("tools/list", {});
  check("REQ-372 MCP: strumenti con i nomi dei comandi", list.result.tools.map((t) => t.name).join() === "apri,evidenzia,diff,cerca,stato,leggi,percorso,compila,avvia,output");
  let t = await mcp.tool("apri", { file: "src/Righe.cs", riga: 1 });
  await until(`tab() === "Righe.cs"`);
  check("REQ-372 MCP: `apri` con un percorso relativo", t.isError === false && t.content[0].text === "Aperto src/Righe.cs:1", JSON.stringify(t));
  t = await mcp.tool("leggi", { file: "src/Ordini.cs", da: 1, a: 1 });
  check("REQ-372 MCP: `leggi`", t.isError === false && t.content.at(-1).text === "namespace Officina;" && t.structuredContent.righe === 7, JSON.stringify(t));
  t = await mcp.tool("apri", { file: "src/Manca.cs" });
  check("REQ-372 MCP: stesso errore della riga di comando", t.isError === true && t.content[0].text.startsWith("File non trovato"), JSON.stringify(t));
  // Una chiamata lunga (il file grande chiede una conferma) non ferma il server: `ping` risponde; dopo
  // `notifications/cancelled` la chiamata non riceve risposta.
  const longCall = mcp.start("tools/call", { name: "apri", arguments: { file: "grande.txt" } });
  await until(`!!qs("dialog.confirm[open]")`);
  const pinged = performance.now();
  const pong = await mcp.call("ping", {});
  check("REQ-384 MCP: `ping` risponde durante una chiamata lunga", !!pong.result && performance.now() - pinged < 2000);
  mcp.notifyWith("notifications/cancelled", { requestId: longCall, reason: "prova" });
  await sleep(700);
  await click("dialog.confirm[open] button", "Annulla");
  await sleep(1500);
  check("REQ-384 MCP: la chiamata annullata non riceve risposta", !mcp.answered(longCall));

  // REQ-386: «File > Collega un agente...».
  await click("#menubar button", "File");
  await click("#menu button", "Collega un agente...");
  await until(`!!qs("dialog.connect[open]")`);
  const shown = await js(`[...document.querySelectorAll("dialog.connect pre")].map((p) => p.textContent)`);
  check("REQ-386 finestra con il testo, il comando con il percorso di Fantino e la configurazione MCP",
    (await js(`qs("dialog.connect .text").textContent`)) === "Gli agenti possono mostrare, cercare, leggere, compilare e avviare. Non modificano file e non fanno commit."
    && shown[0].endsWith(" mcp") && shown[0].includes("fantino") && JSON.parse(shown[1]).mcpServers.fantino.args[0] === "mcp"
    && (await js(`document.querySelectorAll("dialog.connect .copyable button").length`)) === 2);
  await key("Escape");
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
});

// REQ-376, REQ-385: senza Fantino aperto `stato` non lo apre; `apri` sì, e il server MCP funziona di nuovo senza ripartire.
let r = await cli(["stato"]);
check("REQ-376 senza Fantino `stato` risponde «Fantino non è aperto»", r.code === 2 && r.err === "Fantino non è aperto", JSON.stringify(r));
let t = await mcp.tool("stato");
check("REQ-385 MCP con Fantino chiuso", t.isError === true && t.content[0].text === "Fantino non è aperto", JSON.stringify(t));
// REQ-382: parametri non validi si rifiutano senza aprire Fantino; con --json anche l'errore è JSON.
r = await cli(["evidenzia", "src/Ordini.cs", "5-2", "--json"]);
const local = JSON.parse(r.out || "{}");
check("REQ-382 parametri non validi: codice 2, errore JSON, Fantino resta chiuso", r.code === 2 && local.ok === false && local.irraggiungibile === true && (await cli(["stato"])).code === 2, JSON.stringify(r));
const since = Date.now();
r = await cli(["apri", "src/Ordini.cs:3"]);
check("REQ-376 `apri` apre Fantino e poi il file", r.code === 0, JSON.stringify(r));
t = await mcp.tool("stato");
check("REQ-385 MCP di nuovo con Fantino riaperto", t.isError === false && t.structuredContent.file?.percorso === "src/Ordini.cs", JSON.stringify(t));
mcp.close();
// Si chiude solo il Fantino aperto dal comando: quello che ascolta sul canale della cartella dei dati della prova, con
// l'eseguibile della prova e partito dopo il comando.
const opened = serverPid(data);
const closed = closeStarted(opened, since);
check(`il Fantino aperto dal comando (PID ${opened}) si chiude`, closed === "chiuso", closed);
await sleep(1500);
try { rmdirSync(join(workshop, "fuori")); } catch { /* già tolta */ }
try { rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 }); } catch { console.log(`NOTA: cartella di prova non tolta: ${base}`); }
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche sono riuscite");
process.exit(failed ? 1 : 0);
