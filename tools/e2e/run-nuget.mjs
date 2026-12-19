// Prova dal vivo dell'avvio insieme al pannello NuGet (REQ-319, REQ-341, REQ-361, REQ-434, REQ-443): il controllo dei
// feed aspetta che l'app di «Avvia» sia partita, non parte durante le conferme «Ferma e riavvia» e «Ferma e compila», e
// alla chiusura un'app e un'operazione NuGet che non si fermano compaiono insieme nel riquadro del progetto. Solo
// Windows, con il .NET SDK installato; pacchetto di prova servito dal feed finto di `nuget-feed.mjs`.
// Uso: node tools/e2e/run-nuget.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";
import { startFeed } from "./nuget-feed.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-avvia-nuget-")));
const out = process.env.FANTINO_SHOTS ?? base;
const dir = (name) => join(base, name);
// Cartella dei pacchetti e cache separate: tutto arriva dal feed finto.
const vars = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off", NUGET_PACKAGES: dir("pacchetti-globali"), NUGET_HTTP_CACHE_PATH: dir("cache-http") };
const tfm = `net${execFileSync("dotnet", ["--version"], { encoding: "utf8", env: vars, cwd: base }).trim().split(".")[0]}.0`;
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
/** `dotnet` senza bloccare il feed, che risponde da questo stesso processo. */
const dotnet = (args, cwd) => new Promise((ok, ko) => execFile("dotnet", args, { cwd, env: vars }, (e, so) => (e ? ko(new Error(`${e.message}\n${so}`)) : ok())));
let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

