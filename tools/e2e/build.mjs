// Prova dal vivo della compilazione (REQ-310 - REQ-340, REQ-413, REQ-415, REQ-416): barra di esecuzione, menu «Esegui»,
// Ctrl+F9 e Ctrl+F2, pannello «Compilazione» con elenco ed output, file salvati prima, «Ferma», SDK mancante,
// global.json, progetti classici, file bloccati, 5.000 avvisi, più di 50.000 righe, due soluzioni nella stessa cartella.
// Solo Windows, con il .NET SDK installato, su progetti finti in una cartella temporanea.
// Uso: node tools/e2e/build.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

// Il percorso lungo, come lo scrive MSBuild, e non quello breve che può dare la cartella temporanea.
const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-compila-")));
const out = process.env.FANTINO_SHOTS ?? base;
const env = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off" };
const sdk = execFileSync("dotnet", ["--version"], { encoding: "utf8", env, cwd: base }).trim();
const tfm = `net${sdk.split(".")[0]}.0`;
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
const csproj = (body = "", exe = true) => `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup>${exe ? "<OutputType>Exe</OutputType>" : ""}<TargetFramework>${tfm}</TargetFramework><ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable></PropertyGroup>${body}</Project>\n`;
const dir = (name) => join(base, name);

// Soluzione con un'app e una libreria che dà un avviso; il percorso dell'app ha uno spazio.
write(join(dir("Officina"), "Officina.slnx"), `<Solution><Project Path="src/Officina App/Officina.App.csproj" /><Project Path="src/Officina.Lib/Officina.Lib.csproj" /></Solution>\n`);
write(join(dir("Officina"), "src/Officina App/Officina.App.csproj"), csproj(`<ItemGroup><ProjectReference Include="..\\Officina.Lib\\Officina.Lib.csproj" /></ItemGroup>`));
write(join(dir("Officina"), "src/Officina App/Program.cs"), "Console.WriteLine(new Officina.Lib.Totali().Somma());\n");
write(join(dir("Officina"), "src/Officina.Lib/Officina.Lib.csproj"), csproj("", false));
write(join(dir("Officina"), "src/Officina.Lib/Totali.cs"), "namespace Officina.Lib;\n\npublic class Totali\n{\n    public int Somma()\n    {\n        int inutile;\n        return 2;\n    }\n}\n");
write(join(dir("Note"), "leggimi.txt"), "Nessun progetto .NET qui.\n");
// Due librerie: nessuna configurazione di avvio, quindi nessun progetto da scegliere (REQ-333).
write(join(dir("Doppio"), "A/A.csproj"), csproj("", false));
write(join(dir("Doppio"), "B/B.csproj"), csproj("", false));
// Compilazione lunga: un comando che aspetta un minuto, da fermare con «Ferma».
write(join(dir("Lento"), "Lento.csproj"), csproj(`<Target Name="Attesa" BeforeTargets="Build"><Exec Command="ping -n 61 127.0.0.1 &gt; nul" /></Target>`));
write(join(dir("Lento"), "Program.cs"), "Console.WriteLine(1);\n");
write(join(dir("Avvisi"), "Avvisi.csproj"), csproj("", false));
write(join(dir("Avvisi"), "Molti.cs"), `namespace Avvisi;\npublic class Molti\n{\n    public void M()\n    {\n${Array.from({ length: 5000 }, (_, i) => `        int v${i};`).join("\n")}\n    }\n}\n`);
write(join(dir("Bloccato"), "Bloccato.csproj"), csproj());
write(join(dir("Bloccato"), "Program.cs"), "Thread.Sleep(Timeout.Infinite);\n");
write(join(dir("Vecchio"), "global.json"), `{ "sdk": { "version": "7.0.100", "rollForward": "disable" } }\n`);
write(join(dir("Vecchio"), "Vecchio.csproj"), csproj("", false));
write(join(dir("Classico"), "Classico.csproj"), `<?xml version="1.0" encoding="utf-8"?>
<Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003">
  <Import Project="$(MSBuildExtensionsPath)\\$(MSBuildToolsVersion)\\Microsoft.Common.props" Condition="Exists('$(MSBuildExtensionsPath)\\$(MSBuildToolsVersion)\\Microsoft.Common.props')" />
  <PropertyGroup><OutputType>Library</OutputType><AssemblyName>Classico</AssemblyName><TargetFrameworkVersion>v4.8</TargetFrameworkVersion>
    <Configuration Condition=" '$(Configuration)' == '' ">Debug</Configuration><OutputPath>bin\\$(Configuration)\\</OutputPath></PropertyGroup>
  <ItemGroup><Compile Include="Classe.cs" /></ItemGroup>
  <Import Project="$(MSBuildToolsPath)\\Microsoft.CSharp.targets" />
</Project>
`);
write(join(dir("Classico"), "Classe.cs"), "namespace Classico { public class Classe { } }\n");
// Più righe di quelle che si tengono (REQ-330).
write(join(dir("Lungo"), "Lungo.csproj"), csproj(`<Target Name="Righe" BeforeTargets="Build"><Exec Command="for /l %%i in (1,1,50100) do @echo riga %%i" StandardOutputImportance="high" /></Target>`, false));
// Due soluzioni nella stessa cartella: due progetti distinti; la prima compila a lungo.
write(join(dir("Gemelle"), "Prima.slnx"), `<Solution><Project Path="Prima/Prima.csproj" /></Solution>\n`);
write(join(dir("Gemelle"), "Prima/Prima.csproj"), csproj(`<Target Name="Attesa" BeforeTargets="Build"><Exec Command="ping -n 31 127.0.0.1 &gt; nul" /></Target>`, false));
write(join(dir("Gemelle"), "Seconda.slnx"), `<Solution><Project Path="Seconda/Seconda.csproj" /></Solution>\n`);
write(join(dir("Gemelle"), "Seconda/Seconda.csproj"), csproj("", false));
// SDK mancante: un `dotnet` senza SDK, primo nel PATH.
const fake = dir("finto-dotnet");
mkdirSync(fake);
copyFileSync(join(process.env.ProgramFiles, "dotnet", "dotnet.exe"), join(fake, "dotnet.exe"));

