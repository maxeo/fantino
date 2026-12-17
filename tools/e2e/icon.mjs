// Prova REQ-184: l'eseguibile ha l'icona senza riquadro con la parte bassa chiara, la finestra aperta segue la barra; su Linux restano icon.png e icon-scuro.png (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/icon.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const ICONS = join(import.meta.dirname, "..", "..", "crates", "fantino-app", "icons");
let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

/** Voci di un file .ico: misura e immagine PNG. */
function entries(file) {
  const b = readFileSync(file);
  return Array.from({ length: b.readUInt16LE(4) }, (_, i) => {
    const e = 6 + 16 * i;
    return { size: b[e] || 256, png: b.subarray(b.readUInt32LE(e + 12), b.readUInt32LE(e + 12) + b.readUInt32LE(e + 8)) };
  });
}

const ico = entries(join(ICONS, "icon.ico"));
check("REQ-184 icon.ico ha le misure 16, 20, 24, 32, 40, 48, 64, 128 e 256", ico.map((e) => e.size).join() === "16,20,24,32,40,48,64,128,256", ico.map((e) => e.size).join());
const window = entries(join(ICONS, "finestra.ico"));
// icon.png, usata su Linux, è la voce da 256 pixel dell'icona della finestra: le due restano la stessa immagine.
check("REQ-184 l'icona della finestra è quella di sempre, uguale a icon.png", window.find((e) => e.size === 256)?.png.equals(readFileSync(join(ICONS, "icon.png"))));

/** Con PowerShell e System.Drawing: trasparenza in alto al centro, dove non c'è disegno, e luce della parte bassa. */
const PS = `
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("shell32.dll", CharSet=CharSet.Unicode)] public static extern uint ExtractIconEx(string f, int i, IntPtr[] l, IntPtr[] s, uint n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr LoadImage(IntPtr h, IntPtr name, uint type, int cx, int cy, uint flags);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr LoadLibraryEx(string f, IntPtr h, uint flags);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
}
'@
function Top($h) { $b = [System.Drawing.Icon]::FromHandle($h).ToBitmap(); $b.GetPixel([int]($b.Width / 2), [int]($b.Height / 25)).A }
function Low($h) { $b = [System.Drawing.Icon]::FromHandle($h).ToBitmap(); [int]($b.GetPixel([int]($b.Width * 0.24), [int]($b.Height * 0.6)).GetBrightness() * 100) }
function Pixels($h) { $b = [System.Drawing.Icon]::FromHandle($h).ToBitmap(); (0..($b.Height - 1) | % { $y = $_; (0..($b.Width - 1) | % { $b.GetPixel($_, $y).ToArgb() }) -join ',' }) -join ';' }
$exe = $env:ICONA_EXE
$mod = [W]::LoadLibraryEx($exe, [IntPtr]::Zero, 2)
$big = [W]::GetSystemMetrics(11)
$out = @{ count = [W]::ExtractIconEx($exe, -1, $null, $null, 0) }
# Prima icona del file, quella che mostra il sistema.
$first = [IntPtr[]]::new(1)
[void][W]::ExtractIconEx($exe, 0, $first, $null, 1)
$out.exe = Top $first[0]
$out.low = Low $first[0]
$out.window = Top ([W]::LoadImage($mod, [IntPtr]32513, 1, 32, 32, 0))
$out.sameAsBefore = (Pixels ([W]::LoadImage($mod, [IntPtr]32513, 1, $big, $big, 0))) -eq (Pixels ([System.Drawing.Icon]::new($env:ICONA_PRIMA, $big, $big).Handle))
if ($env:ICONA_PID) {
  $w = (Get-Process -Id $env:ICONA_PID).MainWindowHandle
  $small = [W]::SendMessage($w, 0x7F, [IntPtr]0, [IntPtr]0)
  $large = [W]::SendMessage($w, 0x7F, [IntPtr]1, [IntPtr]0)
  $out.small = Top $small
  $out.large = Top $large
  $dark = (Get-ItemProperty 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize' -ErrorAction SilentlyContinue).SystemUsesLightTheme -eq 0
  $out.dark = $dark
  if (-not $dark) { $out.runningSame = (Pixels $small) -eq (Pixels ([W]::LoadImage($mod, [IntPtr]32513, 1, $big, $big, 0))) }
}
$out | ConvertTo-Json -Compress
`;
const inspect = (pid) => JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", PS], {
  encoding: "utf8", env: { ...process.env, ICONA_EXE: exe(), ICONA_PRIMA: join(ICONS, "finestra.ico"), ICONA_PID: pid ? String(pid) : "" },
}));

const r = inspect();
check("REQ-184 l'eseguibile ha due icone, la prima senza riquadro e con la parte bassa chiara", r.count === 2 && r.exe === 0 && r.low > 80, JSON.stringify(r));
check("REQ-184 la seconda, per la finestra, senza riquadro e uguale all'icona di prima", r.window === 0 && r.sameAsBefore, JSON.stringify(r));

const base = mkdtempSync(join(tmpdir(), "fantino-icona-"));
const repo = join(base, "Prova");
mkdirSync(repo);
writeFileSync(join(repo, "a.txt"), "a\n");
await launchApp({ repo, out: base, data: join(base, "dati") }, async ({ pid }) => {
  await sleep(500);
  const w = inspect(pid);
  check("REQ-184 la finestra aperta mostra l'icona senza riquadro, piccola e grande", w.small === 0 && w.large === 0, JSON.stringify(w));
  if (!w.dark) check("REQ-184 con la barra chiara è l'icona di prima, alla stessa misura", w.runningSame, JSON.stringify(w));
  else console.log("barra scura: la finestra usa icon-scuro.png come prima");
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
