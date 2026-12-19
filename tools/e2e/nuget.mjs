// Prova dal vivo del pannello NuGet (fase 4, blocco 1: REQ-430 - REQ-462, REQ-481, REQ-495): pacchetti installati,
// aggiornabili, vulnerabili, deprecati e transitivi, proprietà e condizioni, packages.config, feed, richiesta di
// accesso di un gestore delle credenziali, «Restore», «Annulla», esclusione con la compilazione e conferma alla
// chiusura. Windows e Linux, con il .NET SDK installato; pacchetti di prova creati con `dotnet pack` e serviti da un feed
// finto avviato dalla prova, senza nuget.org né credenziali vere.
// Uso: node tools/e2e/nuget.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";
import { buildPlugin, startFeed } from "./nuget-feed.mjs";

const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-nuget-")));
const out = process.env.FANTINO_SHOTS ?? base;
// Cartella dei pacchetti e cache separate: niente pacchetti dell'utente, tutto arriva dal feed finto.
const vars = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off", NUGET_PACKAGES: join(base, "pacchetti-globali"), NUGET_HTTP_CACHE_PATH: join(base, "cache-http") };
const sdk = execFileSync("dotnet", ["--version"], { encoding: "utf8", env: vars, cwd: base }).trim();
const major = sdk.split(".")[0];
const tfm = `net${major}.0`;
const windows = process.platform === "win32";
// Secondo framework dell'app: su Linux il targeting pack di `-windows` va scaricato da nuget.org, che la prova non usa,
// mentre `-browser` compila senza nessun feed (netstandard2.1 non ha il targeting pack nella distribuzione di Ubuntu).
const tfm2 = windows ? `${tfm}-windows` : `${tfm}-browser`;
// Condizioni dei riferimenti per framework. Il .NET SDK 10.0.1xx non elenca i pacchetti di un progetto con un framework
// di piattaforma e condizioni su TargetFramework (con il 10.0.300 sì): su Linux, dove c'è spesso quel .NET SDK, le
// condizioni usano la piattaforma.
const only = (fw) => windows ? `'$(TargetFramework)' == '${fw}'` : `'$(TargetPlatformIdentifier)' == '${fw === tfm ? "" : "browser"}'`;
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
const dir = (name) => join(base, name);
let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

