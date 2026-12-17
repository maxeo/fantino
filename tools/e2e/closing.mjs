// Prova REQ-31: Fantino ridotto a icona si chiude, salvando il testo, anche se la richiesta di chiusura arriva alla sua
// finestra di servizio, che in quel momento per Windows è la principale.
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/closing.mjs (solo Windows)
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}
const ps = (command) => execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();

const base = mkdtempSync(join(tmpdir(), "fantino-chiusura-"));
const repo = join(base, "progetto");
const file = join(repo, "nota.txt");
mkdirSync(repo);
writeFileSync(file, "uno\n");
try {
  await launchApp({ repo, out: base, data: join(base, "dati") }, async ({ js, until, type, pid, closes }) => {
    const row = `[...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === "nota.txt")`;
    await until(`!!${row}`);
    await js(`${row}.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`document.querySelector("#editor .cm-line")?.textContent === "uno"`);
    await js(`document.querySelector(".cm-content").focus()`);
    await type("ciao ");
    const main = ps(`(Get-Process -Id ${pid}).MainWindowHandle`);
    const closing = closes();
    const closed = ps(`Add-Type -Name W -Namespace U -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);'
      $null = [U.W]::ShowWindow([IntPtr]${main}, 6); Start-Sleep -Milliseconds 500
      $p = Get-Process -Id ${pid}; "$($p.MainWindowHandle) $($p.CloseMainWindow())"`);
    check("ridotto a icona, la finestra principale per Windows è un'altra", !closed.startsWith(`${main} `) && closed.endsWith("True"), closed);
    check("REQ-31 la richiesta di chiusura chiude Fantino", await closing);
  });
  check("REQ-31 il testo scritto è salvato", readFileSync(file, "utf8") === "ciao uno\n", readFileSync(file, "utf8"));
} finally {
  await sleep(500);
  rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
process.exit(failed ? 1 : 0);
