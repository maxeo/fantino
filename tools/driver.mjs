// Avvia Fantino e lo pilota dall'esterno, con dati separati da quelli dell'utente (solo Windows).
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const PORT = Number(process.env.FANTINO_PORT ?? 9377);
/** Limite di memoria in MB, sommando tutti i processi (REQ-173). */
const LIMIT = 200;
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Percorso completo: alcune prove tolgono dal PATH tutto tranne System32. */
const POWERSHELL = join(process.env.SystemRoot ?? "C:\\Windows", "System32", "WindowsPowerShell", "v1.0", "powershell.exe");

export const exe = () => resolve(process.env.FANTINO_EXE ?? "target/release/fantino.exe");

/** Esegue `steps` sulla finestra e poi la chiude. `recent`: progetti recenti finti; `data`: cartella dei dati di prova.
 * `argv` e `cwd`: riga di comando e cartella da cui si lancia, se non bastano `repo` e la cartella corrente.
 * FANTINO_EXE indica l'eseguibile da provare, se non è quello di target/release; FANTINO_PORT la porta, per due prove insieme. */
export async function launchApp({ repo, out, recent = [], args = "", data = join(tmpdir(), "fantino-prove"), argv = repo ? [repo] : [], cwd }, steps) {
  mkdirSync(data, { recursive: true });
  writeFileSync(join(data, "progetti.json"), JSON.stringify(recent));
  const started = performance.now();
  const app = spawn(exe(), argv, {
    cwd,
    // Le prove non chiedono mai gli aggiornamenti a GitHub (REQ-421): senza un indirizzo di prova, uno che non risponde.
    env: { FANTINO_UPDATES_URL: "http://127.0.0.1:9/", ...process.env, FANTINO_DATA: data, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT} ${args}`, WEBVIEW2_USER_DATA_FOLDER: join(data, "webview") },
  });
  let closing = false;
  const exited = new Promise((r) => app.on("exit", r));
  app.on("exit", (code) => { if (!closing) { console.error("Fantino si è chiuso durante la prova, codice", code); process.exit(1); } });
  /** La prova sta per chiudere la finestra: si attende l'uscita, al massimo `ms`. */
  const closes = (ms = 10000) => { closing = true; return Promise.race([exited.then(() => true), sleep(ms).then(() => false)]); };
  const ram = () => {
    const ps = `$all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId; $ids = @(${app.pid}); do { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId }).ProcessId | Select-Object -Unique) } while ($ids.Count -gt $n);
    $c = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }; $t = (Get-Process -Id $ids -ErrorAction SilentlyContinue | Measure-Object CPU -Sum).Sum;
    '{0} processi, {1:N0} MB privati, {2:N0} MB totali, CPU usata {3:N2} s' -f $c.Count, (($c | Measure-Object WorkingSetPrivate -Sum).Sum/1MB), (($c | Measure-Object WorkingSet -Sum).Sum/1MB), $t`;
    return execFileSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" }).trim();
  };
  /** CPU in millisecondi per processo, con il ruolo di ogni processo WebView2. */
  const cpu = () => {
    const ps = `$all = Get-CimInstance Win32_Process; $ids = @(${app.pid}); do { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId }).ProcessId | Select-Object -Unique) } while ($ids.Count -gt $n);
    @($all | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { $r = if ($_.CommandLine -match '--utility-sub-type=(\\S+)') { $Matches[1] } elseif ($_.CommandLine -match '--type=(\\S+)') { $Matches[1] } else { $_.Name }; @{ role = $r; ms = ($_.KernelModeTime + $_.UserModeTime) / 10000 } }) | ConvertTo-Json -Compress`;
    return Object.fromEntries(JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" })).map((p) => [p.role, p.ms]));
  };
  /** Memoria privata in MB per processo, con il ruolo di ogni processo WebView2. */
  const parts = () => {
    const ps = `$all = Get-CimInstance Win32_Process; $ids = @(${app.pid}); do { $n = $ids.Count; $ids = @($ids + ($all | Where-Object { $ids -contains $_.ParentProcessId }).ProcessId | Select-Object -Unique) } while ($ids.Count -gt $n);
    $m = @{}; Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { $m[[int]$_.IDProcess] = $_.WorkingSetPrivate };
    @($all | Where-Object { $ids -contains $_.ProcessId } | ForEach-Object { $r = if ($_.CommandLine -match '--utility-sub-type=(\\S+)') { $Matches[1] } elseif ($_.CommandLine -match '--type=(\\S+)') { $Matches[1] } else { $_.Name }; @{ role = $r; mb = [math]::Round($m[[int]$_.ProcessId] / 1MB) } }) | ConvertTo-Json -Compress`;
    return Object.fromEntries(JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", ps], { encoding: "utf8" })).reduce((m, p) => m.set(p.role, (m.get(p.role) ?? 0) + p.mb), new Map()));
  };
  /** REQ-173: memoria privata in MB di tutti i processi insieme, con il dettaglio. */
  const memory = () => {
    const all = parts();
    const page = all.renderer ?? 0;
    const total = Object.values(all).reduce((a, b) => a + b, 0);
    // Mentre Windows recupera memoria la pagina può risultare quasi vuota: quella misura non vale.
    return { ok: page > 10 && total < LIMIT, text: `${total} MB (limite ${LIMIT}), pagina ${page} ${JSON.stringify(all)}` };
  };
  let ws;
  try {
    let page;
    for (let i = 0; i < 300 && !page; i++) {
      page = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json()).then((l) => l.find((p) => p.type === "page")).catch(() => {});
      if (!page) await sleep(50);
    }
    if (!page) throw new Error("WebView non raggiungibile");
    ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((r) => (ws.onopen = r));
    let id = 0;
    const waiting = new Map();
    /** Chi ascolta gli eventi CDP, per esempio le richieste di rete. */
    const listeners = [];
    ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.method) for (const l of listeners) l(d); waiting.get(d.id)?.(d); waiting.delete(d.id); };
    const cdp = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
    const js = async (expression) => {
      const r = (await cdp("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result;
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    };
    const until = async (expr) => { for (let i = 0; i < 400; i++) { if (await js(expr)) return; await sleep(25); } throw new Error("attesa scaduta: " + expr); };
    const shot = async (name) => writeFileSync(join(out, name + ".png"), Buffer.from((await cdp("Page.captureScreenshot", { format: "png" })).result.data, "base64"));
    const text = (sel) => js(`document.querySelector(${JSON.stringify(sel)})?.textContent ?? ""`);
    const click = (sel, t = "") => js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((e) => e.textContent.includes(${JSON.stringify(t)})); if (!e) throw new Error("non trovato: " + ${JSON.stringify(sel + " " + t)}); e.click(); })()`);
    // Senza progetto la barra di stato può restare vuota: allora la finestra è pronta quando compaiono i pulsanti.
    await until(`!!document.getElementById("status")?.textContent || document.getElementById("welcome")?.hidden === false`);
    console.log(`avvio: ${Math.round(performance.now() - started)} ms dal lancio;`, await text("#status"));
    /** Tasto con modificatori, come premuto dall'utente: `key("s", { ctrl: true })`. */
    const key = async (k, { ctrl = false, shift = false, alt = false } = {}) => {
      const modifiers = (alt ? 1 : 0) | (ctrl ? 2 : 0) | (shift ? 8 : 0);
      const code = k.length > 1 ? k : /\d/.test(k) ? `Digit${k}` : `Key${k.toUpperCase()}`;
      const vk = k.length === 1 ? k.toUpperCase().charCodeAt(0) : { Tab: 9, F4: 115, F6: 117, F7: 118, Insert: 45, Delete: 46, Enter: 13, Escape: 27, Backspace: 8, Home: 36, End: 35, ArrowLeft: 37, ArrowUp: 38, ArrowDown: 40 }[k] ?? 0;
      const ev = { modifiers, key: k, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
      await cdp("Input.dispatchKeyEvent", { type: "rawKeyDown", ...ev });
      await cdp("Input.dispatchKeyEvent", { type: "keyUp", ...ev });
    };
    /** Testo scritto nell'elemento attivo, come digitato. */
    const type = (t) => cdp("Input.insertText", { text: t });
    const listen = (f) => listeners.push(f);
    await steps({ js, until, shot, text, click, ram, memory, cpu, cdp, key, type, closes, listen, pid: app.pid });
  } finally {
    closing = true;
    // Si chiude come l'utente, con WM_CLOSE: dopo un kill i processi WebView2 figli restano orfani anche per minuti e
    // rallentano gli avvii successivi. Se la finestra non si chiude, per esempio per una conferma aperta, resta il kill.
    // Una connessione CDP aperta può trattenere il processo principale di WebView2 dopo l'uscita di Fantino.
    ws?.close();
    if (app.exitCode === null && app.signalCode === null) {
      execFileSync(POWERSHELL, ["-NoProfile", "-Command", `$p = Get-Process -Id ${app.pid} -ErrorAction SilentlyContinue; if ($p) { [void]$p.CloseMainWindow() }`], { stdio: "ignore" });
      if (!(await Promise.race([exited.then(() => true), sleep(3000).then(() => false)]))) app.kill();
    }
    // La prova successiva con gli stessi dati deve trovare libero il posto del primo Fantino.
    await Promise.race([exited, sleep(5000)]);
    webviewGone(join(data, "webview"));
  }
}

/** Aspetta al massimo 15 s che escano i processi WebView2 della cartella `folder`, poi ferma quelli rimasti: fermati mentre
 * il browser esce, l'avvio dopo sulla stessa cartella può non caricare mai la pagina. */
function webviewGone(folder) {
  const ps = `$f = '${folder.replaceAll("'", "''")}'; $end = (Get-Date).AddSeconds(15)
    do { $left = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($f) -and (Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue) })
      if (-not $left.Count) { break }; Start-Sleep -Milliseconds 200 } while ((Get-Date) -lt $end)
    foreach ($p in $left) { try { Stop-Process -Id $p.ProcessId -Force -ErrorAction Stop } catch {} }; $left.Count`;
  const left = Number(execFileSync(POWERSHELL, ["-NoProfile", "-Command", ps], { encoding: "utf8" }).trim());
  if (left) console.log(`NOTA: ${left} processi WebView2 ancora vivi 15 s dopo l'uscita, fermati`);
}
