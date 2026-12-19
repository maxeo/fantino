// Misura l'avvio di Fantino fino all'albero e la chiusura normale, come la fa l'utente (solo Windows).
// Per ogni giro, in ms dal lancio: comparsa della finestra, tempo in cui il suo centro è quasi nero, CDP raggiungibile,
// navigazione della WebView, primo disegno, DOMContentLoaded, albero. Poi WM_CLOSE alla finestra, come la × del sistema:
// tempo di uscita e processi WebView2 della cartella dei dati ancora vivi all'uscita, dopo 1 s e dopo 5 s (non con «subito»).
// Uso: FANTINO_EXE=<fantino.exe> node tools/bench/startup.mjs <progetto> [giri, 5] [nuova|riusata|subito]
// «nuova»: cartella dei dati nuova a ogni giro. «riusata» (predefinita): la stessa per tutti i giri, dopo un giro che la
// prepara e non si conta. «subito»: come «riusata», ma si rilancia appena Fantino esce, senza aspettare WebView2.
// FANTINO_PORT sceglie la porta CDP.
import { execFile, execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { exe, sleep } from "../driver.mjs";

const [repo, rounds = "5", mode = "riusata"] = process.argv.slice(2);
if (!repo || !["nuova", "riusata", "subito"].includes(mode)) throw new Error("uso: node tools/bench/startup.mjs <progetto> [giri] [nuova|riusata|subito]");
const PORT = Number(process.env.FANTINO_PORT ?? 9377);
const ps = (script) => execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();

/** Processi WebView2 vivi che usano la cartella `data`. WMI elenca anche processi già terminati, ancora tenuti da qualcuno. */
const leftovers = (data) => new Promise((done) => {
  const script = `@(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*${basename(data)}*' -and (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue) } | ForEach-Object ProcessId) -join ','`;
  execFile("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" }, (_, out) => done(out.trim() ? out.trim().split(",").map(Number) : []));
});
const stopAll = (ids) => ids.length && ps(`foreach ($id in ${ids.join(",")}) { try { Stop-Process -Id $id -Force -ErrorAction Stop } catch {} }`);

/** Guardiano da avviare prima di Fantino. Riceve il pid; da quando la finestra esiste scrive i cambi di colore del suo
 * centro («ms-dal-1970 RRGGBB») finché non compare il file `stop`; allora manda WM_CLOSE e scrive «close ms-dal-1970». */
async function windowWatch(stop) {
  rmSync(stop, { force: true });
  const script = `Add-Type -AssemblyName System.Drawing; Add-Type -Name W -Namespace F -MemberDefinition '
      [DllImport("user32.dll")] public static extern bool PostMessageW(System.IntPtr h, uint m, System.IntPtr w, System.IntPtr l);
      [DllImport("user32.dll")] public static extern bool GetClientRect(System.IntPtr h, out RECT r);
      [DllImport("user32.dll")] public static extern bool PrintWindow(System.IntPtr h, System.IntPtr dc, uint flags);
      public struct RECT { public int Left, Top, Right, Bottom; }';
    $now = { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }; $r = New-Object F.W+RECT; 'pronto';
    $id, $stop = [Console]::In.ReadLine().Split(' ', 2); $p = [Diagnostics.Process]::GetProcessById([int]$id);
    while ($true) { $p.Refresh(); if ($p.HasExited) { exit }; if ($p.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 5 }
    $h = $p.MainWindowHandle; $last = '';
    while (-not (Test-Path $stop)) {
      [void][F.W]::GetClientRect($h, [ref]$r);
      # La finestra principale secondo Windows può essere all'inizio un'altra, senza area: si richiede.
      if ($r.Right -eq 0) { $p.Refresh(); $h = $p.MainWindowHandle; Start-Sleep -Milliseconds 5; continue }
      # PrintWindow con PW_RENDERFULLCONTENT legge anche la WebView, pure se la finestra è coperta da altre.
      try { $bmp = New-Object System.Drawing.Bitmap $r.Right, $r.Bottom; $g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc();
        [void][F.W]::PrintWindow($h, $dc, 3); $g.ReleaseHdc($dc); $c = '{0:X6}' -f ($bmp.GetPixel([int]($r.Right / 2), [int]($r.Bottom / 2)).ToArgb() -band 0xFFFFFF); $g.Dispose(); $bmp.Dispose() } catch { $c = '?' }
      if ($c -ne $last) { '{0} {1}' -f (& $now), $c; $last = $c }
      Start-Sleep -Milliseconds 10 }
    [void][F.W]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); 'close {0}' -f (& $now)`;
  const child = spawn("powershell", ["-NoProfile", "-Command", script]);
  const lines = [];
  let wake = () => {};
  child.stdout.on("data", (d) => { lines.push(...d.toString().split(/\r?\n/).filter(Boolean)); wake(); });
  const line = async (start) => { for (;;) { const l = lines.find((l) => l.startsWith(start)); if (l) return l; await new Promise((r) => (wake = r)); } };
  await line("pronto");
  return {
    start: (pid) => child.stdin.write(`${pid} ${stop}\n`),
    /** Colori visti dalla comparsa della finestra: [ms dal 1970, colore]. */
    colors: () => lines.filter((l) => /^\d+ /.test(l)).map((l) => l.split(" ")).map(([t, c]) => [Number(t), c]),
    close: () => { writeFileSync(stop, ""); return line("close ").then((l) => Number(l.split(" ")[1])); },
  };
}

