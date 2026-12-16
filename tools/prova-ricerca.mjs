// Prova dal vivo l'elenco dei risultati della ricerca, che disegna solo le righe visibili, su un progetto finto (solo Windows).
// Uso: FANTINO_EXE=target/prova/release/fantino.exe node tools/prova-ricerca.mjs
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pilota, sleep } from "./pilota.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-ricerca-"));
const repo = join(base, "Negozio");
mkdirSync(repo);
writeFileSync(join(repo, "elenco.txt"), Array.from({ length: 700 }, (_, i) => `articolo numero ${i + 1}`).join("\n"));
let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await pilota({ repo, out: base, data: join(base, "dati") }, async ({ js, until, cdp, text }) => {
  // La finestra di prova può non essere in primo piano: la pagina si comporta come se lo fosse.
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`document.getElementById("btn-search").click(); { const q = document.getElementById("q"); q.value = "articolo"; q.dispatchEvent(new Event("input")); }`);
  await until(`document.getElementById("info").textContent.includes("risultati")`);
  const rows = () => js(`document.querySelectorAll(".hit").length`);
  const selected = () => text(".hit.sel code");
  const press = (key, times = 1) => js(`for (let i = 0; i < ${times}; i++) document.getElementById("q").dispatchEvent(new KeyboardEvent("keydown", { key: "${key}", bubbles: true }))`);
  check("REQ-148 700 risultati, mostrati i primi 500", (await text("#info")).startsWith("700 risultati") && (await text("#info")).endsWith("mostrati i primi 500"), await text("#info"));
  check("nella pagina solo le righe visibili", (await rows()) < 60, String(await rows()));
  check("il primo risultato è selezionato", (await selected()) === "articolo numero 1", await selected());
  await press("ArrowDown", 120);
  await sleep(200);
  check("freccia giù scorre fino al risultato scelto", (await selected()) === "articolo numero 121", await selected());
  check("la riga scelta è visibile", await js(`(() => { const r = document.querySelector(".hit.sel").getBoundingClientRect(), l = document.getElementById("hits").getBoundingClientRect(); return r.top >= l.top - 1 && r.bottom <= l.bottom + 1; })()`));
  await js(`document.getElementById("hits").scrollTop = 1e6`);
  await sleep(200);
  check("in fondo c'è il risultato 500", (await js(`[...document.querySelectorAll(".hit code")].some((c) => c.textContent === "articolo numero 500")`)) && (await rows()) < 60);
  await press("ArrowDown", 600);
  check("la selezione si ferma all'ultimo mostrato", (await selected()) === "articolo numero 500", await selected());
  const p = await js(`(() => { const r = [...document.querySelectorAll(".hit")].find((h) => h.textContent.startsWith("articolo numero 495")).getBoundingClientRect(); return { x: r.left + 60, y: r.top + 12 }; })()`);
  for (const clickCount of [1, 2]) for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, ...p, button: "left", clickCount });
  await until(`document.querySelector(".ftab.on .name")?.textContent === "elenco.txt"`);
  await sleep(200);
  check("il doppio clic apre il file alla riga giusta", (await text("#editor .cm-activeLine")) === "articolo numero 495", await text("#editor .cm-activeLine"));
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
