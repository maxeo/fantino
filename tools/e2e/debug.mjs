// Prova dal vivo dell'avvio con debugger (REQ-365 - REQ-371, REQ-318, REQ-321, REQ-324, REQ-325, REQ-358): app vere
// sotto il `netcoredbg` incluso, con un'eccezione non gestita che ha un'eccezione interna, `Debugger.Break()`,
// `Debug.WriteLine`, un'eccezione gestita dentro un Task, «Continua», «Ferma», «Apri riga», il debugger chiuso mentre
// l'app è avviata, i progetti x86 e .NET Framework e un Fantino senza debugger. Solo Windows, con il .NET SDK.
// Uso: node tools/e2e/debug.mjs   (FANTINO_EXE indica l'eseguibile, accanto al quale deve esserci la cartella
// `netcoredbg`; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-debug-")));
const out = process.env.FANTINO_SHOTS ?? base;
mkdirSync(out, { recursive: true });
const env = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off" };
const sdk = execFileSync("dotnet", ["--version"], { encoding: "utf8", env, cwd: base }).trim();
const tfm = `net${sdk.split(".")[0]}.0`;
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
const banco = join(base, "Banco");
const data = join(base, "dati");
const note = join(base, "Note");
write(join(note, "leggimi.txt"), "Nessun progetto .NET qui.\n");
const project = (props) => `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType>${props}<ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable></PropertyGroup></Project>\n`;

// Eccezione non gestita con un'eccezione interna, lanciata da un altro file del progetto.
write(join(banco, "Banco.Eccezione/Banco.Eccezione.csproj"), project(`<TargetFramework>${tfm}</TargetFramework>`));
write(join(banco, "Banco.Eccezione/Program.cs"), `Console.WriteLine("parto"); Figlio.Forse();\nGuasto.Rompi();\n`);
// Con il file «figlio» nella cartella del progetto l'app avvia un processo che resta vivo e ne scrive il numero.
const child = `using System.Diagnostics;
static class Figlio
{
    public static void Forse()
    {
        if (!File.Exists("figlio")) return;
        var p = Process.Start(new ProcessStartInfo("cmd", "/c ping -n 600 127.0.0.1 >nul") { UseShellExecute = false, CreateNoWindow = true })!;
        Console.WriteLine("figlio " + p.Id);
    }
}
`;
write(join(banco, "Banco.Eccezione/Figlio.cs"), child);
write(join(banco, "Banco.Pausa/Figlio.cs"), child);
write(join(banco, "Banco.Eccezione/Guasto.cs"), `static class Guasto
{
    public static void Rompi()
    {
        try { Interno(); }
        catch (Exception e) { throw new InvalidOperationException("guasto esterno", e); }
    }

    static void Interno() => throw new FormatException("guasto interno");
}
`);
// Debugger attaccato, messaggi per il debugger, un'eccezione gestita in un Task, Debugger.Break() e attesa infinita.
write(join(banco, "Banco.Pausa/Banco.Pausa.csproj"), project(`<TargetFramework>${tfm}</TargetFramework>`));
write(join(banco, "Banco.Pausa/Program.cs"), `using System.Diagnostics;
Console.WriteLine("collegato: " + Debugger.IsAttached);
Console.WriteLine("cartella WebView2: " + (Environment.GetEnvironmentVariable("WEBVIEW2_USER_DATA_FOLDER") ?? "(assente)"));
Console.Error.WriteLine("errore di prova");
Debug.WriteLine("messaggio per il debugger");
try { await Task.Run(() => throw new InvalidOperationException("gestita nel task")); } catch { Console.WriteLine("eccezione gestita"); }
Debugger.Break();
Console.WriteLine("dopo la pausa");
Figlio.Forse();
Thread.Sleep(Timeout.Infinite);
`);
// Progetti che il debugger incluso non avvia (REQ-364, REQ-370): non serve compilarli.
write(join(banco, "Banco.X86/Banco.X86.csproj"), project(`<TargetFramework>${tfm}</TargetFramework><PlatformTarget>x86</PlatformTarget>`));
write(join(banco, "Banco.X86/Program.cs"), "return 0;\n");
write(join(banco, "Banco.Classica/Banco.Classica.csproj"), project(`<TargetFramework>net48</TargetFramework>`));
write(join(banco, "Banco.Classica/Program.cs"), "static class P { static void Main() { } }\n");
const names = ["Classica", "Eccezione", "Pausa", "X86"];
write(join(banco, "Banco.slnx"), `<Solution>${names.map((n) => `<Project Path="Banco.${n}/Banco.${n}.csproj" />`).join("")}</Solution>\n`);

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const ps = (command) => execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
const alive = (pid) => pid > 0 && ps(`[bool](Get-Process -Id ${pid} -ErrorAction SilentlyContinue)`) === "True";
/** Processi avviati dalle app di prova, da fermare alla fine se sono rimasti. */
const spawned = [];
/** Il debugger avviato da questo Fantino. */
const debuggerOf = (fantino) => Number(ps(`@(Get-CimInstance Win32_Process -Filter "Name='netcoredbg.exe' AND ParentProcessId=${fantino}").ProcessId | Select-Object -First 1`) || 0);
const parentOf = (pid) => Number(ps(`(Get-CimInstance Win32_Process -Filter "ProcessId=${pid}").ParentProcessId`) || 0);