// Pacchetti di prova: Beta dipende da Zeta, che arriva come transitivo; Delta 1.0.0 da Kappa, transitivo nell'app e
// diretto nella libreria.
const packages = [["Alfa", "1.0.0"], ["Alfa", "1.1.0"], ["Alfa", "2.0.0-beta.1"], ["Beta", "1.0.0", "Zeta"], ["Gamma", "1.0.0"], ["Gamma", "1.2.0"], ["Delta", "1.0.0", "Kappa"], ["Delta", "1.5.0"], ["Zeta", "1.0.0"], ["Kappa", "1.0.0"], ["Kappa", "1.1.0"]];
const feed = dir("feed");
// I pacchetti senza dipendenze si fanno in parallelo: su Linux NuGet vuole la cartella del feed già esistente.
mkdirSync(feed, { recursive: true });
const pack = ([id, version, dep]) => new Promise((ok, ko) => {
  const src = dir(`sorgenti/${id}-${version}`);
  write(join(src, `${id}.csproj`), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>${tfm}</TargetFramework><PackageId>${id}</PackageId><Version>${version}</Version><Authors>prova</Authors><NoWarn>NU5128</NoWarn></PropertyGroup>${dep ? `<ItemGroup><PackageReference Include="${dep}" Version="1.0.0" /></ItemGroup>` : ""}</Project>\n`);
  // Le dipendenze si risolvono dalla cartella dei pacchetti già fatti.
  write(join(src, "nuget.config"), `<configuration><packageSources><clear /><add key="feed" value="${feed}" /></packageSources></configuration>\n`);
  execFile("dotnet", ["pack", "-o", feed, "-v", "q", "-nologo"], { cwd: src, env: vars }, (e) => (e ? ko(e) : ok()));
});
await Promise.all(packages.filter((p) => !p[2]).map(pack));
await Promise.all(packages.filter((p) => p[2]).map(pack));
const plugin = buildPlugin(dir("gestore"), { major, vars });
const server = await startFeed(feed, {
  alfa: { "1.0.0": { vulnerable: 2, deprecated: { reasons: ["Legacy"], alternative: "Gamma" } } },
  zeta: { "1.0.0": { vulnerable: 1 } },
  kappa: { "1.0.0": { vulnerable: 1 } },
});
const url = (path) => `${server.base}${path}v3/index.json`;
// Indirizzo con utente, password e token, che Fantino non deve mostrare (REQ-432).
const secretUrl = url("/negato/").replace("http://", "http://utente:chiave@") + "?token=riservato";

// Soluzione con un'app su due framework, una libreria e un progetto classico con packages.config.
const shop = dir("Negozio");
write(join(shop, "nuget.config"), `<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <packageSources>
    <clear />
    <add key="pubblico" value="${url("/")}" allowInsecureConnections="true" />
    <add key="privato" value="${url("/privato/")}" allowInsecureConnections="true" />
    <add key="negato" value="${secretUrl}" allowInsecureConnections="true" />
    <add key="cartella" value="../feed" />
    <add key="assente" value="../non-esiste" />
    <add key="spento" value="${url("/spento/")}" allowInsecureConnections="true" />
  </packageSources>
  <disabledPackageSources><add key="spento" value="true" /></disabledPackageSources>
</configuration>
`);
write(join(shop, "Negozio.slnx"), `<Solution><Project Path="src/App/App.csproj" /><Project Path="src/Lib/Lib.csproj" /><Project Path="src/Classico/Classico.csproj" /></Solution>\n`);
write(join(shop, "src/App/Versions.props"), `<Project><PropertyGroup><DeltaVersion>1.0.0</DeltaVersion></PropertyGroup></Project>\n`);
write(join(shop, "src/App/App.csproj"), `<Project Sdk="Microsoft.NET.Sdk">
  <Import Project="Versions.props" />
  <PropertyGroup>
    <TargetFrameworks>${tfm};${tfm2}</TargetFrameworks>
    ${windows ? "<EnableWindowsTargeting>true</EnableWindowsTargeting>" : ""}
    <AlfaVersion>1.0.0</AlfaVersion>
    <NuGetAudit>false</NuGetAudit>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Alfa" Version="$(AlfaVersion)" />
    <PackageReference Include="Beta" Version="1.*" />
    <PackageReference Include="Delta" Version="$(DeltaVersion)" />
  </ItemGroup>
  <ItemGroup Condition="${only(tfm)}">
    <PackageReference Include="Gamma" Version="1.0.0" />
  </ItemGroup>
  <ItemGroup Condition="${only(tfm2)}">
    <PackageReference Include="Gamma" Version="1.2.0" />
  </ItemGroup>
</Project>
`);
write(join(shop, "src/Lib/Lib.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>${tfm}</TargetFramework><NuGetAudit>false</NuGetAudit></PropertyGroup>
  <ItemGroup><PackageReference Include="Alfa" Version="1.1.0" /><PackageReference Include="Kappa" Version="1.1.0" /></ItemGroup></Project>
`);
write(join(shop, "src/Classico/Classico.csproj"), `<?xml version="1.0" encoding="utf-8"?>
<Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003">
  <PropertyGroup><OutputType>Library</OutputType><AssemblyName>Classico</AssemblyName><TargetFrameworkVersion>v4.8</TargetFrameworkVersion></PropertyGroup>
  <ItemGroup><None Include="packages.config" /></ItemGroup>
</Project>
`);
write(join(shop, "src/Classico/packages.config"), `<?xml version="1.0" encoding="utf-8"?>\n<packages>\n  <package id="Vecchio.Json" version="12.0.3" targetFramework="net48" />\n</packages>\n`);
// Cartella senza soluzione con la mappatura delle origini.
write(join(dir("Mappato"), "nuget.config"), `<configuration><packageSources><clear /><add key="pubblico" value="${url("/")}" allowInsecureConnections="true" /></packageSources>
  <packageSourceMapping><packageSource key="pubblico"><package pattern="*" /></packageSource></packageSourceMapping></configuration>\n`);
write(join(dir("Mappato"), "Mappato.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>${tfm}</TargetFramework></PropertyGroup><ItemGroup><PackageReference Include="Gamma" Version="1.0.0" /></ItemGroup></Project>\n`);
// Un feed che non risponde per due minuti: «Annulla», esclusione con la compilazione, conferma alla chiusura.
write(join(dir("Lento"), "nuget.config"), `<configuration><packageSources><clear /><add key="lento" value="${url("/lento/")}" allowInsecureConnections="true" /></packageSources></configuration>\n`);
write(join(dir("Lento"), "Lento.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>${tfm}</TargetFramework></PropertyGroup><ItemGroup><PackageReference Include="Gamma" Version="1.0.0" /></ItemGroup></Project>\n`);
write(join(dir("Lento"), "Program.cs"), "System.Console.WriteLine(1);\n");
write(join(dir("Note"), "leggimi.txt"), "Nessun progetto .NET qui.\n");
// Il primo controllo aspetta la fine di una compilazione; il feed è una cartella scritta, su Windows, con le barre
// inverse, che NuGet su Linux non accetta.
write(join(dir("Attesa"), "nuget.config"), `<configuration><packageSources><clear /><add key="cartella" value="..${windows ? "\\" : "/"}feed" /></packageSources></configuration>\n`);
write(join(dir("Attesa"), "Attesa.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>${tfm}</TargetFramework></PropertyGroup><ItemGroup><PackageReference Include="Gamma" Version="1.*" /></ItemGroup></Project>\n`);
write(join(dir("Attesa"), "Uno.cs"), "public class Uno { }\n");

const projects = [join(shop, "Negozio.slnx"), dir("Mappato"), dir("Lento"), dir("Attesa"), dir("Note")];
const helpers = `
  window.qs = (s) => document.querySelector(s);
  window.names = (s) => [...document.querySelectorAll(s)].map((n) => n.textContent);
  window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));
  window.bar = () => qs("#status").textContent;
  window.bars = []; new MutationObserver(() => bars.push(bar())).observe(qs("#status"), { childList: true, subtree: true, characterData: true });
  window.activeTab = () => qs("#tabs .tab.on .name")?.textContent ?? "";
  window.pkg = (id) => [...document.querySelectorAll("#nuget .pkg")].find((p) => p.querySelector(".name").textContent === id);
  window.pkgs = () => [...document.querySelectorAll("#nuget .pkg")].map((p) => p.querySelector(".name").textContent);
  window.rowText = (id) => [...pkg(id).children].map((c) => c.textContent).filter(Boolean).join(" ");
  window.detail = () => qs("#nuget .detail").innerText;
  window.tool = (act) => qs("#nuget .tools button[data-act=" + act + "]");
  window.busyRow = () => qs("#nuget .packages .busy")?.textContent ?? "";
  window.problems = () => names("#nuget .feed-problem");
  window.alertTitle = () => qs("#alert:not([hidden]) .title")?.textContent ?? "";
  window.menuOf = (el) => { const r = el.getBoundingClientRect(); el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));
    return [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.textContent + (b.disabled ? " (off)" : "")); };
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;
const switchProject = async (js, until, name) => {
  await js(`qs("#btn-project").click()`);
  await until(`!!byText("#projects:popover-open .project .name", ${JSON.stringify(name)})`);
  await js(`byText("#projects .project .name", ${JSON.stringify(name)}).closest(".project").click()`);
  await until(`activeTab() === ${JSON.stringify(name)} && !!qs("#tree .row")`);
};
/** Processi `dotnet` partiti per un progetto di prova, dalla riga di comando. Su Linux da /proc: il primo argomento
 * finisce con `dotnet` e un altro contiene la cartella. */
const dotnets = (folder) => {
  if (process.platform === "win32") return execFileSync("powershell", ["-NoProfile", "-Command", `@(Get-CimInstance Win32_Process -Filter "Name='dotnet.exe'" | Where-Object { $_.CommandLine -like '*${folder}*' }).Count`], { encoding: "utf8" }).trim();
  let n = 0;
  for (const pid of readdirSync("/proc").filter((p) => /^\d+$/.test(p))) {
    let args;
    try { args = readFileSync(`/proc/${pid}/cmdline`, "utf8").split("\0").filter(Boolean); } catch { continue; }
    if (args[0]?.endsWith("dotnet") && args.slice(1).some((a) => a.includes(folder))) n++;
  }
  return String(n);
};
/** La scheda del progetto `name` ha il segno di un'operazione NuGet. */
const nugetSign = (name) => `(byText("#tabs .tab .name", ${JSON.stringify(name)})?.closest(".tab").querySelector(".spin")?.title === "Operazione NuGet in corso")`;

process.env.NUGET_PLUGIN_PATHS = plugin;
Object.assign(process.env, { NUGET_PACKAGES: vars.NUGET_PACKAGES, NUGET_HTTP_CACHE_PATH: vars.NUGET_HTTP_CACHE_PATH });
try {
  await launchApp({ repo: join(shop, "Negozio.slnx"), out, recent: projects, data: join(base, "dati") }, async ({ js, until, key, cdp, shot }) => {
    await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
    await js(helpers);
    const wait = async (expr, ms = 180000, step = 100) => {
      for (const end = performance.now() + ms; performance.now() < end; await sleep(step)) if (await js(expr)) return;
      throw new Error("attesa scaduta: " + expr);
    };
    const idle = () => wait(`qs("#nugetop").hidden && !busyRow()`);

    // Icona, menu e apertura (REQ-444, REQ-495)
    await until(`activeTab() === "Negozio" && !!qs("#tree .row")`);
    check("REQ-444 icona «NuGet» sopra «Compilazione»", await js(`qs("#strip-nuget")?.nextElementSibling?.id === "strip-build" && qs("#strip-nuget").title === "NuGet"`));
    await js(`qs("#btn-menu").click()`);
    await js(`byText("#menubar button", "Visualizza").click()`);
    check("REQ-444 «NuGet» in «Visualizza»", (await js(`names("#menu button span:first-child").join()`)).includes("Compilazione,Avvio,NuGet"));
    await key("Escape");
    const opened = await js(`(() => { const t = performance.now(); qs("#strip-nuget").click(); return new Promise((ok) => { const f = () => pkg("Alfa") ? ok(performance.now() - t) : requestAnimationFrame(f); f(); }); })()`);
    check(`REQ-495 pacchetti diretti entro 0,5 s (${Math.round(opened)} ms)`, opened < 500);
    check("REQ-449 versioni richieste lette dai file", (await js(`rowText("Beta")`)).startsWith("Beta 1.*"), await js(`rowText("Beta")`));
    check("REQ-445 ambito con i progetti .NET in ordine alfabetico", (await js(`names("#nuget .scope option").join()`)) === "Tutta la soluzione,App,Classico,Lib", await js(`names("#nuget .scope option").join()`));
    await wait(`busyRow().startsWith("Restore in corso") || busyRow().startsWith("Controllo dei feed in corso")`, 20000, 50);
    check("REQ-449 riga «... in corso...» in cima all'elenco", true);
    await wait(`/^(Restore|Controllo dei feed) in corso\\.\\.\\. \\d+ s/.test(qs("#nugetop .text").textContent)`, 20000, 50);
    check("REQ-433 barra di stato con nome, secondi e «Annulla»", await js(`!qs("#nugetop").hidden && qs("#nugetop button").textContent === "Annulla" && !!qs("#nugetop .spin")`));
    check("REQ-433 segno di attività sulla scheda del progetto", await js(`qs("#tabs .tab.on .spin")?.title === "Operazione NuGet in corso"`));
    check("REQ-434 «Compila» disattivato durante l'operazione", await js(`qs("#runbar button[aria-label=Compila]").disabled && qs("#runbar button[aria-label=Compila]").parentElement.title === "È in corso un'operazione NuGet"`));
    check("REQ-433 «Restore» e «Ricarica» disattivati", await js(`tool("restore").disabled && tool("reload").parentElement.title === "È in corso un'operazione NuGet"`));

    // Richiesta di accesso del gestore delle credenziali (REQ-461)
    await wait(`!!qs(".nuget-prompt")`, 60000);
    check("REQ-461 finestra «NuGet chiede di accedere» con il progetto", (await js(`qs(".nuget-prompt .title").textContent + "|" + qs(".nuget-prompt .project").textContent`)) === "NuGet chiede di accedere|Negozio");
    check("REQ-461 indirizzo cliccabile e «Copia codice»", await js(`qs(".nuget-prompt a")?.textContent.endsWith("/accesso") && names(".nuget-prompt button").join() === "Copia codice,Annulla"`));
    const question = await js(`qs(".nuget-prompt .question").innerText`);
    check("REQ-461 messaggio su più righe completo", question.startsWith("ATTENZIONE: serve l'accesso.") && question.includes("enter the code PROVA1234 to authenticate."), question);
    check("REQ-461 la finestra non blocca il programma", await js(`!document.body.inert && !qs("dialog[open]")`));
    await shot("nuget-1-accesso");
    await fetch(`${server.base}/accesso`);
    await wait(`!qs(".nuget-prompt")`, 60000);
    check("REQ-461 la finestra sparisce quando l'operazione va avanti", true);
    await idle();
    await shot("nuget-2-pacchetti");

    // Installati, aggiornabili, vulnerabili, deprecati (REQ-448 - REQ-452, REQ-455, REQ-456)
    check("REQ-448 sezione «Installati» in ordine alfabetico", (await js(`pkgs().slice(0, 4).join()`)) === "Alfa,Beta,Delta,Gamma", await js(`pkgs().join()`));
    check("REQ-448 versione fluttuante con la risolta: «1.* → 1.0.0»", (await js(`rowText("Beta")`)).startsWith("Beta 1.* → 1.0.0"), await js(`rowText("Beta")`));
    check("REQ-448 «più versioni» con le versioni per progetto", (await js(`pkg("Alfa").querySelector(".ver").textContent + "|" + pkg("Alfa").querySelector(".ver").title`)) === "più versioni|App: 1.0.0\nLib: 1.1.0", await js(`pkg("Alfa").querySelector(".ver").title`));
    check("REQ-450 «↑ 1.1.0» in blu con «Disponibile»", (await js(`pkg("Alfa").querySelector(".up")?.textContent + "|" + pkg("Alfa").querySelector(".up")?.title`)) === "↑ 1.1.0|Disponibile 1.1.0");
    // Alfa 1.0.0 in App, Delta 1.0.0 e Gamma 1.0.0 per un solo framework.
    check("REQ-450 «Aggiornabili: 3»", (await js(`qs("#nuget .updatable")?.textContent`)) === "Aggiornabili: 3", await js(`qs("#nuget .updatable")?.textContent`));
    check("REQ-451 segno rosso per gravità alta", await js(`pkg("Alfa").querySelector(".vuln.high")?.title === "Vulnerabilità alta"`));
    check("REQ-452 pacchetto deprecato barrato", await js(`pkg("Alfa").querySelector(".name").classList.contains("deprecated") && getComputedStyle(pkg("Alfa").querySelector(".name")).textDecorationLine === "line-through"`));
    check("REQ-455 proprietà non trovata: versione risolta e «versione non riconosciuta»", (await js(`rowText("Delta")`)).startsWith("Delta 1.0.0 versione non riconosciuta"), await js(`rowText("Delta")`));
    await js(`pkg("Alfa").click()`);
    const alfa = await js(`detail()`);
    check("REQ-451 dettaglio con gravità e collegamento all'avviso", alfa.includes("Vulnerabilità alta Avviso") && (await js(`qs("#nuget .detail .vuln-line a").title`)).startsWith("https://example.org/avvisi/alfa-1.0.0"), alfa);
    check("REQ-452 «Deprecato: Legacy» e «Alternativa: Gamma»", alfa.includes("Deprecato: Legacy") && alfa.includes("Alternativa: Gamma"));
    check("REQ-455 proprietà nel dettaglio", alfa.includes("Versione nella proprietà AlfaVersion (src/App/App.csproj)"), alfa);
    await js(`pkg("Gamma").click()`);
    const gamma = await js(`detail()`);
    check(`REQ-456 condizione «solo se» e versioni per framework`, gamma.includes(`solo se ${only(tfm2)}`) && gamma.includes(`${tfm}: 1.0.0`) && gamma.includes(`${tfm2}: 1.2.0`), gamma);

    // Tastiera (REQ-446)
    await js(`pkg("Alfa").click(); qs("#nuget .packages").focus()`);
    await key("ArrowDown");
    check("REQ-446 freccia giù sceglie il pacchetto seguente", await js(`qs("#nuget .pkg.sel .name").textContent === "Beta"`));
    await key("Enter");
    check("REQ-446 Invio porta nel dettaglio", await js(`document.activeElement === qs("#nuget .detail") && detail().startsWith("Beta")`));

    // Transitivi e packages.config (REQ-453, REQ-457)
    check("REQ-453 «Transitivi (1 vulnerabile)» chiusa all'inizio", (await js(`qs("#nuget .section.toggle").textContent + "|" + !pkg("Zeta")`)) === "Transitivi (1 vulnerabile)|true");
    await js(`qs("#nuget .section.toggle").click()`);
    check("REQ-453 transitivo con versione risolta e segno giallo", (await js(`rowText("Zeta")`)).startsWith("Zeta 1.0.0") && await js(`!!pkg("Zeta").querySelector(".vuln.low")`), await js(`rowText("Zeta")`));
    await js(`pkg("Zeta").click()`);
    check("REQ-453 dettaglio «Arriva tramite altri pacchetti o progetti»", (await js(`detail()`)).includes("Arriva tramite altri pacchetti o progetti"));
    // Kappa è diretto in Lib e transitivo vulnerabile in App: nella soluzione la riga resta tra gli installati con il segno.
    check("REQ-451 diretto in un progetto e transitivo vulnerabile in un altro", (await js(`rowText("Kappa")`)).startsWith("Kappa 1.1.0") && await js(`!!pkg("Kappa").querySelector(".vuln.low")`), await js(`rowText("Kappa")`));
    await js(`pkg("Kappa").click()`);
    check("REQ-453 il dettaglio dice dove è transitivo", (await js(`detail()`)).includes("In questo progetto arriva tramite altri pacchetti o progetti"), await js(`detail()`));
    check("REQ-457 gruppo «packages.config (sola lettura)» senza segni", (await js(`names("#nuget .section").includes("packages.config (sola lettura)") && rowText("Vecchio.Json") === "Vecchio.Json 12.0.3"`)), await js(`rowText("Vecchio.Json")`));
    await js(`pkg("Vecchio.Json").click()`);
    check("REQ-457 dettaglio di packages.config", (await js(`detail()`)).includes("Fantino non cambia i pacchetti dei progetti con packages.config: usa Visual Studio o passa a PackageReference"));
    await shot("nuget-3-transitivi");

    // Feed (REQ-459, REQ-460)
    check("REQ-460 cartella che non esiste: «Impossibile raggiungere»", (await js(`problems().join("|")`)).includes("Impossibile raggiungere assente: la cartella non esiste"), await js(`problems().join("|")`));
    check("REQ-460 feed che rifiuta l'accesso segnalato, gli altri usati", (await js(`problems().join("|")`)).includes("negato"), await js(`problems().join("|")`));
    await js(`tool("reload").click()`);
    await wait(`!!busyRow()`, 10000, 25);
    await idle();
    check("REQ-460 «Accesso negato da negato» (senza restore)", (await js(`problems().join("|")`)).includes("Accesso negato da negato: controlla le credenziali nel nuget.config o nel gestore delle credenziali"), await js(`problems().join("|")`));
    check("REQ-454 «Ricarica» ricontrolla: i segni restano", await js(`!!pkg("Alfa").querySelector(".up")`));
    await js(`tool("feeds").click()`);
    await wait(`!!qs("#nuget .feeds .feed")`, 30000);
    check("REQ-459 feed nell'ordine di NuGet", (await js(`names("#nuget .feed .name").join()`)) === "pubblico,privato,negato,cartella,assente,spento", await js(`names("#nuget .feed .name").join()`));
    check("REQ-459 «disattivato» e nuget.config", (await js(`qs("#nuget .feed.off .state")?.textContent + "|" + qs("#nuget .feed .config").textContent`)) === "disattivato|nuget.config");
    const shown = (await js(`qs("#nuget .feeds").textContent`)) + (await js(`problems().join("|")`));
    check("REQ-432 nessuna credenziale mostrata, neanche nell'indirizzo", !/segreto|chiave|riservato|utente/.test(shown) && shown.includes("/negato/v3/index.json"), shown);
    await shot("nuget-4-feed");
    await js(`qs("#nuget .feed .config").click()`);
    await until(`qs(".ftab.on .name")?.textContent === "nuget.config"`);
    check("REQ-459 il collegamento apre il nuget.config", true);
    await js(`qs("#nuget .feeds .back").click()`);
    check("REQ-459 «‹ Pacchetti» torna all'elenco", await js(`!qs("#nuget .main").hidden && !!pkg("Alfa")`));
    await js(`qs("#nuget .packages").focus()`);
    await key("Escape");
    check("REQ-444 Esc torna al file senza chiudere il pannello", await js(`!!document.activeElement.closest("#editor") && !qs("#nuget").hidden`));

    // Ambito e pre-release (REQ-445, REQ-447)
    await js(`(() => { const s = qs("#nuget .scope"); s.value = "src/Lib/Lib.csproj"; s.dispatchEvent(new Event("change")); })()`);
    check("REQ-445 ambito di un progetto .NET", (await js(`pkgs().join() + "|" + rowText("Alfa")`)) === "Alfa,Kappa|Alfa 1.1.0", await js(`pkgs().join() + "|" + rowText("Alfa")`));
    check("REQ-451 nel solo progetto in cui è diretto Kappa non è vulnerabile", await js(`!pkg("Kappa").querySelector(".vuln")`));
    await js(`(() => { const s = qs("#nuget .scope"); s.value = ""; s.dispatchEvent(new Event("change")); })()`);
    await js(`qs("#nuget .pre input").click()`);
    await wait(`!!busyRow()`, 10000, 25);
    await idle();
    check("REQ-447 con «Pre-release» compare «↑ 2.0.0-beta.1»", (await js(`pkg("Alfa").querySelector(".up")?.textContent`)) === "↑ 2.0.0-beta.1", await js(`pkg("Alfa").querySelector(".up")?.textContent`));
    check("REQ-447 la scelta resta per il progetto", await js(`localStorage.getItem("nuget-prerelease:" + ${JSON.stringify(join(shop, "Negozio.slnx"))}) === "1"`));

    // Restore (REQ-481), poi un altro progetto: il controllo dopo il restore resta del progetto del restore (REQ-454)
    await js(`tool("restore").click()`);
    await wait(`!qs("#nugetop").hidden`, 10000, 25);
    await js(`qs("#strip-nuget").click()`);
    await switchProject(js, until, "Mappato");
    check("REQ-433 cambiando progetto il segno resta sulla scheda", await js(nugetSign("Negozio")) && await js(`qs("#nugetop").hidden`));
    await wait(`bars.some((t) => /^Negozio - Restore completato in [\\d,]+ s$/.test(t))`, 120000);
    check("REQ-481 «Restore completato in <durata>»", true);
    await sleep(500);
    check("REQ-454 dopo il restore si controlla il progetto del restore, non quello attivo", await js(nugetSign("Negozio")) && await js(`qs("#nugetop").hidden && !${nugetSign("Mappato")}`));
    await wait(`!${nugetSign("Negozio")}`, 120000);
    await switchProject(js, until, "Negozio");
    await js(`qs("#strip-nuget").click()`);
    await wait(`!qs("#nuget").hidden && !!pkg("Alfa")`, 10000);

    // Clic destro (REQ-444)
    await js(`qs("#nuget .tools").parentElement && qs("#strip-nuget").click()`);
    check("REQ-444 l'icona chiude il pannello", await js(`qs("#nuget").hidden`));
    const lib = `[...document.querySelectorAll("#tree .row .label")].find((r) => r.textContent === "Lib")`;
    await until(`!!${lib}`);
    const items = await js(`menuOf(${lib})`);
    check("REQ-444 «Gestisci pacchetti NuGet...» sul progetto .NET", items.includes("Gestisci pacchetti NuGet..."), items.join("|"));
    await js(`byText("#menu button", "Gestisci pacchetti NuGet").click()`);
    check("REQ-445 aperto dal progetto, l'ambito è quel progetto", await js(`!qs("#nuget").hidden && qs("#nuget .scope").value === "src/Lib/Lib.csproj"`));

    // Cartella senza soluzione, con la mappatura delle origini (REQ-445, REQ-459)
    await switchProject(js, until, "Mappato");
    await wait(`!qs("#nuget").hidden && !!pkg("Gamma")`, 30000);
    check("REQ-445 «Tutta la cartella» senza soluzione", (await js(`qs("#nuget .scope option").textContent`)) === "Tutta la cartella");
    await idle();
    await js(`tool("feeds").click()`);
    await wait(`!!qs("#nuget .mapping")`, 30000);
    check("REQ-459 «Mappatura delle origini attiva»", (await js(`qs("#nuget .mapping").textContent`)) === "Mappatura delle origini attiva");
    await js(`qs("#nuget .feeds .back").click()`);

    // Feed lento: «Annulla», esclusione con la compilazione e conferma alla chiusura (REQ-434, REQ-435, REQ-443, REQ-462)
    await switchProject(js, until, "Lento");
    await wait(`/^Restore in corso\\.\\.\\. [3-9] s/.test(qs("#nugetop .text").textContent)`, 30000);
    check("REQ-462 un feed lento non blocca: secondi che passano", true);
    await js(`qs("#tabs .tab:not(.on) .name") && byText("#tabs .tab .name", "Negozio").closest(".tab").querySelector("button").click()`);
    await wait(`!!qs("dialog.confirm[open]")`, 5000);
    const title = await js(`qs("dialog.confirm[open] .title").textContent`);
    // La conferma della scheda di un altro progetto non riguarda NuGet: si annulla.
    await js(`byText("dialog.confirm[open] button", "Annulla").click()`);
    await sleep(200);
    await js(`qs("#tabs .tab.on button").click()`);
    await wait(`!!qs("dialog.confirm[open]")`, 5000);
    check("REQ-443 conferma «Nel progetto Lento è in corso il restore»", (await js(`qs("dialog.confirm[open] .title").textContent + "|" + names("dialog.confirm[open] button").join()`)).startsWith("Nel progetto Lento è in corso il restore|Interrompi e chiudi"), await js(`qs("dialog.confirm[open] .title").textContent + "|" + names("dialog.confirm[open] button").join()`) + " / " + title);
    await shot("nuget-5-chiusura");
    await js(`byText("dialog.confirm[open] button", "Annulla").click()`);
    await sleep(300);
    check("REQ-443 «Annulla» lascia l'operazione in corso", await js(`!qs("#nugetop").hidden && activeTab() === "Lento"`));
    const before = dotnets("Lento");
    await js(`qs("#nugetop button").click()`);
    await wait(`bar() === "Restore annullato"`, 30000);
    await sleep(1500);
    check(`REQ-435 «Annulla» ferma i processi (${before} → ${dotnets("Lento")})`, Number(before) > 0 && dotnets("Lento") === "0");
    await js(`qs("#runbar button[aria-label=Compila]").click()`);
    await wait(`!!qs("#tabs .tab.on .spin.step")`, 10000);
    check("REQ-434 durante la compilazione «Restore» è disattivato", await js(`tool("restore").disabled && tool("restore").parentElement.title === "È in corso una compilazione"`));
    await js(`qs("#runbar button[aria-label=Ferma]").click()`);
    await wait(`qs("#buildop").hidden`, 60000);

    // Pannello aperto durante una compilazione: il primo controllo parte alla fine (REQ-434, REQ-454)
    await js(`qs("#nuget").hidden || qs("#strip-nuget").click()`);
    await switchProject(js, until, "Attesa");
    await js(`qs("#runbar button[aria-label=Compila]").click()`);
    await wait(`!!qs("#tabs .tab.on .spin.step")`, 10000, 25);
    await js(`qs("#strip-nuget").click()`);
    await wait(`!!pkg("Gamma")`, 10000, 25);
    check("REQ-434 durante la compilazione il controllo aspetta", await js(`qs("#nugetop").hidden && !busyRow() && !qs("#buildop").hidden`));
    await wait(`qs("#buildop").hidden`, 120000);
    await wait(`!qs("#nugetop").hidden || rowText("Gamma").includes("→")`, 30000, 25);
    await idle();
    check("REQ-454 finita la compilazione parte il controllo rimasto in attesa", (await js(`rowText("Gamma")`)).startsWith("Gamma 1.* → 1.2.0"), await js(`rowText("Gamma")`));
    check(`REQ-460 feed su una cartella scritta con ${windows ? "le barre inverse" : "le barre"}`, (await js(`problems().join("|")`)) === "", await js(`problems().join("|")`));

    // Progetto senza .NET (REQ-430)
    await switchProject(js, until, "Note");
    check("REQ-430 icona disattivata con il suggerimento", await js(`qs("#strip-nuget").classList.contains("off") && qs("#strip-nuget").title === "Il progetto non contiene progetti .NET" && qs("#nuget").hidden`));
    await js(`qs("#btn-menu").click()`);
    await js(`byText("#menubar button", "Visualizza").click()`);
    check("REQ-430 «NuGet» di «Visualizza» disattivata", await js(`byText("#menu button", "NuGet").disabled && byText("#menu button", "NuGet").title === "Il progetto non contiene progetti .NET"`));
    await key("Escape");
    check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
  });
} finally {
  await server.close();
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite", "- schermate in", out);
process.exit(failed ? 1 : 0);
