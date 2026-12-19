// Prova dal vivo di `compila`, `avvia` e `output` degli agenti (REQ-399 - REQ-404), dalla riga di comando e dal server
// MCP, verso un Fantino avviato dalla prova con una cartella dei dati temporanea, quindi con un canale separato da
// quello dell'utente. Solo Windows, con il .NET SDK installato, su progetti finti in una cartella temporanea.
// Uso: FANTINO_EXE=<eseguibile> FANTINO_PORT=<porta> node tools/e2e/agents-run.mjs
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-agenti-avvio-")));
const data = join(base, "dati");
const officina = join(base, "Officina");
const magazzino = join(base, "Magazzino");
const archivio = join(base, "Archivio");
const dotnetEnv = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off" };
const sdk = execFileSync("dotnet", ["--version"], { encoding: "utf8", env: dotnetEnv, cwd: base }).trim();
const tfm = `net${sdk.split(".")[0]}.0`;
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
const exeProject = `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>${tfm}</TargetFramework><ImplicitUsings>enable</ImplicitUsings></PropertyGroup>`;
// Console che resta aperta e scrive la variabile chiesta all'utente; dipende dalla libreria.
write(join(officina, "App.Console/App.Console.csproj"), `${exeProject}<ItemGroup><ProjectReference Include="..\\App.Lib\\App.Lib.csproj" /></ItemGroup></Project>\n`);
write(join(officina, "App.Console/Program.cs"), `Console.WriteLine("CHIAVE=" + (Environment.GetEnvironmentVariable("CHIAVE") ?? "(assente)"));\nConsole.WriteLine("pronto");\nThread.Sleep(Timeout.Infinite);\n`);
// Termina da sola con il codice 3.
write(join(officina, "App.Esce/App.Esce.csproj"), `${exeProject}</Project>\n`);
write(join(officina, "App.Esce/Program.cs"), `Console.WriteLine("esco");\nreturn 3;\n`);
// Libreria: con `lento.txt` la compilazione aspetta un minuto, per «Ferma».
write(join(officina, "App.Lib/App.Lib.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>${tfm}</TargetFramework></PropertyGroup>
  <Target Name="Lento" BeforeTargets="Build" Condition="Exists('$(MSBuildProjectDirectory)\\lento.txt')"><Exec Command="ping -n 60 127.0.0.1 &gt; nul" /></Target></Project>\n`);
write(join(officina, "App.Lib/Lib.cs"), "namespace App.Lib;\npublic static class Lib { public static int Uno() => 1; }\n");
write(join(officina, "Officina.slnx"), `<Solution><Project Path="App.Console/App.Console.csproj" /><Project Path="App.Esce/App.Esce.csproj" /><Project Path="App.Lib/App.Lib.csproj" /></Solution>\n`);
// Un file oltre 10 MB chiede una conferma (REQ-104).
write(join(officina, "grande.txt"), "y".repeat(10 * 1024 * 1024 + 10));
write(join(magazzino, "scorte.txt"), "scorte\n");
write(join(archivio, "leggimi.txt"), "archivio\n");
// Mia configurazione con un valore da chiedere a ogni avvio, scelta nel progetto (REQ-350, REQ-351).
const fnv = (text) => { let h = 0xcbf29ce484222325n; for (const b of Buffer.from(text)) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n); return h.toString(16).padStart(16, "0"); };
const solution = join(officina, "Officina.slnx");
write(join(data, "avvio", `${fnv(solution)}.json`), JSON.stringify({ project: solution, selected: "Console con chiave", mine: [{ name: "Console con chiave", project: "App.Console/App.Console.csproj", vars: [{ name: "CHIAVE", value: "", ask: true }] }] }));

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

/** `fantino <args>`: codice, uscite e durata; `process` per interromperlo. */
function start(args, { cwd = officina, dataDir = data } = {}) {
  const started = performance.now();
  const p = spawn(exe(), args, { cwd, env: env(dataDir) });
  let out = "", err = "";
  p.stdout.on("data", (d) => (out += d));
  p.stderr.on("data", (d) => (err += d));
  p.stdin.end();
  const done = new Promise((ok) => p.on("exit", (code) => ok({ code, out: out.trim(), err: err.trim(), ms: Math.round(performance.now() - started) })));
  return { process: p, done };
}
const cli = (args, opts) => start(args, opts).done;
const json = async (args, opts) => { const r = await cli([...args, "--json"], opts); return { ...r, reply: r.out ? JSON.parse(r.out) : null }; };
const alive = (pid) => execFileSync("powershell", ["-NoProfile", "-Command", `[bool](Get-Process -Id ${pid} -ErrorAction SilentlyContinue)`], { encoding: "utf8" }).trim() === "True";

/** Server MCP: una richiesta JSON-RPC per riga, la risposta con lo stesso id. */
function mcpServer() {
  const p = spawn(exe(), ["mcp"], { cwd: officina, env: env() });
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
  const tool = async (name, args = {}) => (await call("tools/call", { name, arguments: args })).result;
  return { call, tool, notify: (method) => p.stdin.write(JSON.stringify({ jsonrpc: "2.0", method }) + "\n"), close: () => p.stdin.end() };
}

// Prima compilazione fuori da Fantino, per il programma aperto fuori da Fantino (REQ-400).
execFileSync("dotnet", ["build", solution, "-nodeReuse:false", "-p:UseSharedCompilation=false"], { env: dotnetEnv, stdio: "ignore" });
let outside;
const mcp = mcpServer();
try {
  await launchApp({ repo: officina, data, recent: [officina, magazzino, archivio], out: base }, async ({ js, until, type, cdp }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(`
      window.qs = (s) => document.querySelector(s);
      window.project = () => qs("#tabs .tab.on .name")?.textContent;
      window.projects = () => [...document.querySelectorAll("#tabs .tab .name")].map((e) => e.textContent);
      window.statuses = []; new MutationObserver(() => statuses.push(qs("#status").textContent)).observe(qs("#status"), { childList: true, subtree: true, characterData: true });
      window.buildLines = async (p) => (await window.__TAURI_INTERNALS__.invoke("build_state", { project: p, line: 0, from: 0 })).lines.lines;
      window.errors = []; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
    `);
    await until(`project() === "Officina"`);
    const wait = async (expr, ms = 60000) => {
      for (const end = performance.now() + ms; performance.now() < end; await sleep(100)) if (await js(expr)) return true;
      throw new Error("attesa scaduta: " + expr);
    };
    // Un secondo progetto aperto diventa quello attivo: i comandi non lo cambiano (REQ-399).
    let r = await cli(["apri", join(magazzino, "scorte.txt")]);
    await until(`project() === "Magazzino"`);

    // REQ-399: compilazione riuscita, chiesta da un agente, senza cambiare il progetto attivo.
    r = await json(["compila"]);
    check("REQ-399 `compila` riuscita: esito, durata, errori e avvisi", r.code === 0 && r.reply.ok && r.reply.dati.esito === "riuscita" && r.reply.dati.durata_ms > 0 && /^Compilazione riuscita in \d/.test(r.reply.testo) && r.reply.dati.totale_errori === 0, r.out);
    check("REQ-399 il progetto attivo non cambia", (await js(`project()`)) === "Magazzino" && (await js(`projects().join()`)).includes("Officina"));
    const first = await js(`buildLines(${JSON.stringify(solution)}).then((l) => l[0])`);
    check("REQ-399 nel pannello «chiesta da un agente»", / · \d\d:\d\d:\d\d · chiesta da un agente$/.test(first), first);
    check("REQ-379 la barra di stato dice la compilazione dell'agente", await js(`statuses.includes("Agente: compilazione avviata")`), await js(`statuses.join(" | ")`));

    // REQ-399: errori e avvisi, tutti gli errori e i primi 200 avvisi con il totale.
    write(join(officina, "App.Lib/Errori.cs"), `namespace App.Lib;\npublic static class Errori\n{\n    public static void Avvisi()\n    {\n${Array.from({ length: 205 }, (_, i) => `        int v${i};`).join("\n")}\n    }\n    public static int Rotto() => nonEsiste;\n}\n`);
    r = await json(["compila", officina]);
    const e = r.reply?.dati?.errori?.[0];
    check("REQ-399 `compila` con errori: codice 1 e l'errore con file, riga, colonna, codice e progetto", r.code === 1 && !r.reply.ok && r.reply.dati.esito === "non_riuscita" && e?.file?.endsWith("Errori.cs") && e.riga === 212 && e.colonna > 0 && e.codice === "CS0103" && e.progetto === "App.Lib" && r.reply.testo.includes("error CS0103"), r.out.slice(0, 600));
    check(`REQ-399 al massimo 200 avvisi, con il totale (${r.reply?.dati?.totale_avvisi})`, r.reply?.dati?.avvisi?.length === 200 && r.reply.dati.totale_avvisi === 205 && r.reply.testo.includes("Avvisi (primi 200 di 205):"));
    rmSync(join(officina, "App.Lib/Errori.cs"));

    // REQ-377: progetti recenti ma non aperti, e cartelle fuori da tutti i progetti.
    r = await cli(["compila"], { cwd: archivio });
    check("REQ-377 `compila` su un progetto recente non aperto", r.code === 1 && r.err === "Archivio non è aperto in Fantino", JSON.stringify(r));
    r = await cli(["output", base]);
    check("REQ-377 `output` fuori dai progetti", r.code === 1 && r.err.endsWith("non appartiene a nessun progetto di Fantino: indica un percorso"), JSON.stringify(r));
    r = await cli(["compila"], { dataDir: join(base, "altri-dati") });
    check("REQ-376 `compila` con Fantino chiuso non lo apre (codice 2)", r.code === 2 && r.err === "Fantino non è aperto", JSON.stringify(r));
    r = await cli(["compila"], { cwd: magazzino });
    check("REQ-399 `compila` su un progetto senza .NET", r.code === 1 && r.err === "Il progetto non contiene progetti .NET", JSON.stringify(r));

    // REQ-401: configurazione indicata, app che termina da sola, `output` con lo stato.
    r = await json(["avvia", "--configurazione", "App.Esce"]);
    check("REQ-401 `avvia` risponde quando l'app è partita, con il PID", r.code === 0 && r.reply.dati.pid > 0 && r.reply.testo === `Avviata App.Esce (PID ${r.reply.dati.pid})`, r.out);
    check("REQ-401 senza cambiare il progetto attivo", (await js(`project()`)) === "Magazzino");
    for (let i = 0; i < 100 && (r = await json(["output"])).reply?.dati?.stato !== "terminata"; i++) await sleep(100);
    check("REQ-403 `output`: stato con il codice e ultime righe", r.code === 0 && r.reply.dati.codice === 3 && r.reply.dati.righe.includes("esco") && r.reply.testo.startsWith("App terminata con codice 3"), r.out);
    r = await json(["output", "--righe", "1"]);
    check("REQ-403 `--righe` limita le righe", r.reply?.dati?.righe?.length === 1 && r.reply.dati.prima === true, r.out);
    r = await json(["output", "--compilazione", "--righe", "9000"]);
    check("REQ-403 `--compilazione`: stato e righe del pannello «Compilazione», al massimo 5000", r.code === 0 && r.reply.dati.stato === "riuscita" && r.reply.dati.righe.length > 0 && r.reply.dati.righe.length <= 5000, r.out.slice(0, 300));
    // REQ-371: senza il debugger incluso accanto all'eseguibile, `--debugger` dice il motivo.
    if (!existsSync(join(dirname(exe()), "netcoredbg"))) {
      r = await cli(["avvia", "--configurazione", "App.Esce", "--debugger"]);
      check("REQ-401 `--debugger` senza debugger incluso", r.code === 1 && r.err === "Debugger non trovato: reinstalla Fantino", JSON.stringify(r));
    } else console.log("NOTA debugger incluso presente: `avvia --debugger` non provato senza debugger");
    r = await json(["avvia", "--configurazione", "Nessuna"]);
    check("REQ-401 configurazione inesistente: elenca quelle disponibili", r.code === 1 && r.reply.testo.startsWith("Configurazione «Nessuna» non trovata. Configurazioni disponibili: ") && r.reply.dati.configurazioni.includes("App.Esce") && r.reply.dati.configurazioni.includes("Console con chiave"), r.out);

    // REQ-402: il valore lo scrive l'utente in Fantino; «Annulla» annulla l'avvio.
    let asking = json(["avvia"]);
    await wait(`!!qs("dialog.run-ask[open]")`);
    check("REQ-402 la finestra dei valori compare in Fantino", (await js(`qs("dialog.run-ask .title").textContent`)) === "Valori per Console con chiave");
    r = await cli(["apri", join(officina, "App.Lib", "Lib.cs")]);
    check("REQ-381 mentre l'utente risponde, i comandi che mostrano aspettano", r.code === 1 && r.err === "Fantino sta aspettando una risposta dell'utente", JSON.stringify(r));
    await js(`[...document.querySelectorAll("dialog.run-ask button")].find((b) => b.textContent === "Annulla").click()`);
    r = await asking;
    check("REQ-402 «Annulla»: «Avvio annullato dall'utente»", r.code === 1 && r.reply.testo === "Avvio annullato dall'utente", r.out);
    asking = json(["avvia"]);
    await wait(`!!qs("dialog.run-ask[open]")`);
    await type("segreto");
    for (const t of ["keyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type: t, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, text: t === "keyDown" ? "\r" : undefined });
    r = await asking;
    const app = r.reply?.dati?.pid;
    check("REQ-401 REQ-402 avviata con il valore scritto dall'utente", r.code === 0 && app > 0 && r.reply.dati.configurazione === "Console con chiave", r.out);
    for (let i = 0; i < 100 && !(r = await json(["output"])).reply?.dati?.righe?.includes("pronto"); i++) await sleep(100);
    check("REQ-403 `output` dell'app in corso, con il PID", r.reply?.dati?.stato === "in_corso" && r.reply.dati.pid === app && r.reply.dati.righe.includes("CHIAVE=segreto"), r.out);

    // REQ-400: con l'app aperta `compila` e `avvia` non fanno nulla, senza chiedere e senza fermarla.
    r = await cli(["compila"]);
    check("REQ-400 `compila` con l'app di Fantino aperta", r.code === 1 && r.err === `Console con chiave è aperto (PID ${app}): chiudilo e riprova`, JSON.stringify(r));
    r = await cli(["avvia", "--configurazione", "App.Esce"]);
    check("REQ-400 `avvia` con l'app aperta", r.code === 1 && r.err === `Console con chiave è aperto (PID ${app}): chiudilo e riprova`, JSON.stringify(r));
    check("REQ-400 nessuna conferma e l'app resta aperta", !(await js(`!!qs("dialog.confirm[open]")`)) && alive(app));
    // «Ferma» dell'utente ferma l'app: gli agenti non possono (REQ-378).
    await js(`[...document.querySelectorAll("#tabs .tab .name")].find((n) => n.textContent === "Officina").click()`);
    await until(`project() === "Officina"`);
    await js(`qs("#runbar button[aria-label=Ferma]").click()`);
    for (let i = 0; i < 100 && alive(app); i++) await sleep(100);
    r = await json(["output"]);
    check("REQ-403 dopo «Ferma» lo stato è «fermata»", r.reply?.dati?.stato === "fermata" && !alive(app), r.out);

    // REQ-400: un programma della cartella di output aperto fuori da Fantino.
    outside = spawn(join(officina, "App.Console", "bin", "Debug", tfm, "App.Console.exe"), [], { stdio: "ignore" });
    await sleep(500);
    r = await cli(["compila"]);
    check("REQ-400 programma aperto fuori da Fantino: nome e PID", r.code === 1 && r.err === `App.Console.exe è aperto (PID ${outside.pid}): chiudilo e riprova` && alive(outside.pid), JSON.stringify(r));
    r = await cli(["avvia", "--configurazione", "App.Esce"]);
    check("REQ-400 `avvia` di un'altra app compila solo i suoi progetti", r.code === 0, JSON.stringify(r));
    outside.kill();
    await sleep(500);

    // REQ-381 (lettura scelta): con una conferma aperta `compila` non parte.
    const big = cli(["apri", join(officina, "grande.txt")]);
    await wait(`!!qs("dialog.confirm[open]")`);
    r = await cli(["compila"]);
    check("REQ-381 `compila` con una conferma aperta", r.code === 1 && r.err === "Fantino sta aspettando una risposta dell'utente", JSON.stringify(r));
    await js(`[...document.querySelectorAll("dialog.confirm[open] button")].find((b) => b.textContent === "Annulla").click()`);
    await big;

    // REQ-404: «Ferma» dell'utente risponde «Fermato dall'utente»; se l'agente interrompe, la compilazione continua.
    write(join(officina, "App.Lib/lento.txt"), "");
    let slow = start(["compila"]);
    await wait(`!qs("#buildop").hidden`);
    r = await cli(["compila"]);
    check("REQ-380 un'altra `compila` durante la compilazione risponde subito", r.code === 1 && r.err === "È in corso una compilazione nel progetto Officina", JSON.stringify(r));
    await js(`qs("#runbar button[aria-label=Ferma]").click()`);
    r = await slow.done;
    check("REQ-404 «Ferma» dell'utente: «Fermato dall'utente»", r.code === 1 && r.err === "Fermato dall'utente", JSON.stringify(r));
    await wait(`qs("#buildop").hidden`);
    slow = start(["compila"]);
    await wait(`!qs("#buildop").hidden`);
    slow.process.kill();
    await slow.done;
    await sleep(2000);
    check("REQ-404 l'agente interrompe: la compilazione continua in Fantino", await js(`!qs("#buildop").hidden && !qs("#runbar button[aria-label=Ferma]").disabled`));
    await js(`qs("#runbar button[aria-label=Ferma]").click()`);
    await wait(`qs("#buildop").hidden`);
    rmSync(join(officina, "App.Lib/lento.txt"));

    // REQ-372: gli stessi comandi come strumenti MCP.
    const init = await mcp.call("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "prova", version: "1" } });
    mcp.notify("notifications/initialized");
    const list = await mcp.call("tools/list", {});
    check("REQ-372 MCP: strumenti `compila`, `avvia` e `output`", !!init.result && list.result.tools.map((t) => t.name).join().endsWith("percorso,compila,avvia,output"));
    let t = await mcp.tool("compila", {});
    check("REQ-372 MCP: `compila`", t.isError === false && t.structuredContent?.esito === "riuscita", JSON.stringify(t).slice(0, 300));
    t = await mcp.tool("output", { compilazione: true, righe: 2 });
    check("REQ-372 MCP: `output`", t.isError === false && t.structuredContent?.righe?.length === 2, JSON.stringify(t).slice(0, 300));
    t = await mcp.tool("avvia", { configurazione: "Manca" });
    check("REQ-372 MCP: stesso errore della riga di comando", t.isError === true && t.content[0].text.startsWith("Configurazione «Manca» non trovata"), JSON.stringify(t).slice(0, 300));
    check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  });
} catch (e) {
  failed++;
  console.log("NO   prova interrotta:", e.message);
} finally {
  outside?.kill();
  mcp.close();
}
await sleep(1000);
try { rmSync(base, { recursive: true, force: true }); } catch { /* file ancora in uso dopo la chiusura */ }
console.log(failed ? `${failed} controlli falliti` : "tutti i controlli superati");
process.exit(failed ? 1 : 0);
