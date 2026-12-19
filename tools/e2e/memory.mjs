// Misura della memoria di REQ-417 (con REQ-173): file aperti e ricerche, tre compilazioni dell'intera soluzione, un avvio
// con debugger che scrive 100.000 righe e un percorso a tappe di 50 tappe, comandati con i comandi per gli agenti.
// La memoria è quella privata dei soli processi di Fantino e di WebView2: non contano l'app avviata, il debugger e i
// processi del .NET SDK. Le attività di REQ-299 (cronologia di 100.000 commit) si misurano con history.mjs e
// FANTINO_BIG_REPO. Solo Windows, con il .NET SDK e il debugger incluso accanto all'eseguibile.
// Uso: FANTINO_EXE=<exe> node tools/e2e/memory.mjs [<soluzione da compilare>]
// Senza argomento si usa una soluzione di prova in una cartella temporanea; una soluzione indicata viene compilata, quindi
// scrive in bin e obj: non usare il progetto di riferimento, che resta in sola lettura, ma una sua copia.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const LIMIT = 200, GOAL = 150;
const base = realpathSync.native(mkdtempSync(join(tmpdir(), "fantino-memoria-")));
const data = join(base, "dati");
const env = { ...process.env, DOTNET_NOLOGO: "1", DOTNET_CLI_TELEMETRY_OPTOUT: "1", MSBUILDTERMINALLOGGER: "off" };
const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
};
if (!existsSync(join(dirname(exe()), "netcoredbg", "netcoredbg.exe"))) throw new Error("manca netcoredbg accanto all'eseguibile");

let solution = process.argv[2];
if (!solution) {
  const sdk = execFileSync("dotnet", ["--version"], { encoding: "utf8", env, cwd: base }).trim();
  const tfm = `net${sdk.split(".")[0]}.0`;
  const root = join(base, "Officina");
  const proj = (props) => `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup>${props}<TargetFramework>${tfm}</TargetFramework><ImplicitUsings>enable</ImplicitUsings></PropertyGroup></Project>\n`;
  write(join(root, "Officina.App/Officina.App.csproj"), proj("<OutputType>Exe</OutputType>"));
  write(join(root, "Officina.App/Program.cs"), `var w = new StreamWriter(Console.OpenStandardOutput());\nfor (var i = 1; i <= 100000; i++) w.WriteLine("riga " + i);\nw.Flush();\n`);
  write(join(root, "Officina.Lib/Officina.Lib.csproj"), proj(""));
  for (let i = 0; i < 60; i++) {
    const body = Array.from({ length: 80 }, (_, k) => `    public int Valore${k}(int x) => x * ${k} + ${i}; // ordine ${i}.${k}`).join("\n");
    write(join(root, `Officina.Lib/Ordini/Ordine${i}.cs`), `namespace Officina.Lib.Ordini;\n\npublic class Ordine${i}\n{\n${body}\n}\n`);
  }
  write(join(root, "Officina.slnx"), `<Solution><Project Path="Officina.App/Officina.App.csproj" /><Project Path="Officina.Lib/Officina.Lib.csproj" /></Solution>\n`);
  execFileSync("dotnet", ["restore", join(root, "Officina.slnx")], { env, stdio: "ignore" });
  solution = join(root, "Officina.slnx");
}
const root = dirname(solution);

/** `fantino <args>` verso il Fantino della prova; la risposta JSON. */
function cli(args, input) {
  const e = { FANTINO_UPDATES_URL: "http://127.0.0.1:9/", ...env, FANTINO_DATA: data, WEBVIEW2_USER_DATA_FOLDER: join(data, "webview") };
  delete e.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS;
  const p = spawn(exe(), [...args, "--json"], { cwd: root, env: e });
  let out = "";
  p.stdout.on("data", (d) => (out += d));
  p.stdin.end(input ?? "");
  return new Promise((ok) => p.on("exit", (code) => { try { ok({ code, ...JSON.parse(out) }); } catch { ok({ code, testo: out }); } }));
}