/** Quasi nero: il riquadro di WebView2 prima della pagina (#121212); il tema scuro di Fantino non scende sotto #1C1C1C. */
const dark = (c) => c !== "?" && [0, 2, 4].every((i) => parseInt(c.slice(i, i + 2), 16) < 0x18);

/** Un avvio con il guardiano `watch` già pronto. Con `next` il guardiano del giro dopo si prepara prima della chiusura e
 * non si aspetta WebView2: i suoi processi si contano solo all'uscita. */
async function round(data, watch, next) {
  writeFileSync(join(data, "progetti.json"), "[]");
  const t0 = Date.now();
  const app = spawn(exe(), [resolve(repo)], {
    env: { FANTINO_UPDATES_URL: "http://127.0.0.1:9/", ...process.env, FANTINO_DATA: data, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`, WEBVIEW2_USER_DATA_FOLDER: join(data, "webview") },
  });
  const exited = new Promise((r) => app.on("exit", () => r(Date.now())));
  watch.start(app.pid);
  let page, cdpAt;
  for (let i = 0; i < 2400 && !page; i++) {
    page = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).then((l) => l.find((p) => p.type === "page")).catch(() => {});
    if (page) cdpAt = Date.now(); else await sleep(25);
  }
  if (!page) throw new Error("WebView non raggiungibile");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); waiting.delete(d.id); };
  const js = (expression) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, returnByValue: true } })); })
    .then((d) => d.result?.result?.value);
  let treeAt;
  for (let i = 0; i < 2400 && !treeAt; i++) {
    if (await js(`document.querySelectorAll("#tree .row").length >= 2`)) treeAt = Date.now(); else await sleep(25);
  }
  const t = await js(`(() => { const n = performance.getEntriesByType("navigation")[0]; const p = performance.getEntriesByType("paint").find((e) => e.name === "first-contentful-paint");
    return { origin: performance.timeOrigin, dcl: n?.domContentLoadedEventEnd, paint: p?.startTime }; })()`);
  ws.close();
  const ms = (at) => (at ? Math.round(at - t0) : NaN);
  // Il guardiano campiona più lentamente dell'albero: gli si lascia vedere l'interfaccia.
  await sleep(300);
  const colors = watch.colors();
  let black = 0;
  colors.forEach(([at, c], i) => { if (dark(c)) black += (colors[i + 1]?.[0] ?? Math.max(treeAt, at)) - at; });
  const r = { finestra: ms(colors[0]?.[0]), nero: black, cdp: ms(cdpAt), navigazione: ms(t.origin), disegno: ms(t.origin + t.paint), dcl: ms(t.origin + t.dcl), albero: ms(treeAt) };
  const following = next && (await next());
  const closeAt = await watch.close();
  const end = await Promise.race([exited, sleep(15000).then(() => 0)]);
  r.chiusura = end ? end - closeAt : "non chiusa";
  if (!end) app.kill();
  // Con «subito» il giro dopo parte subito e usa la stessa cartella: i processi non si contano.
  if (!following) {
    r.webviewUscita = (await leftovers(data)).length;
    await sleep(1000);
    r.webview1s = (await leftovers(data)).length;
    await sleep(4000);
    let alive = await leftovers(data);
    r.webview5s = alive.length;
    // Si fermano solo dopo 30 s: fermati mentre il browser esce, il giro dopo può non caricare mai la pagina.
    for (let i = 0; i < 25 && alive.length; i++) { await sleep(1000); alive = await leftovers(data); }
    stopAll(alive);
  }
  r.colori = colors.map(([at, c]) => `${ms(at)}:${c}`).join(" ");
  return { r, following };
}

const fresh = mode === "nuova";
const base = mkdtempSync(join(tmpdir(), "fantino-avvio-"));
let n = 0;
const watcher = () => windowWatch(join(base, `fine-misura-${++n}`));
console.log(`${exe()}, cartella dei dati: ${mode}, progetto ${repo}`);
let watch = await watcher();
if (!fresh) {
  const { r, following } = await round(base, watch);
  console.log("preparazione:", JSON.stringify(r));
  watch = following || (await watcher());
}
const all = [];
for (let i = 0; i < Number(rounds); i++) {
  const last = i === Number(rounds) - 1;
  const { r, following } = await round(fresh ? mkdtempSync(join(base, "giro-")) : base, watch, mode === "subito" && !last && watcher);
  all.push(r);
  console.log(`giro ${i + 1}:`, JSON.stringify(r));
  watch = following || (last ? undefined : await watcher());
}
const median = (k) => { const v = all.map((r) => r[k]).filter(Number.isFinite).sort((a, b) => a - b); return v[Math.floor(v.length / 2)]; };
console.log("mediane (ms dal lancio):", JSON.stringify(Object.fromEntries(["finestra", "nero", "cdp", "navigazione", "disegno", "dcl", "albero", "chiusura"].map((k) => [k, median(k)]))));
await sleep(5000);
stopAll(await leftovers(base));