const projects = ["Officina", "Note", "Doppio", "Lento", "Avvisi", "Bloccato", "Vecchio", "Classico", "Lungo", "Gemelle\\Prima.slnx", "Gemelle\\Seconda.slnx"].map(dir);
let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const ps = (command) => execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();

const helpers = `
  window.qs = (s) => document.querySelector(s);
  window.names = (s) => [...document.querySelectorAll(s)].map((n) => n.textContent);
  window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));
  window.bar = () => qs("#status").textContent;
  window.activeTab = () => qs("#tabs .tab.on .name")?.textContent ?? "";
  window.problems = () => [...document.querySelectorAll("#build .problem")];
  window.visibleProblems = () => problems().filter((p) => p.offsetParent);
  window.cmOf = (sel) => { const c = qs(sel + " .cm-content"); return c.cmTile?.view ?? c.cmView.view; };
  window.buildPage = (project, line = 0, from = 0) => window.__TAURI_INTERNALS__.invoke("build_state", { project, line, from });
  window.output = () => cmOf("#build .output").state.doc.toString();
  window.alertTitle = () => qs("#alert:not([hidden]) .title")?.textContent ?? "";
  window.compileButton = () => qs("#runbar button[aria-label=Compila]");
  window.stopButton = () => qs("#runbar button[aria-label=Ferma]");
  window.counts = () => names("#build .bar button").join();
  window.tabNames = () => names("#tabs .tab .name");
  window.press = (key) => document.activeElement.dispatchEvent(new KeyboardEvent("keydown", { key, code: key, ctrlKey: true, bubbles: true, cancelable: true }));
  // REQ-416: dal tasto alla barra di stato con l'esito, misurati nella pagina.
  window.timing = { start: 0, end: 0 };
  addEventListener("keydown", (e) => { if (e.key === "F9" && e.ctrlKey) timing = { start: performance.now(), end: 0 }; }, true);
  new MutationObserver(() => { if (timing.start && !timing.end && /^Compilazione (riuscita|non riuscita)/.test(bar())) timing.end = performance.now(); }).observe(qs("#status"), { childList: true, subtree: true, characterData: true });
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

/** Tasto funzione con Ctrl, come premuto dall'utente. */
const fkey = async (cdp, k, vk) => {
  for (const type of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, modifiers: 2, key: k, code: k, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk });
};
const mouse = async (cdp, x, y, button = "left") => {
  for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, x, y, button, clickCount: 1 });
};
const center = (js, expr) => js(`(() => { const r = (${expr}).getBoundingClientRect(); return [r.x + Math.min(r.width / 2, 30), r.y + r.height / 2]; })()`);

const switchProject = async (js, until, name) => {
  await js(`qs("#btn-project").click()`);
  await until(`!!byText("#projects:popover-open .project .name", ${JSON.stringify(name)})`);
  await js(`byText("#projects .project .name", ${JSON.stringify(name)}).closest(".project").click()`);
  await until(`activeTab() === ${JSON.stringify(name)} && !!qs("#tree .row")`);
};

let locker;
try {
  // Il programma bloccato gira fuori da Fantino, come se l'avesse aperto l'utente (REQ-340).
  execFileSync("dotnet", ["build", join(dir("Bloccato"), "Bloccato.csproj")], { env, stdio: "ignore" });
  locker = spawn(join(dir("Bloccato"), "bin", "Debug", tfm, "Bloccato.exe"), [], { stdio: "ignore" });

  await launchApp({ repo: dir("Officina"), out, recent: projects, data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    const switchTo = (name) => switchProject(js, until, name);
    /** Come `until`, ma per attese lunghe come una compilazione. */
    const wait = async (expr, ms = 180000, step = 100) => {
      for (const end = performance.now() + ms; performance.now() < end; await sleep(step)) if (await js(expr)) return;
      throw new Error("attesa scaduta: " + expr);
    };
    const finished = (prefix = "Compilazione ") => wait(`bar().startsWith(${JSON.stringify(prefix)}) && !bar().includes("in corso") && qs("#buildop").hidden`);

    // Barra e menu
    await until(`activeTab() === "Officina"`);
    check("REQ-321 barra di esecuzione con «Compila» e «Ferma»", await js(`!qs("#runbar").hidden && !compileButton().disabled && stopButton().disabled`));
    check("REQ-321 suggerimenti con la scorciatoia", (await js(`compileButton().parentElement.title + "|" + stopButton().parentElement.title`)) === "Compila (Ctrl+F9)|Ferma (Ctrl+F2)");
    await js(`qs("#btn-menu").click()`);
    check("REQ-325 menu «Esegui» dopo «Git»", (await js(`names("#menubar button").join()`)).includes("Git,Esegui,Progetti recenti"));
    await js(`byText("#menubar button", "Esegui").click()`);
    check("REQ-325 voci «Compila» (Ctrl+F9) e «Ferma» (Ctrl+F2)", (await js(`names("#menu button").join("|")`)) === "CompilaCtrl+F9|AvviaMaiusc+F10|Avvia con debuggerMaiusc+F9|FermaCtrl+F2|Avvia...Alt+Maiusc+F10|Avvia con debugger...Alt+Maiusc+F9|Modifica configurazioni...", await js(`names("#menu button").join("|")`));
    await js(`byText("#menubar button", "Visualizza").click()`);
    check("REQ-325 «Compilazione» in «Visualizza»", (await js(`names("#menu button span:first-child").join()`)).includes("Git,Compilazione"));
    await key("Escape");

    // REQ-317: il testo non salvato si salva prima di compilare; l'errore compare nell'elenco.
    await until(`!!qs("#tree .row")`);
    await js(`qs("#btn-expand").click()`);
    await until(`!![...document.querySelectorAll("#tree .row")].find((r) => r.textContent.includes("Program.cs"))`);
    await js(`[...document.querySelectorAll("#tree .row")].find((r) => r.textContent.includes("Program.cs")).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`qs(".ftab.on .name")?.textContent === "Program.cs"`);
    await js(`qs("#editor .cm-content").focus()`);
    await key("End", { ctrl: true });
    await type("Console.WriteLine(Inesistente);");
    await fkey(cdp, "F9", 120);
    await until(`!qs("#buildop").hidden`);
    check("REQ-334 barra di stato durante la compilazione", /^Compilazione in corso\.\.\. \d+ s$/.test(await js(`qs("#buildop .text").textContent`)));
    check("REQ-318 segno sulla scheda del progetto", await js(`qs("#tabs .tab.on .spin")?.title === "Compilazione in corso"`));
    check("REQ-315 «Compila» disattivato durante la compilazione", await js(`compileButton().disabled && compileButton().parentElement.title === "È in corso una compilazione" && !stopButton().disabled`));
    await finished();
    check("REQ-334 esito con errori e avvisi", (await js(`bar()`)) === "Compilazione non riuscita: 1 errore, 1 avviso", await js(`bar()`));
    check("REQ-334 si apre il pannello senza togliere lo stato attivo", await js(`!qs("#build").hidden && qs("#strip-build").classList.contains("on") && !!document.activeElement.closest("#editor")`));
    check("REQ-335 prima riga: cosa, strumento e ora", new RegExp(`^Officina\\.slnx · \\.NET SDK ${sdk.replaceAll(".", "\\.")} · \\d\\d:\\d\\d:\\d\\d`).test(await js(`output().split("\\n")[0]`)), JSON.stringify(await js(`output().slice(0, 300)`)));
    const rows = await js(`problems().map((p) => [...p.children].map((c) => c.textContent).join("|"))`);
    check("REQ-336 righe nell'ordine, una volta sola", rows.length === 2 && rows[0].includes("CS0168") && rows[1].includes("CS0103"), JSON.stringify(rows));
    check("REQ-336 messaggio, codice, file con riga e colonna, progetto", rows[1].includes("|CS0103|Program.cs riga 2, colonna 19|Officina.App"), rows[1]);
    check("REQ-336 icona rossa e gialla, percorso completo nel suggerimento", await js(`problems()[1].classList.contains("error") && problems()[0].classList.contains("warning") && problems()[1].title.endsWith("Program.cs") && problems()[1].title.includes("Officina App")`));
    check("REQ-335 pulsanti «Errori 1» e «Avvisi 1»", (await js(`names("#build .bar button").join()`)) === "Errori 1,Avvisi 1");
    await shot("compilazione-errori");

    // REQ-337: clic su una riga, frecce, Invio.
    await js(`qs("#editor .cm-content").focus()`);
    await key("Home", { ctrl: true });
    let at = await center(js, `problems()[1]`);
    await mouse(cdp, at[0], at[1]);
    await until(`qs(".ftab.on .name")?.textContent === "Program.cs"`);
    await sleep(200);
    const cursor = await js(`(() => { const c = qs("#editor .cm-content"); const v = c.cmTile?.view ?? c.cmView.view; const p = v.state.selection.main.head; const l = v.state.doc.lineAt(p); return [l.number, p - l.from + 1]; })()`);
    check("REQ-337 il clic apre il file alla riga e colonna", cursor[0] === 2 && cursor[1] === 19, JSON.stringify(cursor));
    check("REQ-337 lo stato attivo resta nell'elenco", await js(`document.activeElement === qs("#build .list")`));
    await key("ArrowUp");
    check("REQ-337 le frecce passano alle altre righe", await js(`problems()[0].classList.contains("sel")`));
    await key("Enter");
    await until(`qs(".ftab.on .name")?.textContent === "Totali.cs"`);
    check("REQ-337 Invio apre il file e porta lì lo stato attivo", await js(`!!document.activeElement.closest("#editor")`));
    check("REQ-48 l'albero mostra il file aperto", await js(`!!qs("#tree .row.sel")?.textContent.includes("Totali.cs")`));

    // REQ-335: «Errori» e «Avvisi» nascondono e mostrano.
    await js(`byText("#build .bar button", "Avvisi").click()`);
    check("REQ-335 «Avvisi» nasconde gli avvisi", (await js(`visibleProblems().length`)) === 1 && await js(`visibleProblems()[0].classList.contains("error")`));
    await js(`byText("#build .bar button", "Avvisi").click()`);
    check("REQ-335 e li rimostra", (await js(`visibleProblems().length`)) === 2);

    // REQ-332: collegamento nell'output.
    const link = `[...document.querySelectorAll("#build .cm-link")].find((l) => l.textContent.endsWith("Totali.cs(7,13)"))`;
    await until(`!!${link}`);
    at = await center(js, link);
    await js(`qs("#editor .cm-content").focus()`);
    await js(`[...document.querySelectorAll(".ftab")].find((t) => t.textContent.includes("Program.cs")).click()`);
    await until(`qs(".ftab.on .name")?.textContent === "Program.cs"`);
    await mouse(cdp, at[0], at[1]);
    await until(`qs(".ftab.on .name")?.textContent === "Totali.cs"`);
    check("REQ-332 un clic su un percorso con posizione apre il file", true);

    // REQ-329: menu, Ctrl+F senza sostituzione, Pulisci.
    await js(`qs("#build .output .cm-content").focus()`);
    await key("f", { ctrl: true });
    await until(`!!qs("#build .cm-find")`);
    check("REQ-329 Ctrl+F cerca nell'output, senza sostituzione", await js(`qs("#build .cm-find .row:nth-child(2)").hidden && !qs("#editor .cm-find")`));
    await key("Escape");
    at = await js(`(() => { const r = qs("#build .output").getBoundingClientRect(); return [r.x + 40, r.y + r.height / 2]; })()`);
    await mouse(cdp, at[0], at[1], "right");
    await until(`!!qs("#menu:popover-open")`);
    check("REQ-329 menu con Copia, Seleziona tutto e Pulisci", (await js(`names("#menu button span:first-child").join()`)) === "Copia,Seleziona tutto,Pulisci", await js(`names("#menu button span:first-child").join() + " @ " + document.elementFromPoint(${at[0]}, ${at[1]})?.outerHTML.slice(0, 120)`));
    await js(`byText("#menu button", "Pulisci").click()`);
    check("REQ-329 «Pulisci» svuota l'output e lascia l'elenco", (await js(`output().trim()`)) === "" && (await js(`problems().length`)) === 2);
    await js(`qs("#editor .cm-content").focus()`);

    // REQ-326, REQ-327: un pannello alla volta, Esc torna al file.
    await key("9", { alt: true });
    check("REQ-326 aprendo il pannello Git la Compilazione lascia il posto", await js(`!qs("#history").hidden && qs("#build").hidden`));
    await js(`qs("#strip-build").click()`);
    check("REQ-326 e viceversa", await js(`qs("#history").hidden && !qs("#build").hidden && document.activeElement === qs("#build .list")`));
    await key("Escape");
    check("REQ-327 Esc nel pannello torna al file senza chiuderlo", await js(`!qs("#build").hidden && !!document.activeElement.closest("#editor")`));

    // Corretto l'errore, la compilazione riesce.
    write(join(dir("Officina"), "src/Officina App/Program.cs"), "Console.WriteLine(new Officina.Lib.Totali().Somma());\n");
    await sleep(500);
    await fkey(cdp, "F9", 120);
    await finished("Compilazione riuscita");
    check("REQ-334 esito riuscito", /^Compilazione riuscita in \d+,\d s(: \d+ avvis[oi])?$/.test(await js(`bar()`)), await js(`bar()`));
    check("REQ-335 i contatori ripartono da zero con la nuova compilazione", (await js(`counts()`)).startsWith("Errori 0,"), await js(`counts()`));

    // REQ-317, REQ-339: «Ferma» mentre si salva prima di compilare: si salva, ma la compilazione non parte.
    const before = await js(`output().split("\\n")[0]`);
    await js(`qs("#editor .cm-content").focus()`);
    await key("End", { ctrl: true });
    await type("// fermata durante il salvataggio");
    await js(`press("F9"); press("F2")`);
    await wait(`bar() === "Compilazione fermata" && qs("#buildop").hidden`, 20000);
    await sleep(1500);
    check("REQ-339 «Ferma» durante il salvataggio: la compilazione non parte", (await js(`output().split("\\n")[0]`)) === before && (await js(`bar()`)) === "Compilazione fermata", await js(`output().split("\\n")[0]`));
    check("REQ-317 il file si salva lo stesso", readFileSync(join(dir("Officina"), "src/Officina.Lib/Totali.cs"), "utf8").includes("fermata durante il salvataggio"));
    // REQ-416: tre compilazioni da Fantino e tre da terminale, alternate, della stessa soluzione con i due progetti
    // da ricompilare ogni volta.
    const terminal = [], inside = [], clock = [];
    const touch = (n) => {
      write(join(dir("Officina"), "src/Officina App/Program.cs"), `Console.WriteLine(new Officina.Lib.Totali().Somma()); // ${n}\n`);
      write(join(dir("Officina"), "src/Officina.Lib/Totali.cs"), `namespace Officina.Lib;\n\npublic class Totali\n{\n    public int Somma() => ${n};\n}\n`);
    };
    // Si confrontano i tempi completi, dal comando alla fine, misurati allo stesso modo: in Fantino dal tasto alla barra di
    // stato, nella pagina; da terminale dall'avvio di `dotnet build` alla sua uscita. Il tempo della sola compilazione
    // in Fantino resta come misura in più.
    // Dal terminale come lo farebbe l'utente: dalla cartella del progetto, e deve riuscire.
    const run = () => new Promise((done, fail) => {
      const t = performance.now();
      spawn("dotnet", ["build", join(dir("Officina"), "Officina.slnx"), "-c", "Debug"], { cwd: dir("Officina"), env, stdio: "ignore" })
        .on("error", fail)
        .on("exit", (code) => (code === 0 ? done(performance.now() - t) : fail(new Error(`dotnet build dal terminale: codice ${code}`))));
    });
    for (let i = 0; i < 3; i++) {
      touch(i * 2);
      terminal.push(await run());
      touch(i * 2 + 1);
      await sleep(400);
      await fkey(cdp, "F9", 120);
      await wait(`timing.end > 0`, 120000, 50);
      clock.push(await js(`timing.end - timing.start`));
      inside.push(Number((await js(`bar()`)).match(/in (\d+,\d) s/)[1].replace(",", ".")) * 1000);
      await wait(`qs("#buildop").hidden`, 10000, 50);
    }
    // Il tempo migliore di ciascuno: il meno toccato dagli altri programmi del PC.
    const best = (l) => Math.min(...l);
    const detail = `Fantino ${clock.map(Math.round).join(", ")} ms (compilazione ${inside.map(Math.round).join(", ")}), terminale ${terminal.map(Math.round).join(", ")} ms`;
    check("REQ-416 non più del 10% in più del terminale", best(clock) <= best(terminal) * 1.1, detail);
    console.log(`     durata: ${detail}`);
    await shot("compilazione-riuscita");

    // REQ-310: progetto senza .NET.
    await switchTo("Note");
    check("REQ-310 senza .NET la barra non compare", await js(`qs("#runbar").hidden`));
    await fkey(cdp, "F9", 120);
    await sleep(300);
    check("REQ-310 Ctrl+F9 non ha effetto", await js(`qs("#buildop").hidden && !bar().startsWith("Compilazione")`));
    await js(`qs("#btn-menu").click(); byText("#menubar button", "Esegui").click()`);
    check("REQ-310 voci disattivate con il motivo", await js(`[...document.querySelectorAll("#menu button")].every((b) => b.disabled && b.title === "Il progetto non contiene progetti .NET")`));
    await key("Escape");
    check("REQ-328 il pannello mostra il progetto attivo", (await js(`qs("#build .none").hidden`)) === false && (await js(`problems().length`)) === 0);
    // REQ-310, REQ-333: un progetto .NET aggiunto dall'esterno fa comparire la barra, toglierlo la nasconde.
    write(join(dir("Note"), "Nuovo.csproj"), csproj("", false));
    await wait(`!qs("#runbar").hidden && !compileButton().disabled`, 15000);
    check("REQ-310 la barra segue i progetti aggiunti nella cartella", true);
    rmSync(join(dir("Note"), "Nuovo.csproj"));
    await wait(`qs("#runbar").hidden`, 15000);
    check("REQ-310 e quelli tolti", true);

    // REQ-333: cartella con più progetti .NET.
    await switchTo("Doppio");
    check("REQ-333 più progetti senza configurazione: «Compila» disattivato", await js(`compileButton().disabled && compileButton().parentElement.title === "La cartella contiene più progetti .NET: crea una configurazione"`));

    // Due soluzioni nella stessa cartella sono due progetti: compilazione, segno, pannello e conferme sono di ciascuna.
    await switchTo("Prima");
    await fkey(cdp, "F9", 120);
    await until(`!qs("#buildop").hidden`);
    await switchTo("Seconda");
    check("REQ-315 nell'altra soluzione della stessa cartella si può compilare", await js(`!compileButton().disabled && stopButton().disabled && qs("#buildop").hidden`), await js(`compileButton().parentElement.title`));
    check("REQ-318 il segno è solo sulla scheda della soluzione che compila", await js(`!qs("#tabs .tab.on .spin") && [...document.querySelectorAll("#tabs .tab")].some((t) => t.textContent.includes("Prima") && t.querySelector(".spin.step"))`));
    await sleep(1500);
    check("REQ-328 il pannello non mostra la compilazione dell'altra soluzione", await js(`!qs("#build .none").hidden && !output().includes("Prima")`), JSON.stringify(await js(`output().slice(0, 200)`)));
    // Chiudendo l'altra soluzione resta solo la conferma di sempre, non quella della compilazione.
    await js(`[...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes("Seconda")).querySelector("button").click()`);
    await wait(`!!qs("dialog.confirm[open]")`, 10000);
    const asked = await js(`qs("dialog.confirm .title").textContent`);
    await js(`byText("dialog.confirm button", "Chiudi")?.click()`);
    await wait(`!tabNames().includes("Seconda")`, 10000);
    check("REQ-319 chiudendo l'altra soluzione non si chiede di fermare la compilazione", asked === "Chiudere il progetto Seconda?", asked);
    await switchTo("Prima");
    await js(`stopButton().click()`);
    await finished();
    check("REQ-339 «Ferma» nella soluzione che compila", (await js(`bar()`)) === "Compilazione fermata", await js(`bar()`));

    // La scelta dell'SDK cambia anche a Fantino aperto. L'avviso segue la soluzione, non la cartella.
    const global = join(dir("Gemelle"), "global.json");
    write(global, readFileSync(join(dir("Vecchio"), "global.json")));
    await fkey(cdp, "F9", 120);
    await until(`alertTitle().includes("global.json")`);
    await switchTo("Seconda");
    check("REQ-313 l'altra soluzione non eredita l'avviso del global.json", await js(`!alertTitle()`));
    await switchTo("Prima");
    check("REQ-313 tornando alla prima soluzione si ritrova l'avviso", await js(`alertTitle().includes("global.json")`));
    rmSync(global);

    // La scheda non più apribile viene tolta anche senza passare dal comando «Chiudi».
    const firstPath = join(dir("Gemelle"), "Prima.slnx");
    const solution = readFileSync(firstPath);
    const state = `buildPage(${JSON.stringify(firstPath)})`;
    check("REQ-328 la prima soluzione ha un output da dimenticare", (await js(state)).lines.lines.length > 0);
    await switchTo("Seconda");
    rmSync(firstPath);
    await js(`byText("#tabs .tab .name", "Prima").click()`);
    await until(`!tabNames().includes("Prima")`);
    check("REQ-328 la scheda non più apribile perde il suo output", (await js(state)).build === 0);
    write(firstPath, solution);

    // REQ-339: «Ferma» durante una compilazione lunga, con i processi partiti per essa.
    await switchTo("Lento");
    await fkey(cdp, "F9", 120);
    await until(`!qs("#buildop").hidden`);
    let pings = "";
    for (let i = 0; i < 100 && !pings; i++) {
      pings = ps(`(Get-CimInstance Win32_Process -Filter "Name='PING.EXE'" | Where-Object { $_.CommandLine -like '*-n 61 127.0.0.1*' }).ProcessId`);
      if (!pings) await sleep(200);
    }
    check("REQ-339 la compilazione ha avviato il suo comando lungo", !!pings);
    // REQ-319: chiudendo il progetto si chiede prima di fermare la compilazione.
    await js(`[...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes("Lento")).querySelector("button").click()`);
    await until(`!!qs("dialog.confirm[open]")`);
    check("REQ-319 conferma alla chiusura del progetto", (await js(`qs("dialog.confirm .title").textContent + "|" + names("dialog.confirm button").join()`)) === "Nel progetto Lento è in corso una compilazione|Ferma e chiudi,Annulla", await js(`qs("dialog.confirm").textContent`));
    await shot("compilazione-chiusura");
    await js(`byText("dialog.confirm button", "Annulla").click()`);
    await sleep(200);
    check("REQ-319 «Annulla» lascia il progetto e la compilazione", (await js(`activeTab()`)) === "Lento" && await js(`!qs("#buildop").hidden`));
    rmSync(join(dir("Lento"), "Lento.csproj"));
    await until(`!names("#tree .row").some((t) => t.includes("Lento.csproj")) && compileButton().parentElement.title === "Compila (Ctrl+F9)"`);
    check("REQ-321 «Ferma» resta disponibile senza il .csproj", await js(`!qs("#runbar").hidden && !stopButton().disabled`));
    const stopAt = performance.now();
    await fkey(cdp, "F2", 113);
    await finished();
    check("REQ-339 Ctrl+F2 interrompe la compilazione senza il .csproj", (await js(`bar()`)) === "Compilazione fermata" && performance.now() - stopAt < 5000, `${await js(`bar()`)} in ${Math.round(performance.now() - stopAt)} ms`);
    await sleep(500);
    const left = ps(`(Get-CimInstance Win32_Process -Filter "Name='PING.EXE'" | Where-Object { $_.CommandLine -like '*-n 61 127.0.0.1*' }).ProcessId`);
    check("REQ-339 i processi partiti per la compilazione sono terminati", !left, left);
    check("REQ-339 Ctrl+F2 non fa nulla senza compilazione", await js(`stopButton().disabled`));

    // REQ-415, REQ-413: 5.000 avvisi; l'interfaccia resta pronta durante la compilazione.
    await switchTo("Avvisi");
    await js(`window.longest = 0; new PerformanceObserver((l) => { for (const e of l.getEntries()) longest = Math.max(longest, e.duration); }).observe({ entryTypes: ["longtask"] })`);
    await fkey(cdp, "F9", 120);
    await until(`!qs("#buildop").hidden`);
    await finished();
    await wait(`problems().length >= 5000`);
    check("REQ-415 5.000 avvisi nell'elenco", (await js(`problems().length`)) === 5000 && (await js(`byText("#build .bar button", "Avvisi").textContent`)) === "Avvisi 5000");
    const toggle = await js(`(() => { const b = byText("#build .bar button", "Avvisi"); const t = performance.now(); b.click(); qs("#build .list").getBoundingClientRect(); document.body.offsetHeight; const a = performance.now() - t; const t2 = performance.now(); b.click(); document.body.offsetHeight; return [a, performance.now() - t2]; })()`);
    check("REQ-415 «Avvisi» aggiorna l'elenco entro 0,5 s", Math.max(...toggle) < 500, toggle.map(Math.round).join(", ") + " ms");
    const scroll = `new Promise((done) => { const l = qs("#build .list"); const times = []; let last = performance.now(); const step = () => { const now = performance.now(); times.push(Math.round(now - last)); last = now; l.scrollTop += 120; if (times.length < 60) requestAnimationFrame(step); else done(times); }; requestAnimationFrame(step); })`;
    const times = await js(scroll);
    console.log("     fotogrammi:", times.join(" "));
    const frames = Math.max(...times.slice(1));
    // Uno scatto è un fotogramma molto più lungo degli altri; su un PC carico tutti i fotogrammi si allungano.
    const usual = [...times.slice(1)].sort((a, b) => a - b)[Math.floor(times.length / 2)];
    check("REQ-415 lo scorrimento dell'elenco non scatta", frames <= Math.max(50, usual * 2.5), `fotogramma più lungo ${Math.round(frames)} ms, di solito ${usual} ms`);
    const longest = await js(`longest`);
    check("REQ-413 nessun blocco lungo dell'interfaccia durante la compilazione", longest < 200, `${Math.round(longest)} ms`);
    console.log(`     5.000 avvisi: filtro ${toggle.map(Math.round).join(" e ")} ms, fotogramma più lungo ${Math.round(frames)} ms, blocco più lungo ${Math.round(longest)} ms`);
    await shot("compilazione-avvisi");
    const maxPage = await js(`(async () => {
      let line = 0, from = 0, largest = 0;
      for (;;) {
        const page = await buildPage(qs("#tabs .tab.on").title, line, from);
        largest = Math.max(largest, new TextEncoder().encode(JSON.stringify(page)).length);
        if (!page.more) return from === 0 ? 0 : largest;
        if (!page.lines.lines.length && !page.diagnostics.length) throw new Error("Pagina vuota");
        line = page.lines.start + page.lines.lines.length;
        from += page.diagnostics.length;
      }
    })()`);
    check("REQ-413 lo stato arriva in più pagine da 256 KB al massimo", maxPage > 0 && maxPage <= 256 * 1024, maxPage);
    const lastLine = await js(`output().split("\\n").at(-1)`);
    await switchTo("Note");
    await switchTo("Avvisi");
    await wait(`problems().length === 5000 && output().split("\\n").at(-1) === ${JSON.stringify(lastLine)}`, 20000);
    check("REQ-328 ripristinati a pagine i 5.000 avvisi e l'output", true);

    // REQ-340: file di output usati da un altro programma.
    await switchTo("Bloccato");
    write(join(dir("Bloccato"), "Program.cs"), "Thread.Sleep(Timeout.Infinite); // cambiato\n");
    await fkey(cdp, "F9", 120);
    await until(`!qs("#buildop").hidden`);
    for (let i = 0; i < 120 && !(await js(`!!alertTitle()`)); i++) await sleep(500);
    check("REQ-340 riquadro dei file usati da un altro programma", (await js(`alertTitle()`)) === "Compilazione non riuscita: alcuni file di output sono usati da un altro programma", await js(`alertTitle()`));
    const items = await js(`names("#alert .item").join()`);
    check("REQ-340 elenca i programmi indicati da MSBuild", items.includes(`Bloccato (PID ${locker.pid})`), items);
    check("REQ-340 Fantino non chiude quei programmi", locker.exitCode === null);
    await shot("compilazione-bloccati");
    locker.kill();

    // REQ-313: global.json con un .NET SDK non installato.
    await switchTo("Vecchio");
    await fkey(cdp, "F9", 120);
    await wait(`!!alertTitle()`);
    check("REQ-313 riquadro del global.json", (await js(`alertTitle()`)) === "La soluzione chiede il .NET SDK 7.0.100 (global.json), che non è installato", await js(`alertTitle()`));
    check("REQ-313 pulsanti «Scarica .NET SDK» e «Dettagli»", (await js(`names("#alert .actions button").join()`)) === "Scarica .NET SDK,Dettagli");
    await js(`byText("#alert .actions button", "Dettagli").click()`);
    check("REQ-313 «Dettagli» mostra il testo di dotnet", (await js(`qs("dialog.details textarea").value`)).includes("7.0.100"));
    await shot("compilazione-global-json");
    await js(`byText("dialog.details button", "Chiudi").click()`);

    // REQ-330: oltre 50.000 righe la prima dice quante se ne sono tolte, anche tornando al progetto.
    await switchTo("Lungo");
    await fkey(cdp, "F9", 120);
    await until(`!qs("#buildop").hidden`);
    await finished();
    const head = /^Righe precedenti tolte: \d+$/;
    check("REQ-330 la prima riga dice quante righe si sono tolte", head.test(await js(`output().split("\\n")[0]`)), await js(`output().split("\\n")[0]`));
    await switchTo("Note");
    await switchTo("Lungo");
    await wait(`cmOf("#build .output").state.doc.lines === 50001`, 15000);
    check("REQ-330 e lo dice anche tornando al progetto", head.test(await js(`output().split("\\n")[0]`)) && (await js(`cmOf("#build .output").state.doc.lines`)) === 50001, await js(`output().split("\\n")[0] + " / " + cmOf("#build .output").state.doc.lines`));

    // REQ-314: progetto classico con MSBuild di Visual Studio, se c'è.
    await switchTo("Classico");
    await fkey(cdp, "F9", 120);
    await wait(`!qs("#buildop").hidden || !!alertTitle()`);
    await finished();
    const first = await js(`output().split("\\n")[0]`);
    const vs = ps(`$w = "\${env:ProgramFiles(x86)}\\Microsoft Visual Studio\\Installer\\vswhere.exe"; if (Test-Path $w) { & $w -latest -products * -requires Microsoft.Component.MSBuild -property installationPath }`);
    check("REQ-314 progetto classico compilato con " + (vs ? "MSBuild di Visual Studio" : "dotnet build"), vs ? first.startsWith("Classico.csproj · MSBuild ") : first.startsWith("Classico.csproj · .NET SDK"), first);
    console.log(`     classico: ${await js(`bar()`)}`);
    check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  });

  // REQ-312: .NET SDK non trovato.
  process.env.PATH = `${fake};${process.env.PATH}`;
  await launchApp({ repo: join(dir("Gemelle"), "Prima.slnx"), out, recent: projects, data: join(base, "dati2") }, async ({ js, until, cdp, shot }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    await until(`activeTab() === "Prima" && !qs("#runbar").hidden && !compileButton().disabled`);
    await js(`compileButton().click()`);
    await until(`!!alertTitle()`);
    check("REQ-312 riquadro dell'SDK mancante", (await js(`alertTitle()`)) === ".NET SDK non trovato: installalo per compilare e avviare", await js(`alertTitle()`));
    check("REQ-312 pulsante «Scarica .NET SDK»", (await js(`names("#alert .actions button").join()`)) === "Scarica .NET SDK");
    check("REQ-312 la compilazione non parte", await js(`qs("#buildop").hidden && !compileButton().disabled`));
    await shot("compilazione-sdk-mancante");
    await switchProject(js, until, "Seconda");
    check("REQ-312 l'altra soluzione non eredita l'avviso dell'SDK", await js(`!alertTitle()`));
    await switchProject(js, until, "Prima");
    check("REQ-312 l'avviso dell'SDK resta nella prima soluzione", await js(`alertTitle().includes("SDK non trovato")`));
  });
} catch (e) {
  failed++;
  console.log("NO   prova interrotta:", e.message);
} finally {
  locker?.kill();
  await sleep(500);
  rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
console.log(failed ? `${failed} controlli non riusciti` : "tutto bene");
process.exit(failed ? 1 : 0);