/** MB privati di Fantino e WebView2 fra i processi nati da `pid`, e il totale di tutti i processi per confronto. */
function memory(pid) {
  const ps = `$all = Get-CimInstance Win32_Process; $ids = @(${pid}); do { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId }).ProcessId | Select-Object -Unique) } while ($ids.Count -gt $n);
    $names = @{}; $all | ForEach-Object { $names[[int]$_.ProcessId] = $_.Name };
    $mine = 0; $other = 0; Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | ForEach-Object {
      if (@('fantino.exe', 'msedgewebview2.exe') -contains $names[[int]$_.IDProcess]) { $mine += $_.WorkingSetPrivate } else { $other += $_.WorkingSetPrivate } };
    '{0} {1}' -f [math]::Round($mine / 1MB), [math]::Round($other / 1MB)`;
  const [mine, other] = execFileSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" }).trim().split(" ").map(Number);
  return { mine, other };
}

let peak = 0;
const measure = (pid, when) => {
  const m = memory(pid);
  peak = Math.max(peak, m.mine);
  console.log(`${when}: Fantino ${m.mine} MB (esclusi app, debugger e .NET SDK: ${m.other} MB)`);
};

await launchApp({ repo: solution, out: base, recent: [solution], data }, async ({ js, until, pid }) => {
  await until(`!!document.querySelector("#tabs .tab")`);
  await sleep(3000);
  measure(pid, "all'avvio");
  // REQ-173: alcuni file aperti in schede e alcune ricerche.
  const files = readdirSync(root, { recursive: true }).filter((f) => f.endsWith(".cs") && !/[\\/](bin|obj)[\\/]/.test(f)).slice(0, 12);
  for (const f of files) await cli(["apri", join(root, f)]);
  for (const text of ["Valore7", "ordine 3", "public class"]) await cli(["cerca", text, "--mostra"]);
  await sleep(2000);
  measure(pid, "dopo file e ricerche");
  // Tre compilazioni dell'intera soluzione.
  for (let i = 1; i <= 3; i++) {
    const r = await cli(["compila"]);
    measure(pid, `compilazione ${i}: ${r.testo?.split("\n")[0]}`);
  }
  // Avvio con debugger che scrive 100.000 righe.
  const started = await cli(["avvia", "--debugger"]);
  console.log("avvio con debugger:", started.testo);
  let r;
  for (let i = 0; i < 600 && (r = await cli(["output", "--righe", "1"])).dati?.stato !== "terminata"; i++) {
    if (i % 10 === 0) measure(pid, `debugger in corso (${r.dati?.stato})`);
    await sleep(500);
  }
  measure(pid, `debugger finito (${r.dati?.stato}, ultima riga ${r.dati?.righe?.at(-1)})`);
  // Percorso a tappe di 50 tappe, percorso tutto con Ctrl+Alt+giù.
  const tappe = Array.from({ length: 50 }, (_, i) => ({ file: join(root, files[i % files.length]), riga: 1 + (i % 40), nota: `Tappa ${i + 1}: guarda qui` }));
  console.log("percorso:", (await cli(["percorso", "-"], JSON.stringify({ titolo: "Giro della memoria", tappe }))).testo);
  for (let i = 1; i < 50; i++) {
    await js(`[...document.querySelectorAll("#tour button")].find((b) => b.textContent === "Avanti")?.click()`);
    await sleep(80);
  }
  const count = await js(`document.querySelector("#tour .count")?.textContent ?? ""`);
  measure(pid, `percorso finito (${count})`);
  await sleep(10000);
  measure(pid, "dopo 10 secondi");
});
console.log(`\nREQ-417 picco ${peak} MB: ${peak < LIMIT ? "sotto" : "SOPRA"} il limite di ${LIMIT} MB, ${peak < GOAL ? "sotto" : "sopra"} l'obiettivo di ${GOAL} MB`);
process.exit(peak < LIMIT ? 0 : 1);