const helpers = `
  window.qs = (s) => document.querySelector(s);
  window.names = (s) => [...document.querySelectorAll(s)].map((n) => n.textContent);
  window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));
  window.bar = () => qs("#status").textContent;
  window.cmOf = (sel) => { const c = qs(sel + " .cm-content"); return c.cmTile?.view ?? c.cmView.view; };
  window.runOut = () => cmOf("#run .output").state.doc.toString();
  window.runLines = () => runOut().split("\\n");
  window.chosen = () => qs("#run-config .label").textContent;
  window.debugButton = () => qs("#runbar button[aria-label='Avvia con debugger']");
  window.haltShown = () => !!qs("#run .halt") && !qs("#run .halt").hidden;
  window.haltTitle = () => qs("#run .halt .title")?.textContent ?? "";
  window.haltButton = (t) => [...document.querySelectorAll("#run .halt .buttons button")].find((b) => b.textContent === t && !b.hidden);
  window.activeTab = () => qs("#tabs .tab.on .name")?.textContent ?? "";
  window.alertTitle = () => qs("#alert:not([hidden]) .title")?.textContent ?? "";
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

/** Tasto funzione, come premuto dall'utente: `modifiers` 1 Alt, 2 Ctrl, 8 Maiusc. */
const fkey = async (cdp, k, vk, modifiers) => {
  for (const type of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, modifiers, key: k, code: k, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk });
};

try {
  if (!existsSync(join(dirname(exe()), "netcoredbg"))) throw new Error(`manca la cartella netcoredbg accanto a ${exe()}: vedi HANDOFF.md`);
  execFileSync("dotnet", ["build", join(banco, "Banco.Pausa"), "-nodeReuse:false", "-p:UseSharedCompilation=false"], { env, stdio: "ignore" });

  await launchApp({ repo: banco, out, recent: [banco, note], data }, async ({ js, until, cdp, shot, pid: fantino }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    const wait = async (expr, ms = 120000, step = 100) => {
      for (const end = performance.now() + ms; performance.now() < end; await sleep(step)) if (await js(expr)) return;
      throw new Error(`attesa scaduta: ${expr}; barra: ${await js(`bar()`)}; avvio: ${await js(`runOut().slice(-600)`)}`);
    };
    const pick = async (name) => {
      await js(`qs("#run-config").click()`);
      await until(`!!qs("#run-list:popover-open")`);
      await js(`[...document.querySelectorAll("#run-list button")].find((b) => b.dataset.name === ${JSON.stringify(name)}).click()`);
      await until(`chosen() === ${JSON.stringify(name)}`);
    };
    const tip = () => js(`debugButton().parentElement.title`);
    const open = async (name) => {
      await js(`qs("#btn-project").click()`);
      await until(`!!byText("#projects:popover-open .project .name", ${JSON.stringify(name)})`);
      await js(`byText("#projects .project .name", ${JSON.stringify(name)}).closest(".project").click()`);
      await until(`activeTab() === ${JSON.stringify(name)}`);
    };
    /** Aspetta che l'app sia partita con il debugger, con un PID diverso da quello dell'avvio precedente `before`, e
     * ne dà il PID. */
    const started = async (name, before = 0) => {
      await wait(`runLines()[0].startsWith(${JSON.stringify(name + " · ")}) && runLines()[0].endsWith(" · con debugger") && runLines()[0].split("PID ")[1].split(" ")[0] !== "${before}"`);
      return Number((await js(`runLines()[0]`)).split("PID ")[1].split(" ")[0]);
    };
    /** Aspetta il processo avviato dall'app e ne dà il PID. */
    const childOf = async () => {
      await wait(`runLines().some((l) => l.startsWith("figlio "))`, 20000);
      const pid = Number((await js(`runLines().find((l) => l.startsWith("figlio "))`)).split(" ")[1]);
      spawned.push(pid);
      return pid;
    };

    // Casi non supportati (REQ-364, REQ-370).
    await wait(`chosen() === "Banco.Classica"`, 30000);
    check("REQ-321 «Avvia con debugger» tra «Avvia» e «Ferma»", (await js(`[...qs("#runbar").querySelectorAll("button")].map((b) => b.ariaLabel || b.id).join()`)) === "run-config,Compila,Avvia,Avvia con debugger,Ferma");
    check("REQ-364 .NET Framework: «Avvia con debugger» disattivato", (await js(`debugButton().disabled`)) && (await tip()) === "Il debugger incluso non supporta .NET Framework: usa Avvia", await tip());
    await pick("Banco.X86");
    check("REQ-370 x86: «Avvia con debugger» disattivato", (await js(`debugButton().disabled`)) && (await tip()) === "Il debugger incluso funziona solo con app a 64 bit", await tip());
    await js(`qs("#btn-menu").click()`);
    await js(`byText("#menubar button", "Esegui").click()`);
    const item = await js(`(() => { const b = byText("#menu button", "Avvia con debugger"); return b.disabled + " " + b.title; })()`);
    check("REQ-325 voce «Avvia con debugger» disattivata con il motivo", item === "true Il debugger incluso funziona solo con app a 64 bit", item);
    await fkey(cdp, "Escape", 27, 0);

    // Debugger.Break(), messaggi per il debugger, eccezione gestita (REQ-365, REQ-366, REQ-369), avvio con Maiusc+F9.
    await pick("Banco.Pausa");
    check("REQ-321 suggerimento con la configurazione e la scorciatoia", (await tip()) === "Avvia Banco.Pausa con debugger (Maiusc+F9)", await tip());
    await fkey(cdp, "F9", 120, 8);
    let app = await started("Banco.Pausa");
    await wait(`haltShown()`, 60000);
    check("REQ-365 l'app vede il debugger attaccato", await js(`runLines().includes("collegato: True")`));
    check("REQ-356 le variabili dell'avvio arrivano all'app", await js(`runLines().some((l) => l.startsWith("cartella WebView2: ") && !l.endsWith("(assente)"))`));
    check("REQ-366 messaggio per il debugger in grigio", await js(`[...document.querySelectorAll("#run .cm-line.out-debug")].some((l) => l.textContent === "messaggio per il debugger")`));
    check("REQ-354 errore dell'app in rosso", await js(`[...document.querySelectorAll("#run .cm-line.out-error")].some((l) => l.textContent === "errore di prova")`));
    check("REQ-366 niente messaggi interni del debugger", await js(`!runLines().some((l) => /Loaded|\\.dll'/.test(l))`), await js(`runOut().slice(0, 400)`));
    check("REQ-369 l'eccezione gestita non ferma l'app", await js(`runLines().includes("eccezione gestita")`));
    check("REQ-369 barra «L'app è ferma nel debugger»", (await js(`haltTitle()`)) === "L'app è ferma nel debugger: Debugger.Break()", await js(`haltTitle()`));
    check("REQ-369 solo «Continua» e «Ferma»", (await js(`[...document.querySelectorAll("#run .halt .buttons button")].filter((b) => !b.hidden).map((b) => b.textContent).join()`)) === "Continua,Ferma");
    check("REQ-318 insetto verde sulla scheda", (await js(`qs("#tabs .tab .app")?.title`)) === "Banco.Pausa avviata con debugger" && await js(`!!qs("#tabs .tab .app ellipse")`));
    check("REQ-367 pannello «Avvio» aperto", await js(`!qs("#run").hidden`));
    const consoles = ps(`@(Get-CimInstance Win32_Process -Filter "ParentProcessId=${app}" | Where-Object { $_.Name -in 'conhost.exe', 'OpenConsole.exe' }).Count`);
    check("REQ-357 l'app per console non apre una console propria", consoles === "0", `${consoles} console`);
    await shot("debug-pausa");
    // Tornando al progetto con l'app ferma la barra c'è ancora, e «Continua» funziona.
    const home = await js(`activeTab()`);
    await open("Note");
    check("REQ-367 nell'altro progetto la barra non c'è", !(await js(`haltShown()`)));
    await open(home);
    await wait(`runLines().includes("eccezione gestita")`, 10000);
    await sleep(300);
    check("REQ-369 tornando al progetto l'app è ancora ferma con la barra", (await js(`haltShown()`)) && (await js(`haltTitle()`)) === "L'app è ferma nel debugger: Debugger.Break()", await js(`haltTitle()`));
    await js(`haltButton("Continua").click()`);
    await wait(`runLines().includes("dopo la pausa")`, 20000);
    check("REQ-368 «Continua» fa ripartire l'app e la barra sparisce", !(await js(`haltShown()`)));
    // «Ferma» ferma l'app e il debugger (REQ-358).
    const dbg = debuggerOf(fantino);
    check("REQ-365 il debugger incluso è avviato da Fantino", dbg > 0);
    await fkey(cdp, "F2", 113, 2);
    await wait(`runLines().at(-1) === "Processo fermato"`, 15000);
    await sleep(500);
    check("REQ-358 «Ferma» termina l'app e il debugger", !alive(app) && !alive(dbg), `${app} ${dbg}`);
    check("REQ-358 barra di stato", (await js(`bar()`)) === "Banco.Pausa fermata", await js(`bar()`));

    // Eccezione non gestita (REQ-367, REQ-368), avvio con Alt+Maiusc+F9 dal selettore.
    await fkey(cdp, "F9", 120, 9);
    await until(`!!qs("#run-list:popover-open")`);
    await js(`qs('#run-list button[data-name="Banco.Eccezione"]').focus()`);
    await fkey(cdp, "Enter", 13, 0);
    app = await started("Banco.Eccezione");
    await wait(`haltShown()`, 60000);
    // La barra compare subito con «Eccezione non gestita»; tipo, messaggio e chiamate arrivano dopo (REQ-367).
    await wait(`haltTitle().includes(":")`, 10000).catch(() => {});
    const title = await js(`haltTitle()`);
    check("REQ-367 barra rossa con tipo e messaggio", title === "Eccezione non gestita: System.InvalidOperationException: guasto esterno", title);
    const stack = await js(`names("#run .halt .stack > div").join("|")`);
    check("REQ-367 elenco delle chiamate", stack.includes("at Guasto.Rompi()") && stack.includes("Program.cs:line 2"), stack);
    await wait(`!!qs("#run .halt .stack .link")`, 10000);
    check("REQ-368 righe con file e riga come collegamenti", (await js(`names("#run .halt .stack .link").length`)) >= 2);
    check("REQ-367 testo completo con l'eccezione interna nell'output", await js(`runLines().includes(" ---> System.FormatException: guasto interno") && runLines().some((l) => l.includes("--- Fine della traccia dello stack dell'eccezione interna ---"))`));
    check("REQ-367 «Apri riga», «Continua» e «Ferma»", (await js(`[...document.querySelectorAll("#run .halt .buttons button")].filter((b) => !b.hidden && !b.disabled).map((b) => b.textContent).join()`)) === "Apri riga,Continua,Ferma");
    await shot("debug-eccezione");
    await js(`haltButton("Apri riga").click()`);
    await wait(`qs(".ftab.on .name")?.textContent === "Guasto.cs"`, 10000);
    await wait(`!!qs(".cm-line.halt-line")`, 5000);
    const red = await js(`(() => { const v = cmOf("#editor"); return [qs(".cm-line.halt-line").textContent.trim(), v.state.doc.lineAt(v.state.selection.main.head).number]; })()`).catch(() => null);
    check("REQ-368 «Apri riga» apre la prima chiamata del progetto con la riga in rosso", red?.[0] === `catch (Exception e) { throw new InvalidOperationException("guasto esterno", e); }` && red?.[1] === 6, JSON.stringify(red));
    await shot("debug-apri-riga");
    await js(`(() => { const v = cmOf("#editor"); v.dispatch({ selection: { anchor: 0 } }); })()`).catch(() => {});
    check("REQ-368 la riga rossa sparisce quando il cursore si sposta", await js(`!qs(".cm-line.halt-line")`));
    await js(`haltButton("Continua").click()`);
    await wait(`runLines().at(-1).startsWith("Processo terminato con codice ")`, 20000);
    // Dopo un'eccezione non gestita netcoredbg fa uscire l'app con il codice 0 (registro dell'SRS).
    const last = await js(`runLines().at(-1)`);
    check("REQ-368 dopo «Continua» l'app termina come senza debugger", last === "Processo terminato con codice 0" && await js(`runLines().some((l) => l.startsWith("Unhandled exception. System.InvalidOperationException: guasto esterno"))`), last);
    check("REQ-360 barra di stato con il codice", (await js(`bar()`)) === "Banco.Eccezione terminata con codice 0", await js(`bar()`));
    check("REQ-367 la barra sparisce alla fine dell'app", !(await js(`haltShown()`)));

    // «Ferma» della barra mentre l'app è ferma per l'eccezione (REQ-368): un avvio nuovo, con un processo figlio.
    write(join(banco, "Banco.Eccezione/figlio"), "");
    await fkey(cdp, "F9", 120, 8);
    app = await started("Banco.Eccezione", app);
    let kid = await childOf();
    await wait(`haltShown()`, 60000);
    let dbg2 = debuggerOf(fantino);
    check("REQ-368 avvio nuovo, sotto il debugger, con il figlio vivo", alive(app) && alive(kid) && dbg2 > 0 && parentOf(app) === dbg2, `${app} ${kid} ${dbg2}`);
    await js(`haltButton("Ferma").click()`);
    await wait(`runLines().at(-1) === "Processo fermato"`, 15000);
    await sleep(500);
    check("REQ-368 «Ferma» della barra ferma l'app, il debugger e il figlio", !alive(app) && !alive(kid) && !alive(dbg2) && !(await js(`haltShown()`)), `${app} ${kid} ${dbg2}`);

    // Il debugger si chiude mentre l'app, con un processo figlio, è avviata (REQ-371).
    write(join(banco, "Banco.Pausa/figlio"), "");
    await pick("Banco.Pausa");
    await fkey(cdp, "F9", 120, 8);
    app = await started("Banco.Pausa", app);
    await wait(`haltShown()`, 60000);
    await js(`haltButton("Continua").click()`);
    await wait(`runLines().includes("dopo la pausa")`, 20000);
    kid = await childOf();
    check("REQ-371 figlio dell'app vivo prima della chiusura del debugger", alive(kid), String(kid));
    execFileSync("taskkill", ["/F", "/PID", String(debuggerOf(fantino))], { stdio: "ignore" });
    await wait(`runLines().some((l) => l.startsWith("Il debugger si è chiuso: "))`, 20000);
    await sleep(500);
    check("REQ-371 il debugger chiuso ferma l'app e i suoi processi", !alive(app) && !alive(kid), `${app} ${kid}`);
    check("REQ-371 riquadro «Avvio con debugger non riuscito»", (await js(`alertTitle()`)).startsWith("Avvio con debugger non riuscito: "), await js(`alertTitle()`));
    await shot("debug-chiuso");
    check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  });

  // REQ-371: senza il debugger incluso «Avvia con debugger» è disattivato.
  const bare = join(base, "senza");
  mkdirSync(bare);
  copyFileSync(exe(), join(bare, "fantino.exe"));
  const previous = process.env.FANTINO_EXE;
  process.env.FANTINO_EXE = join(bare, "fantino.exe");
  await launchApp({ repo: banco, out, recent: [banco], data }, async ({ js, until }) => {
    await js(helpers);
    await until(`chosen() !== "Nessuna configurazione"`);
    await js(`qs("#run-config").click()`);
    await until(`!!qs("#run-list:popover-open")`);
    await js(`qs('#run-list button[data-name="Banco.Pausa"]').click()`);
    await until(`chosen() === "Banco.Pausa"`);
    const why = await js(`debugButton().parentElement.title`);
    check("REQ-371 senza debugger «Avvia con debugger» è disattivato", (await js(`debugButton().disabled`)) && why === "Debugger non trovato: reinstalla Fantino", why);
    check("REQ-371 «Avvia» resta attivo", !(await js(`qs("#runbar button[aria-label=Avvia]").disabled`)));
  });
  if (previous === undefined) delete process.env.FANTINO_EXE;
  else process.env.FANTINO_EXE = previous;
} catch (e) {
  failed++;
  console.log("NO   prova interrotta:", e.message);
} finally {
  // Solo se il numero è ancora quello del cmd avviato dalla prova, con il suo ping.
  for (const pid of spawned) {
    const mine = ps(`[bool](Get-CimInstance Win32_Process -Filter "ProcessId=${pid} AND Name='cmd.exe'" | Where-Object { $_.CommandLine -like '*ping -n 600 127.0.0.1*' })`) === "True";
    if (mine) execFileSync("taskkill", ["/F", "/T", "/PID", String(pid)], { stdio: "ignore" });
  }
  await sleep(500);
  try { rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { console.log(`NOTA cartella di prova non tolta: ${base}`); }
}
console.log(`schermate in ${out}`);
console.log(failed ? `${failed} controlli non riusciti` : "tutto bene");
process.exit(failed ? 1 : 0);