const feed = dir("feed");
mkdirSync(feed, { recursive: true });
for (const version of ["1.0.0", "1.1.0"]) {
  const src = dir(`sorgenti/Gamma-${version}`);
  write(join(src, "Gamma.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>${tfm}</TargetFramework><PackageId>Gamma</PackageId><Version>${version}</Version><Authors>prova</Authors></PropertyGroup></Project>\n`);
  await dotnet(["pack", "-o", feed, "-v", "q", "-nologo"], src);
}
const server = await startFeed(feed);
// Tre console che non terminano da sole, con un pacchetto dal feed finto.
const names = ["Primo", "Secondo", "Terzo"];
for (const name of names) {
  write(join(dir(name), "nuget.config"), `<configuration><packageSources><clear /><add key="prova" value="${server.base}/v3/index.json" allowInsecureConnections="true" /></packageSources></configuration>\n`);
  write(join(dir(name), `${name}.csproj`), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>${tfm}</TargetFramework><NuGetAudit>false</NuGetAudit></PropertyGroup><ItemGroup><PackageReference Include="Gamma" Version="1.0.0" /></ItemGroup></Project>\n`);
  write(join(dir(name), "Program.cs"), `System.Console.WriteLine("pronto");\nSystem.Threading.Thread.Sleep(System.Threading.Timeout.Infinite);\n`);
}
// Prima compilazione fuori da Fantino: il pacchetto si scarica una volta sola.
await Promise.all(names.map((n) => dotnet(["build", "-nodeReuse:false", "-p:UseSharedCompilation=false", "-v", "q", "-nologo"], dir(n))));

// `log`: i passaggi nell'ordine in cui avvengono nel progetto attivo: «nuget» e «fine-nuget» per l'operazione NuGet,
// «build» e «fine-build» per la compilazione, «app» e «no-app» per il segno dell'app avviata sulla scheda; due cambiamenti
// nello stesso ridisegno valgono come contemporanei e l'operazione NuGet si annota per ultima. `hang`: le
// richieste «run_stop» e «nuget_run» non rispondono più, come un'app e un'operazione che non si fermano.
const helpers = `
  window.qs = (s) => document.querySelector(s);
  window.names = (s) => [...document.querySelectorAll(s)].map((n) => n.textContent);
  window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));
  window.bar = () => qs("#status").textContent;
  window.bars = []; new MutationObserver(() => bars.push(bar())).observe(qs("#status"), { childList: true, subtree: true, characterData: true });
  window.activeTab = () => qs("#tabs .tab.on .name")?.textContent ?? "";
  window.launchButton = () => qs("#runbar button[aria-label=Avvia]");
  window.compileButton = () => qs("#runbar button[aria-label=Compila]");
  window.confirmTitle = () => qs("dialog.confirm[open] .title")?.textContent ?? "";
  window.alertTitle = () => qs("#alert:not([hidden]) .title")?.textContent ?? "";
  window.alertItems = () => names("#alert:not([hidden]) .items .item");
  window.app = () => !!qs("#tabs .tab.on .app");
  window.log = [];
  const now = () => ({ build: !qs("#buildop").hidden, app: app(), nuget: !qs("#nugetop").hidden });
  let seen = now();
  // Cambiamenti dello stesso ridisegno: prima ciò che finisce, poi compilazione e app, per ultima l'operazione NuGet.
  new MutationObserver(() => {
    const at = now();
    const off = { build: "fine-build", app: "no-app", nuget: "fine-nuget" };
    for (const k of ["build", "app", "nuget"]) if (seen[k] && !at[k]) log.push(off[k]);
    for (const k of ["build", "app", "nuget"]) if (!seen[k] && at[k]) log.push(k);
    seen = at;
  }).observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
  window.hang = false;
  const realFetch = window.fetch;
  window.fetch = (input, init) => hang && /\\/(run_stop|nuget_run)$/.test(String(input)) ? new Promise(() => {}) : realFetch(input, init);
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;
const switchProject = async (js, until, name) => {
  await js(`qs("#btn-project").click()`);
  await until(`!!byText("#projects:popover-open .project .name", ${JSON.stringify(name)})`);
  await js(`byText("#projects .project .name", ${JSON.stringify(name)}).closest(".project").click()`);
  await until(`activeTab() === ${JSON.stringify(name)} && !!qs("#tree .row")`);
};
/** Passaggi del registro da `from` in poi. */
const since = (js, from) => js(`log.slice(${from})`);
/** Nei passaggi `steps` ciascuno di `order` compare, dopo il precedente. Lo stesso ridisegno può togliere il segno
 * dell'app e mostrare la compilazione: «no-app» deve solo comparire prima della fine della compilazione. */
const after = (steps, order) => order.every((s, i) => steps.indexOf(s) >= 0 && (!i || steps.indexOf(s) > steps.indexOf(order[i - 1])));

process.env.NUGET_PACKAGES = vars.NUGET_PACKAGES;
process.env.NUGET_HTTP_CACHE_PATH = vars.NUGET_HTTP_CACHE_PATH;
try {
  await launchApp({ repo: dir("Primo"), out, recent: names.map(dir), data: dir("dati") }, async ({ js, until, cdp, shot }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    const wait = async (expr, ms = 180000, step = 50) => {
      for (const end = performance.now() + ms; performance.now() < end; await sleep(step)) if (await js(expr)) return;
      throw new Error(`attesa scaduta: ${expr}; barra: ${await js("bar()")}; registro: ${await js("log.join()")}`);
    };
    const idle = () => wait(`qs("#nugetop").hidden && qs("#buildop").hidden`);
    const closePanel = () => js(`qs("#nuget").hidden || qs("#strip-nuget").click()`);
    /** Avvia l'app del progetto attivo e aspetta che sia partita. */
    const launched = async () => {
      await wait(`!launchButton().disabled`, 30000);
      await js(`launchButton().click()`);
      await wait(`app()`);
      await idle();
    };

    // REQ-434: NuGet aperto mentre «Avvia» compila. Il controllo dei feed aspetta che l'app sia partita.
    await wait(`activeTab() === "Primo" && !launchButton().disabled`, 30000);
    let mark = await js(`log.length`);
    await js(`launchButton().click()`);
    await wait(`!qs("#buildop").hidden`, 30000, 10);
    await js(`qs("#strip-nuget").click()`);
    await sleep(500);
    check("REQ-434 durante la compilazione di «Avvia» il controllo aspetta", await js(`qs("#nugetop").hidden`));
    await wait(`app()`);
    await wait(`log.slice(${mark}).includes("fine-nuget")`, 120000);
    let steps = await since(js, mark);
    check("REQ-434 il controllo parte solo dopo l'avvio dell'app", steps.indexOf("app") >= 0 && steps.indexOf("nuget") > steps.indexOf("app"), steps.join());
    check("REQ-353 l'app è partita", !(await js(`bars.some((b) => b.includes("non avviata"))`)), await js(`bars.join(" / ")`));
    await shot("avvio-nuget-1");

    // REQ-361, REQ-434: la lettura dei pacchetti finisce con la conferma «Ferma e riavvia» aperta.
    await closePanel();
    await switchProject(js, until, "Secondo");
    await launched();
    mark = await js(`log.length`);
    // Pannello e «Avvia» insieme: la lettura iniziale dei pacchetti finisce mentre la conferma è aperta.
    await js(`qs("#strip-nuget").click(); launchButton().click()`);
    await wait(`confirmTitle() === "Secondo è già avviata"`, 10000, 10);
    await sleep(1500);
    check("REQ-434 con la conferma aperta il controllo non parte", await js(`qs("#nugetop").hidden && !log.slice(${mark}).includes("nuget")`), await js(`log.slice(${mark}).join()`));
    await js(`byText("dialog.confirm[open] button", "Ferma e riavvia").click()`);
    await wait(`log.slice(${mark}).includes("no-app") && app()`, 120000);
    await wait(`log.slice(${mark}).includes("fine-nuget")`, 120000);
    steps = await since(js, mark);
    check("REQ-361 «Ferma e riavvia» ferma, compila e riavvia; il controllo parte dopo", after(steps, ["no-app", "fine-build", "app", "nuget"]) && after(steps, ["build", "fine-build"]), steps.join());
    check("REQ-361 nessun avviso", (await js(`alertTitle()`)) === "", await js(`alertTitle()`));

    // REQ-341, REQ-434: lo stesso con «Ferma e compila».
    await closePanel();
    await switchProject(js, until, "Terzo");
    await launched();
    mark = await js(`log.length`);
    await js(`qs("#strip-nuget").click(); compileButton().click()`);
    await wait(`confirmTitle() === "Terzo è avviata: per compilare va fermata"`, 10000, 10);
    await sleep(1500);
    check("REQ-434 con la conferma «Ferma e compila» aperta il controllo non parte", await js(`qs("#nugetop").hidden && !log.slice(${mark}).includes("nuget")`), await js(`log.slice(${mark}).join()`));
    await js(`byText("dialog.confirm[open] button", "Ferma e compila").click()`);
    await wait(`log.slice(${mark}).includes("fine-nuget")`, 120000);
    steps = await since(js, mark);
    check("REQ-341 «Ferma e compila» ferma e compila; il controllo parte dopo la compilazione", after(steps, ["no-app", "fine-build", "nuget"]) && after(steps, ["build", "fine-build"]), steps.join());
    check("REQ-341 compilazione riuscita", await js(`bars.some((b) => b.startsWith("Compilazione riuscita"))`), await js(`bars.join(" / ")`));

    // REQ-319, REQ-359, REQ-443: un'app e un'operazione NuGet che non si fermano, nel progetto attivo e in un altro.
    await switchProject(js, until, "Primo");
    await wait(`app()`, 10000);
    await js(`qs("#nuget").hidden && qs("#strip-nuget").click()`);
    await wait(`!qs("#nuget .tools button[data-act=reload]").disabled`, 30000);
    await js(`hang = true; qs("#nuget .tools button[data-act=reload]").click()`);
    await wait(`!qs("#nugetop").hidden`, 10000);
    await js(`qs("#tabs .tab.on button").click()`);
    await wait(`!!qs("dialog.confirm[open]")`, 5000);
    check("REQ-319 conferma unica con l'app e l'operazione NuGet", (await js(`confirmTitle() + "|" + names("dialog.confirm[open] .item").join("|")`)) === "Operazioni in corso|Nel progetto Primo è avviata Primo|Nel progetto Primo è in corso il controllo dei feed", await js(`confirmTitle() + "|" + names("dialog.confirm[open] .item").join("|")`));
    await js(`byText("dialog.confirm[open] button", "Interrompi e chiudi").click()`);
    await wait(`alertTitle() !== ""`, 15000);
    const stopped = "Chiusura interrotta: alcune compilazioni, app o operazioni NuGet non si sono fermate";
    const own = ["Impossibile fermare Primo: nessuna risposta dopo 6 secondi", "Impossibile interrompere l'operazione NuGet del progetto Primo: non è terminata dopo 5 secondi"];
    let shown = await js(`alertTitle() + "|" + alertItems().join("|")`);
    check("REQ-359 nel progetto attivo tutti i motivi nello stesso riquadro", shown === [stopped, ...own].join("|"), shown);
    check("REQ-319 il progetto resta aperto", (await js(`activeTab()`)) === "Primo");
    await shot("avvio-nuget-2");
    // La chiusura chiesta da un altro progetto: il progetto attivo mostra il riepilogo.
    await switchProject(js, until, "Secondo");
    await js(`byText("#tabs .tab .name", "Primo").closest(".tab").querySelector("button").click()`);
    await wait(`!!qs("dialog.confirm[open]")`, 5000);
    await js(`byText("dialog.confirm[open] button", "Interrompi e chiudi").click()`);
    await wait(`alertTitle() !== ""`, 15000);
    shown = await js(`alertTitle() + "|" + alertItems().join("|")`);
    check("REQ-359 riepilogo nel progetto attivo", shown === [stopped, "Nel progetto Primo: Primo non risponde all'arresto", "Nel progetto Primo: l'operazione NuGet non si è fermata dopo 5 secondi"].join("|"), shown);
    await switchProject(js, until, "Primo");
    shown = await js(`alertTitle() + "|" + alertItems().join("|")`);
    check("REQ-359 il progetto che non si è chiuso ha entrambi i motivi", shown === [stopped, ...own].join("|"), shown);
    check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  });
} finally {
  await server.close();
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite", "- schermate in", out);
process.exit(failed ? 1 : 0);
