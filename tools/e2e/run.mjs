// Prova dal vivo dell'avvio (REQ-318 - REQ-325, REQ-341 - REQ-364, REQ-414): configurazioni automatiche e mie,
// launchSettings.json, valori chiesti a ogni avvio, «Avvia» e «Ferma» con un'app che non si chiude da sola e un suo
// processo figlio, pannello «Avvio», app che termina con un codice, app web con il browser (intercettato), WinForms,
// .NET Framework, scorciatoie, conferme. Solo Windows, con il .NET SDK installato, su progetti finti in una cartella
// temporanea.
// Uso: node tools/e2e/run.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-avvia-")));
const out = process.env.FANTINO_SHOTS ?? base;
mkdirSync(out, { recursive: true });
const env = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off" };
const sdk = execFileSync("dotnet", ["--version"], { encoding: "utf8", env, cwd: base }).trim();
const tfm = `net${sdk.split(".")[0]}.0`;
const port = 51000 + (process.pid % 1000);
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
const officina = join(base, "Officina");
const data = join(base, "dati");
const project = (sdkName, props) => `<Project Sdk="${sdkName}"><PropertyGroup>${props}<ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable></PropertyGroup></Project>\n`;

// Console che non termina da sola: scrive argomenti, cartella, variabili, ingresso e un errore, avvia un processo figlio.
write(join(officina, "Officina.Console/Officina.Console.csproj"), project("Microsoft.NET.Sdk", `<OutputType>Exe</OutputType><TargetFramework>${tfm}</TargetFramework>`));
write(join(officina, "Officina.Console/dati/leggimi.txt"), "cartella di lavoro\n");
write(join(officina, "Officina.Console/Program.cs"), `using System.Diagnostics;
Console.WriteLine("argomenti: " + string.Join("|", args));
Console.WriteLine("cartella: " + Environment.CurrentDirectory);
foreach (var n in new[] { "CHIAVE", "FISSA", "VUOTA", "WEBVIEW2_USER_DATA_FOLDER" }) Console.WriteLine(n + "=" + (Environment.GetEnvironmentVariable(n) ?? "(assente)"));
Console.WriteLine("ingresso: [" + Console.In.ReadToEnd() + "]");
Console.Error.WriteLine("errore di prova");
if (args.Contains("molte") || args.Contains("ordine"))
{
    var inizio = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var w = new StreamWriter(Console.OpenStandardOutput());
    for (var i = 1; i <= (args.Contains("molte") ? 100000 : 30000); i++) w.WriteLine("riga " + i);
    w.Flush();
    var fine = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    Console.WriteLine("scritte in " + (fine - inizio) + " ms, fine: " + fine);
}
var figlio = Process.Start(new ProcessStartInfo("ping", "-n 600 127.0.0.1") { UseShellExecute = false, RedirectStandardOutput = true })!;
Console.WriteLine("figlio: " + figlio.Id);
Console.WriteLine("pronto");
Thread.Sleep(Timeout.Infinite);
`);
// Termina da sola con il codice 3.
write(join(officina, "Officina.Esce/Officina.Esce.csproj"), project("Microsoft.NET.Sdk", `<OutputType>Exe</OutputType><TargetFramework>${tfm}</TargetFramework>`));
write(join(officina, "Officina.Esce/Program.cs"), `Console.WriteLine("esco");\nreturn 3;\n`);
// App web con launchSettings.json: un profilo Project che apre il browser e uno di IIS Express che non compare.
write(join(officina, "Officina.Web/Officina.Web.csproj"), project("Microsoft.NET.Sdk.Web", `<TargetFramework>${tfm}</TargetFramework>`));
write(join(officina, "Officina.Web/Program.cs"), `var app = WebApplication.Create(args);\napp.MapGet("/", () => "ok");\napp.Run();\n`);
const settings = (extra = "") => `{
  // profili di prova
  "profiles": {
    "http": { "commandName": "Project", "launchBrowser": true, "launchUrl": "stato", "applicationUrl": "http://localhost:${port}",
      "environmentVariables": { "ASPNETCORE_ENVIRONMENT": "Development" } },${extra}
    "IIS Express": { "commandName": "IISExpress", "launchBrowser": true },
  }
}
`;
write(join(officina, "Officina.Web/Properties/launchSettings.json"), settings());
// App con finestre (REQ-357) e app .NET Framework avviata direttamente (REQ-364).
write(join(officina, "Officina.Finestra/Officina.Finestra.csproj"), project("Microsoft.NET.Sdk", `<OutputType>WinExe</OutputType><TargetFramework>${tfm}-windows</TargetFramework><UseWindowsForms>true</UseWindowsForms>`));
write(join(officina, "Officina.Finestra/Program.cs"), `using System.Windows.Forms;\nstatic class Programma\n{\n    [STAThread]\n    static void Main() => Application.Run(new Form { Text = "Finestra di prova" });\n}\n`);
write(join(officina, "Officina.Classica/Officina.Classica.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net48</TargetFramework><LangVersion>latest</LangVersion></PropertyGroup></Project>\n`);
write(join(officina, "Officina.Classica/Program.cs"), `static class Programma\n{\n    static void Main() { System.Console.WriteLine("versione: " + System.Environment.Version); System.Threading.Thread.Sleep(System.Threading.Timeout.Infinite); }\n}\n`);
// Una libreria e un progetto di test non sono configurazioni.
write(join(officina, "Officina.Lib/Officina.Lib.csproj"), project("Microsoft.NET.Sdk", `<TargetFramework>${tfm}</TargetFramework>`));
write(join(officina, "Officina.Test/Officina.Test.csproj"), project("Microsoft.NET.Sdk", `<OutputType>Exe</OutputType><TargetFramework>${tfm}</TargetFramework><IsTestProject>true</IsTestProject>`));
write(join(officina, "Officina.Test/Program.cs"), "return 0;\n");
const names = ["Console", "Esce", "Web", "Finestra", "Classica", "Lib", "Test"];
write(join(officina, "Officina.slnx"), `<Solution>${names.map((n) => `<Project Path="Officina.${n}/Officina.${n}.csproj" />`).join("")}</Solution>\n`);
write(join(base, "Note", "leggimi.txt"), "Nessun progetto .NET qui.\n");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const ps = (command) => execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
const alive = (pid) => ps(`[bool](Get-Process -Id ${pid} -ErrorAction SilentlyContinue)`) === "True";

const helpers = `
  window.qs = (s) => document.querySelector(s);
  window.names = (s) => [...document.querySelectorAll(s)].map((n) => n.textContent);
  window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));
  window.bar = () => qs("#status").textContent;
  window.activeTab = () => qs("#tabs .tab.on .name")?.textContent ?? "";
  window.cmOf = (sel) => { const c = qs(sel + " .cm-content"); return c.cmTile?.view ?? c.cmView.view; };
  window.runOut = () => cmOf("#run .output").state.doc.toString();
  window.runLines = () => runOut().split("\\n");
  // App avviata letta dal programma: il pannello può aver già tolto la prima riga, quella con il PID (REQ-330).
  window.runApp = async () => {
    const r = await window.__TAURI_INTERNALS__.invoke("current");
    return (await window.__TAURI_INTERNALS__.invoke("run_state", { project: r.project.path, line: Number.MAX_SAFE_INTEGER })).app;
  };
  window.chosen = () => qs("#run-config .label").textContent;
  window.launchButton = () => qs("#runbar button[aria-label=Avvia]");
  window.stopButton = () => qs("#runbar button[aria-label=Ferma]");
  window.confirmTitle = () => qs("dialog.confirm[open] .title")?.textContent ?? "";
  window.alertTitle = () => qs("#alert:not([hidden]) .title")?.textContent ?? "";
  window.field = (label) => [...document.querySelectorAll(".run-configs .fields > label")].find((l) => l.querySelector(".caption")?.textContent === label)?.querySelector("input, select");
  window.setField = (label, value) => { const f = field(label); f.value = value; f.dispatchEvent(new Event(f.tagName === "SELECT" ? "change" : "input")); };
  window.fieldErrors = () => names(".run-configs .fields .error");
  window.configItem = (name) => [...document.querySelectorAll(".run-configs .list .item")].find((i) => i.textContent === name);
  // Il browser non si apre davvero: la richiesta «open_url» non arriva al programma e si annota l'indirizzo.
  window.opened = [];
  const realFetch = window.fetch;
  window.holdBegin = null;
  window.fetch = (input, init) => String(input).endsWith("/open_url")
    ? (opened.push(JSON.parse(init.body).url), Promise.resolve(new Response("null", { headers: { "Tauri-Response": "ok", "Content-Type": "application/json" } })))
    : String(input).endsWith("/run_begin") && holdBegin ? holdBegin.then(() => realFetch(input, init)) : realFetch(input, init);
  window.contextMenus = 0; addEventListener("contextmenu", () => contextMenus++);
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

/** Tasto funzione, come premuto dall'utente: `modifiers` 1 Alt, 2 Ctrl, 8 Maiusc. */
const fkey = async (cdp, k, vk, modifiers) => {
  for (const type of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, modifiers, key: k, code: k, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk });
};

try {
  // Prima compilazione fuori da Fantino, perché i pacchetti si scaricano una volta sola.
  try {
    execFileSync("dotnet", ["build", join(officina, "Officina.slnx"), "-nodeReuse:false", "-p:UseSharedCompilation=false"], { env, stdio: "ignore" });
  } catch {
    console.log("NOTA la soluzione di prova non compila tutta fuori da Fantino (per esempio senza rete per net48)");
  }

  await launchApp({ repo: officina, out, recent: [officina, join(base, "Note")], data }, async ({ js, until, key, type, cdp, shot }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    const wait = async (expr, ms = 180000, step = 100) => {
      for (const end = performance.now() + ms; performance.now() < end; await sleep(step)) if (await js(expr)) return;
      throw new Error("attesa scaduta: " + expr);
    };
    const shift10 = () => fkey(cdp, "F10", 121, 8);
    const alt10 = () => fkey(cdp, "F10", 121, 9);
    const ctrl = (k, vk) => fkey(cdp, k, vk, 2);
    const pick = async (name) => {
      await js(`qs("#run-config").click()`);
      await until(`!!qs("#run-list:popover-open")`);
      await js(`[...document.querySelectorAll("#run-list button")].find((b) => b.dataset.name === ${JSON.stringify(name)}).click()`);
      await until(`chosen() === ${JSON.stringify(name)}`);
    };
    /** Aspetta che l'app sia partita, o che la compilazione non riesca. */
    const started = async (name) => {
      // Il PID si chiede al programma: con molte righe il pannello toglie la prima prima che la prova la legga.
      await wait(`(async () => bar().startsWith("Compilazione non riuscita") || (!!qs("#tabs .tab .app") && (await runApp())?.config === ${JSON.stringify(name)} && (await runApp()).pid > 0))()`, 120000)
        .catch(async (e) => { throw new Error(`${e.message}; barra: ${await js(`bar()`)}; avvio: ${await js(`runOut().slice(0, 500)`)}`); });
      if ((await js(`bar()`)).startsWith("Compilazione non riuscita")) throw new Error(await js(`bar()`));
      return (await js(`runApp()`)).pid;
    };

    // Barra e menu (REQ-321 - REQ-325), con un file aperto a cui tornare.
    await wait(`activeTab() === "Officina" && chosen() !== "Nessuna configurazione" && !!qs("#tree .row")`, 20000);
    await js(`qs("#btn-expand").click()`);
    await until(`!![...document.querySelectorAll("#tree .row")].find((r) => r.textContent.includes("Program.cs"))`);
    await js(`[...document.querySelectorAll("#tree .row")].find((r) => r.textContent.includes("Program.cs")).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`qs(".ftab.on .name")?.textContent === "Program.cs"`);
    const listed = await js(`(async () => { qs("#run-config").click(); await new Promise((r) => setTimeout(r, 50)); return names("#run-list .section, #run-list button").join("|"); })()`);
    check("REQ-342 una configurazione per progetto eseguibile e per profilo Project, in ordine", listed === "Dai progetti|Officina.Classica|Officina.Console|Officina.Esce|Officina.Finestra|Officina.Web: http|Modifica configurazioni...", listed);
    check("REQ-322 la prima configurazione è scelta e segnata", (await js(`chosen()`)) === "Officina.Classica" && (await js(`qs("#run-list button.on")?.dataset.name`)) === "Officina.Classica");
    await shot("avvio-selettore");
    await key("Escape");
    check("REQ-321 selettore, «Compila», «Avvia», «Avvia con debugger» e «Ferma» nella barra", (await js(`[...qs("#runbar").querySelectorAll("button")].map((b) => b.ariaLabel || b.id).join()`)) === "run-config,Compila,Avvia,Avvia con debugger,Ferma");
    check("REQ-321 suggerimento di «Avvia» con la configurazione", (await js(`launchButton().parentElement.title`)) === "Avvia Officina.Classica (Maiusc+F10)", await js(`launchButton().parentElement.title`));
    await js(`qs("#btn-menu").click()`);
    await js(`byText("#menubar button", "Esegui").click()`);
    const menu = await js(`names("#menu button").join("|")`);
    check("REQ-325 menu «Esegui»", menu === "CompilaCtrl+F9|AvviaMaiusc+F10|Avvia con debuggerMaiusc+F9|FermaCtrl+F2|Avvia...Alt+Maiusc+F10|Avvia con debugger...Alt+Maiusc+F9|Modifica configurazioni...", menu);
    await js(`byText("#menubar button", "Visualizza").click()`);
    check("REQ-325 «Avvio» (Alt+4) in «Visualizza»", (await js(`names("#menu button").join("|")`)).includes("Compilazione|AvvioAlt+4"));
    await key("Escape");
    check("REQ-326 icona «Avvio (Alt+4)» tra «Compilazione» e «Git»", (await js(`[...qs("#strip").children].map((b) => b.id).slice(-3).join()`)) === "strip-build,strip-run,strip-history");

    // REQ-345 - REQ-348: finestra delle configurazioni.
    await js(`qs("#run-config").click()`);
    await until(`!!qs("#run-list:popover-open")`);
    await js(`byText("#run-list button", "Modifica configurazioni").click()`);
    await until(`!!qs("dialog.run-configs[open]")`);
    await js(`configItem("Officina.Web: http").click()`);
    const note = await js(`qs(".run-configs .note")?.textContent`);
    check("REQ-347 configurazione automatica in sola lettura con la nota", note === "Letta da Officina.Web/Properties/launchSettings.json: per cambiarla modifica il file o duplica la configurazione", note);
    check("REQ-347 campi in sola lettura, «Elimina» disattivato", await js(`field("Nome").readOnly && field("Progetto").disabled && qs(".run-configs .del").disabled`));
    const vars = await js(`[...document.querySelectorAll(".run-configs .vars tbody tr")].map((r) => [...r.querySelectorAll("input")].map((i) => i.type === "checkbox" ? i.checked : i.value).join("=")).join(";")`);
    check("REQ-344 variabili del profilo con ASPNETCORE_URLS da applicationUrl", vars === `ASPNETCORE_ENVIRONMENT=Development=false;ASPNETCORE_URLS=http://localhost:${port}=false`, vars);
    check("REQ-346 «Apri il browser» e «Indirizzo»", await js(`qs(".run-configs .check input").checked && field("Indirizzo").value === "stato"`));
    await shot("avvio-configurazioni-automatica");
    await js(`qs(".run-configs .copy").click()`);
    check("REQ-347 «Duplica» crea una copia modificabile", (await js(`field("Nome").value`)) === "Officina.Web: http (copia)" && !(await js(`field("Nome").readOnly`)));
    check("REQ-355 nella copia l'indirizzo relativo diventa assoluto sull'indirizzo del profilo", (await js(`field("Indirizzo").value`)) === `http://localhost:${port}/stato`, await js(`field("Indirizzo").value`));
    // Nuova configurazione per la console, con un valore da chiedere.
    await js(`qs(".run-configs .new").click()`);
    await js(`setField("Nome", "")`);
    check("REQ-348 nome vuoto", (await js(`fieldErrors().join()`)) === "Scrivi un nome" && await js(`qs(".run-configs .ok").disabled`));
    await js(`setField("Nome", "officina.console")`);
    check("REQ-348 nome uguale a un'altra configurazione", (await js(`fieldErrors().join()`)) === "Esiste già la configurazione officina.console");
    await js(`setField("Nome", "Console con chiave")`);
    await js(`setField("Progetto", "Officina.Console/Officina.Console.csproj")`);
    await js(`setField("Argomenti", 'uno "due parole"')`);
    await js(`setField("Cartella di lavoro", "dati")`);
    for (let i = 0; i < 3; i++) await js(`qs(".run-configs .vars .add").click()`);
    const row = (i) => `qs(".run-configs .vars tbody").children[${i}]`;
    const setVar = (i, n, v, ask) => js(`(() => { const [a, b, c] = ${row(i)}.querySelectorAll("input"); a.value = ${JSON.stringify(n)}; a.dispatchEvent(new Event("input")); const [x, y, z] = ${row(i)}.querySelectorAll("input"); y.value = ${JSON.stringify(v)}; y.dispatchEvent(new Event("input")); if (${ask}) { z.checked = true; z.dispatchEvent(new Event("change")); } })()`);
    await setVar(0, "A=B", "1", false);
    check("REQ-348 nome di variabile con «=»", (await js(`fieldErrors().join()`)) === "Nome della variabile non valido");
    await setVar(2, "VUOTA", "", true);
    await setVar(0, "FISSA", "1", false);
    await setVar(1, "fissa", "2", false);
    check("REQ-348 variabile ripetuta", (await js(`fieldErrors().join()`)) === "Variabile ripetuta: fissa" && await js(`qs(".run-configs .ok").disabled`), await js(`fieldErrors().join()`));
    await setVar(1, "CHIAVE", "", true);
    check("REQ-348 senza errori «OK» è attivo", (await js(`fieldErrors().length`)) === 0 && !(await js(`qs(".run-configs .ok").disabled`)));
    await shot("avvio-configurazioni-mia");
    await js(`qs(".run-configs .ok").click()`);
    await until(`!qs("dialog.run-configs")`);
    const store = readdirSync(join(data, "avvio")).map((f) => readFileSync(join(data, "avvio", f), "utf8")).join();
    check("REQ-350 mie configurazioni salvate nei dati di Fantino", store.includes("Console con chiave") && store.includes("Officina.Web: http (copia)"));

    // REQ-351 - REQ-354: valori chiesti, compilazione, avvio e pannello.
    await pick("Console con chiave");
    await shift10();
    await until(`!!qs("dialog.run-ask[open]")`);
    check("REQ-351 finestra «Valori per» con le caselle vuote e il cursore nella prima", (await js(`qs("dialog.run-ask .title").textContent`)) === "Valori per Console con chiave" && await js(`document.activeElement === qs("dialog.run-ask input") && [...document.querySelectorAll("dialog.run-ask input")].every((i) => !i.value)`));
    check("REQ-351 un'etichetta per variabile", (await js(`names("dialog.run-ask label span").join()`)) === "CHIAVE,VUOTA");
    await shot("avvio-valori");
    await type("segreto");
    // Invio con il carattere, che invia il modulo come la tastiera vera.
    for (const t of ["keyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type: t, key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, nativeVirtualKeyCode: 13, text: t === "keyDown" ? "\r" : undefined });
    let pid = await started("Console con chiave");
    await wait(`runOut().includes("pronto")`, 30000);
    const lines = await js(`runLines()`);
    check("REQ-354 prima riga con configurazione, ora e PID", /^Console con chiave · \d\d:\d\d:\d\d · PID \d+$/.test(lines[0]), lines[0]);
    check("REQ-349 argomenti come in una riga di comando", lines.includes("argomenti: uno|due parole"), lines.join(" / "));
    check("REQ-349 cartella di lavoro relativa al progetto .NET", lines.includes(`cartella: ${join(officina, "Officina.Console", "dati")}`), lines.find((l) => l.startsWith("cartella")));
    check("REQ-351 valore chiesto e casella vuota che non imposta la variabile", lines.includes("CHIAVE=segreto") && lines.includes("VUOTA=(assente)") && lines.includes("FISSA=1"));
    const webview = lines.find((l) => l.startsWith("WEBVIEW2_USER_DATA_FOLDER="))?.split("=")[1] ?? "";
    check("REQ-356 cartella di WebView2 del progetto .NET nei dati di Fantino", webview.startsWith(join(data, "webview2", "Officina.Console-")), webview);
    check("REQ-357 l'app trova subito la fine dell'ingresso", lines.includes("ingresso: []"));
    check("REQ-354 uscita degli errori in rosso", await js(`[...document.querySelectorAll("#run .cm-line.out-error")].some((l) => l.textContent === "errore di prova")`));
    check("REQ-353 si apre il pannello «Avvio»", await js(`!qs("#run").hidden && qs("#strip-run").classList.contains("on")`));
    check("REQ-318 triangolo verde sulla scheda", (await js(`qs("#tabs .tab.on .app")?.title`)) === "Console con chiave avviata");
    check("REQ-352 i valori chiesti non si salvano", !readdirSync(join(data, "avvio")).some((f) => readFileSync(join(data, "avvio", f), "utf8").includes("segreto")));
    check("REQ-321 «Ferma» attivo con l'app avviata", await js(`!stopButton().disabled`));
    const child = Number(lines.find((l) => l.startsWith("figlio: "))?.split(" ")[1]);
    check("processo figlio dell'app in esecuzione", alive(pid) && alive(child));
    check("REQ-325 Maiusc+F10 non apre il menu del clic destro", (await js(`contextMenus`)) === 0 && await js(`!qs("#menu:popover-open")`));
    await shot("avvio-pannello");

    // REQ-361 e REQ-341: conferme con l'app avviata.
    await js(`qs("#editor .cm-content")?.focus()`);
    await shift10();
    await until(`confirmTitle() === "Console con chiave è già avviata"`);
    check("REQ-361 «Ferma e riavvia» con lo stato attivo", (await js(`document.activeElement.textContent`)) === "Ferma e riavvia");
    await key("Escape");
    await ctrl("F9", 120);
    await until(`confirmTitle() === "Console con chiave è avviata: per compilare va fermata"`);
    check("REQ-341 «Ferma e compila» con lo stato attivo", (await js(`document.activeElement.textContent`)) === "Ferma e compila");
    await key("Escape");
    check("REQ-341 «Annulla» lascia l'app avviata", alive(pid));

    // REQ-318, REQ-328: cambiando progetto l'app continua e i pannelli seguono il progetto attivo.
    await js(`qs("#btn-project").click()`);
    await until(`!!byText("#projects:popover-open .project .name", "Note")`);
    await js(`byText("#projects .project .name", "Note").closest(".project").click()`);
    await until(`activeTab() === "Note"`);
    check("REQ-310 nessuna barra di esecuzione in un progetto senza .NET", await js(`qs("#runbar").hidden`));
    check("REQ-328 «Nessuna app avviata in questo progetto»", await js(`!qs("#run .none").hidden && qs("#run .none").textContent === "Nessuna app avviata in questo progetto"`));
    check("REQ-318 il segno resta sulla scheda dell'altro progetto", alive(pid) && (await js(`[...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes("Officina"))?.querySelector(".app")?.title`)) === "Console con chiave avviata");
    await js(`qs("#btn-project").click()`);
    await until(`!!byText("#projects:popover-open .project .name", "Officina")`);
    await js(`byText("#projects .project .name", "Officina").closest(".project").click()`);
    await wait(`activeTab() === "Officina" && runOut().includes("pronto")`, 20000);

    // REQ-358: «Ferma» con Ctrl+F2 ferma l'app e il suo processo figlio.
    await ctrl("F2", 113);
    await wait(`runLines().at(-1) === "Processo fermato" && !qs("#tabs .tab .app")`, 15000);
    check("REQ-358 riga «Processo fermato» e barra di stato", (await js(`bar()`)) === "Console con chiave fermata", await js(`bar()`));
    await sleep(500);
    check("REQ-358 terminati l'app e il suo processo figlio", !alive(pid) && !alive(child));
    check("REQ-321 «Ferma» disattivato senza app", await js(`stopButton().disabled`));

    // REQ-360: un'app che termina da sola con un codice.
    await pick("Officina.Esce");
    await js(`launchButton().click()`);
    await wait(`runLines().at(-1) === "Processo terminato con codice 3"`, 60000);
    check("REQ-360 riga in rosso e barra di stato", await js(`qs("#run .cm-line:last-child").classList.contains("out-error")`) && (await js(`bar()`)) === "Officina.Esce terminata con codice 3", await js(`bar()`));
    check("REQ-360 il segno sparisce", await js(`!qs("#tabs .tab .app")`));
    check("REQ-354 un nuovo avvio svuota il pannello", (await js(`runLines()[0]`)).startsWith("Officina.Esce · "));

    // REQ-324: Alt+Maiusc+F10 apre l'elenco; le frecce scelgono, Invio sceglie e avvia.
    await js(`qs("#editor .cm-content")?.focus()`);
    await alt10();
    await until(`!!qs("#run-list:popover-open") && document.activeElement?.dataset?.name === "Officina.Esce"`);
    await key("ArrowDown");
    check("REQ-324 le frecce scelgono", (await js(`document.activeElement.dataset.name`)) === "Officina.Finestra");
    await key("Enter");
    // REQ-357: l'app con finestre mostra la sua finestra.
    pid = await started("Officina.Finestra");
    for (let i = 0; i < 60 && ps(`(Get-Process -Id ${pid}).MainWindowTitle`) !== "Finestra di prova"; i++) await sleep(250);
    check("REQ-324 Invio sceglie e avvia; REQ-357 l'app mostra la sua finestra", (await js(`chosen()`)) === "Officina.Finestra" && ps(`(Get-Process -Id ${pid}).MainWindowTitle`) === "Finestra di prova");
    await js(`stopButton().click()`);
    await wait(`runLines().at(-1) === "Processo fermato"`, 15000);
    check("REQ-358 fermata l'app con finestre", !alive(pid));

    // REQ-355: app web che apre il browser, con l'indirizzo relativo a applicationUrl. Prima si controlla che l'apertura
    // sia intercettata: un indirizzo non valido non aprirebbe nulla comunque.
    await js(`window.__TAURI_INTERNALS__.invoke("open_url", { url: "file:///prova" })`);
    if ((await js(`opened.join()`)) !== "file:///prova") throw new Error("apertura del browser non intercettata");
    await js(`opened.length = 0`);
    await pick("Officina.Web: http");
    await js(`launchButton().click()`);
    pid = await started("Officina.Web: http");
    await wait(`opened.length > 0`, 60000);
    check("REQ-355 il browser si apre una volta sull'indirizzo della configurazione", (await js(`opened.join()`)) === `http://localhost:${port}/stato`, await js(`opened.join()`));
    check("REQ-332 l'indirizzo nell'output è un collegamento", await js(`(async () => { for (let i = 0; i < 40; i++) { if ([...document.querySelectorAll("#run .cm-link")].some((l) => l.textContent === "http://localhost:${port}")) return true; await new Promise((r) => setTimeout(r, 100)); } return false; })()`));
    await shot("avvio-web");
    // REQ-343: le configurazioni seguono launchSettings.json, anche cambiato fuori da Fantino.
    write(join(officina, "Officina.Web/Properties/launchSettings.json"), settings(`\n    "https": { "commandName": "Project", "applicationUrl": "https://localhost:${port + 1}" },`));
    await wait(`(async () => { qs("#run-config").click(); await new Promise((r) => setTimeout(r, 50)); const n = names("#run-list button").join(); qs("#run-list").hidePopover(); return n.includes("Officina.Web: https"); })()`, 10000);
    check("REQ-343 profilo nuovo nell'elenco", true);
    write(join(officina, "Officina.Web/Properties/launchSettings.json"), "{ non valido");
    await wait(`bar().startsWith("launchSettings.json di Officina.Web non è valido: ")`, 10000);
    check("REQ-343 launchSettings.json non valido: resta la configurazione con il nome del progetto", await js(`(async () => { qs("#run-config").click(); await new Promise((r) => setTimeout(r, 50)); const n = names("#run-list button").join(); qs("#run-list").hidePopover(); return n.includes("Officina.Web,"); })()`));
    // REQ-319: chiudendo il progetto con un'app avviata compare la conferma.
    await js(`[...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes("Officina")).querySelector("button").click()`);
    await until(`!!confirmTitle()`);
    check("REQ-319 conferma alla chiusura del progetto", (await js(`confirmTitle()`)) === "Nel progetto Officina è avviata Officina.Web: http" && (await js(`names("dialog.confirm[open] .buttons button").join()`)) === "Ferma e chiudi,Annulla", await js(`confirmTitle()`));
    await key("Escape");
    await sleep(300);
    check("REQ-319 «Annulla» lascia progetto e app", alive(pid) && (await js(`activeTab()`)) === "Officina");
    await js(`stopButton().click()`);
    await wait(`runLines().at(-1) === "Processo fermato"`, 15000);
    check("REQ-358 fermata l'app web", !alive(pid));

    // REQ-364: .NET Framework avviato direttamente.
    await pick("Officina.Classica");
    await js(`launchButton().click()`);
    try {
      pid = await started("Officina.Classica");
      await wait(`runOut().includes("versione: 4.")`, 30000);
      check("REQ-364 app .NET Framework avviata direttamente", (ps(`(Get-Process -Id ${pid}).Path`)).endsWith("Officina.Classica.exe"));
      await js(`stopButton().click()`);
      await wait(`runLines().at(-1) === "Processo fermato"`, 15000);
    } catch (e) {
      check("REQ-364 app .NET Framework avviata direttamente", false, `${e.message}; ${await js(`bar()`)}`);
    }

    // REQ-362: l'app non parte (cartella di lavoro che non esiste).
    await js(`qs("#run-config").click()`);
    await js(`byText("#run-list button", "Modifica configurazioni").click()`);
    await until(`!!qs("dialog.run-configs[open]")`);
    await js(`configItem("Console con chiave").click()`);
    await js(`setField("Cartella di lavoro", "non-esiste")`);
    await js(`(() => { for (const r of qs(".run-configs .vars tbody").children) { const c = r.querySelectorAll("input")[2]; if (c.checked) { c.checked = false; c.dispatchEvent(new Event("change")); } } })()`);
    await js(`qs(".run-configs .ok").click()`);
    await until(`!qs("dialog.run-configs")`);
    await pick("Console con chiave");
    await js(`launchButton().click()`);
    await wait(`bar().startsWith("Console con chiave non avviata: ")`, 60000);
    check("REQ-362 barra di stato e testo dell'errore nel pannello", (await js(`runOut()`)).includes("il programma non è partito"), await js(`bar()`));

    // REQ-414: 100.000 righe in pochi secondi arrivano nel pannello entro un secondo.
    await js(`qs("#run-config").click()`);
    await js(`byText("#run-list button", "Modifica configurazioni").click()`);
    await until(`!!qs("dialog.run-configs[open]")`);
    await js(`configItem("Console con chiave").click()`);
    await js(`setField("Cartella di lavoro", "")`);
    await js(`setField("Argomenti", "molte")`);
    await js(`qs(".run-configs .ok").click()`);
    await until(`!qs("dialog.run-configs")`);
    // Reattività da «Avvia» fino all'ultima riga, compresa la compilazione: intervalli tra i fotogrammi, ritardo di un
    // timer di 50 ms (come un tasto, aspetta che il thread dell'interfaccia sia libero) e blocchi lunghi.
    await js(`(() => {
      window.busy = { on: true, from: performance.now(), frames: [], timers: [], longest: 0 };
      new PerformanceObserver((l) => { for (const e of l.getEntries()) if (busy.on && busy.from && e.startTime >= busy.from) busy.longest = Math.max(busy.longest, e.duration); }).observe({ entryTypes: ["longtask"] });
      let last = performance.now();
      const frame = () => { const now = performance.now(); busy.frames.push(Math.round(now - last)); last = now; if (busy.on) requestAnimationFrame(frame); };
      requestAnimationFrame(frame);
      const timer = () => { const t = performance.now(); setTimeout(() => { busy.timers.push(Math.round(performance.now() - t - 50)); if (busy.on) timer(); }, 50); };
      timer();
    })()`);
    await js(`launchButton().click()`);
    pid = await started("Console con chiave");
    // L'ultima riga dice quando l'app ha finito di scrivere: si guarda quando compare.
    const end = `runLines().find((l) => l.startsWith("scritte in "))`;
    await wait(`(() => { const d = cmOf("#run .output").state.doc; for (let i = d.lines; i > Math.max(0, d.lines - 5); i--) if (d.line(i).text.startsWith("scritte in ")) return true; return false; })()`, 30000, 10);
    const seen = Date.now();
    const busy = await js(`(() => { busy.on = false; return { frames: busy.frames, timers: busy.timers, longest: Math.round(busy.longest) }; })()`);
    const last = await js(end);
    const [written, at] = last.match(/\d+/g).map(Number);
    check(`REQ-414 100.000 righe scritte in ${written} ms, nel pannello ${seen - at} ms dopo`, written < 10000 && seen - at < 1000 && (await js(`runOut().includes("\\nriga 100000\\n")`)), last);
    // Nel pannello restano le ultime 50.000 righe (REQ-330): l'ultima è la 100.000 e non ne manca nessuna.
    const order = await js(`(() => { const n = runLines().filter((l) => /^riga \\d+$/.test(l)).map((l) => Number(l.slice(5))); return { count: n.length, last: n.at(-1), gaps: n.filter((v, i) => i > 0 && v !== n[i - 1] + 1).length }; })()`);
    check(`REQ-330 righe conservate nel pannello in ordine (${order.count})`, order.last === 100000 && order.gaps === 0 && order.count >= 49990, JSON.stringify(order));
    const frameMax = Math.max(0, ...busy.frames), timerMax = Math.max(0, ...busy.timers);
    const responsive = `fotogramma più lungo ${frameMax} ms su ${busy.frames.length}, timer in ritardo al massimo di ${timerMax} ms, blocco più lungo ${busy.longest} ms`;
    if (frameMax > 200 && ps("[bool](Get-Process LogonUI -ErrorAction SilentlyContinue)") === "True") console.log(`NOTA REQ-414 reattività non misurabile a schermo bloccato (${responsive})`);
    else check(`REQ-414 l'interfaccia resta pronta mentre arrivano le righe (${responsive})`, busy.frames.length > 0 && frameMax <= 200 && timerMax <= 200 && busy.longest < 200, busy.frames.join(" "));
    const times = await js(`new Promise((done) => { const s = qs("#run .cm-scroller"); s.scrollTop = 0; const times = []; let last = performance.now(); const step = () => { const now = performance.now(); times.push(Math.round(now - last)); last = now; s.scrollTop += 400; if (times.length < 60) requestAnimationFrame(step); else done(times); }; setTimeout(() => requestAnimationFrame(step), 300); })`);
    const worst = Math.max(...times.slice(2));
    const usual = [...times.slice(2)].sort((a, b) => a - b)[Math.floor(times.length / 2)];
    const smooth = worst <= Math.max(50, usual * 2.5);
    // A schermo bloccato Windows rallenta il disegno della finestra: la misura non vale.
    if (!smooth && ps("[bool](Get-Process LogonUI -ErrorAction SilentlyContinue)") === "True") console.log(`NOTA REQ-414 scorrimento non misurabile a schermo bloccato (fotogramma più lungo ${worst} ms, di solito ${usual} ms)`);
    else check(`REQ-414 lo scorrimento del pannello è continuo (fotogramma più lungo ${worst} ms, di solito ${usual} ms)`, smooth, times.join(" "));
    // REQ-327: Alt+4 porta lo stato attivo nel pannello e, se è già lì, lo chiude; Esc torna al file.
    await js(`qs("#editor .cm-content")?.focus()`);
    await key("4", { alt: true });
    check("REQ-327 Alt+4 porta lo stato attivo nel pannello", await js(`qs("#run").contains(document.activeElement)`));
    await key("Escape");
    check("REQ-327 Esc torna al file senza chiudere il pannello", await js(`!qs("#run").hidden && !qs("#run").contains(document.activeElement)`));
    await key("4", { alt: true });
    await key("4", { alt: true });
    check("REQ-327 Alt+4 nel pannello lo chiude", await js(`qs("#run").hidden`));
    await key("4", { alt: true });
    await ctrl("F2", 113);
    await wait(`runLines().at(-1) === "Processo fermato"`, 15000);
    check("REQ-358 fermata l'app delle 100.000 righe", !alive(pid));

    // REQ-414, REQ-330: 30.000 righe, meno del massimo, arrivano alla finestra tutte, una volta sola e in ordine, in
    // pacchetti consecutivi; si guardano i pacchetti mandati alla finestra e poi il pannello.
    await js(`qs("#run-config").click()`);
    await js(`byText("#run-list button", "Modifica configurazioni").click()`);
    await until(`!!qs("dialog.run-configs[open]")`);
    await js(`configItem("Console con chiave").click()`);
    await js(`setField("Argomenti", "ordine"); qs(".run-configs .ok").click()`);
    await until(`!qs("dialog.run-configs")`);
    await js(`(() => {
      window.received = { numbers: [], jumps: 0, end: -1 };
      const handler = window.__TAURI_INTERNALS__.transformCallback(({ payload: b }) => {
        if (b.reset) Object.assign(received, { numbers: [], end: b.lines.start });
        if (b.lines.start !== received.end) received.jumps++;
        received.end = b.lines.start + b.lines.lines.length;
        for (const t of b.lines.lines) if (/^riga \\d+$/.test(t)) received.numbers.push(Number(t.slice(5)));
      });
      return window.__TAURI_INTERNALS__.invoke("plugin:event|listen", { event: "run-output", target: { kind: "Any" }, handler });
    })()`);
    await js(`launchButton().click()`);
    pid = await started("Console con chiave");
    await wait(`runLines().some((l) => l.startsWith("scritte in "))`, 30000);
    const all = await js(`(() => { const n = received.numbers; return { count: n.length, wrong: n.filter((v, i) => v !== i + 1).length, jumps: received.jumps }; })()`);
    check(`REQ-414 righe mandate alla finestra tutte e in ordine (${all.count})`, all.count === 30000 && all.wrong === 0 && all.jumps === 0, JSON.stringify(all));
    check("REQ-330 righe del pannello tutte e in ordine", await js(`(() => { const n = runLines().filter((l) => /^riga \\d+$/.test(l)).map((l) => Number(l.slice(5))); return n.length === 30000 && n.every((v, i) => v === i + 1); })()`));
    await ctrl("F2", 113);
    await wait(`runLines().at(-1) === "Processo fermato"`, 15000);

    // REQ-319: un avvio chiesto subito prima della chiusura comincia a compilare mentre la conferma è aperta; «Ferma e
    // chiudi» ferma anche quella compilazione prima di chiudere il progetto. La registrazione dell'avvio aspetta
    // (holdBegin nella pagina) che la conferma sia aperta, così la compilazione parte dopo. La configurazione resta.
    await js(`void (window.holdBegin = new Promise((go) => (window.releaseBegin = go)))`);
    await js(`launchButton().click()`);
    await js(`[...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes("Officina")).querySelector("button").click()`);
    await until(`!!confirmTitle()`);
    check("REQ-319 conferma aperta prima che la compilazione parta", (await js(`qs("#buildop").hidden`)) && (await js(`confirmTitle()`)) === "Nel progetto Officina è avviata Console con chiave", await js(`confirmTitle()`));
    await js(`holdBegin = null; releaseBegin()`);
    await wait(`!qs("#buildop").hidden`, 30000);
    await js(`byText("dialog.confirm[open] .buttons button", "Ferma e chiudi").click()`);
    // Poi la conferma consueta della chiusura: a quel punto la compilazione è già fermata.
    await wait(`confirmTitle() === "Chiudere il progetto Officina?"`, 30000).catch(async (e) => { throw new Error(`${e.message}; conferma: ${await js(`confirmTitle()`)}; avviso: ${await js(`alertTitle()`)}; barra: ${await js(`bar()`)}`); });
    const builds = ps(`@(Get-CimInstance Win32_Process -Filter "Name='dotnet.exe'" | Where-Object { $_.CommandLine -like '*Officina.Console.csproj*' }).Count`);
    await js(`byText("dialog.confirm[open] .buttons button", "Chiudi").click()`);
    await wait(`activeTab() === "Note"`, 30000);
    check("REQ-319 «Ferma e chiudi» ferma anche la compilazione partita con la conferma aperta", builds === "0", `${builds} compilazioni ancora in corso`);
    check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  });

  // REQ-320: se Fantino termina in modo improvviso l'app avviata termina con lui.
  let app = 0, kid = 0;
  await launchApp({ repo: officina, out, recent: [officina], data }, async ({ js, until, cdp, pid, closes }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    await until(`chosen() === "Console con chiave"`);
    await js(`qs("#run-config").click()`);
    await until(`!!qs("#run-list:popover-open")`);
    await js(`qs('#run-list button[data-name="Officina.Console"]').click()`);
    await js(`launchButton().click()`);
    for (let i = 0; i < 600 && !(await js(`runOut().includes("pronto")`)); i++) await sleep(100);
    const lines = await js(`runLines()`);
    app = Number(lines[0].split("PID ")[1]);
    kid = Number(lines.find((l) => l.startsWith("figlio: "))?.split(" ")[1]);
    check("REQ-322 la scelta resta riaprendo Fantino", lines[0].startsWith("Officina.Console · "));
    const closed = closes(5000);
    execFileSync("taskkill", ["/F", "/PID", String(pid)], { stdio: "ignore" });
    await closed;
  }).catch((e) => { if (!app) console.log("NOTA seconda sessione interrotta prima dell'avvio:", e.message); });
  await sleep(1500);
  check("REQ-320 alla fine improvvisa di Fantino terminano l'app e il suo figlio", app > 0 && !alive(app) && !alive(kid), `${app} ${kid}`);
} catch (e) {
  failed++;
  console.log("NO   prova interrotta:", e.message);
} finally {
  await sleep(500);
  // I server di compilazione del .NET SDK possono tenere la cartella ancora per qualche minuto.
  try { rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { console.log(`NOTA cartella di prova non tolta: ${base}`); }
}
console.log(`schermate in ${out}`);
console.log(failed ? `${failed} controlli non riusciti` : "tutto bene");
process.exit(failed ? 1 : 0);
