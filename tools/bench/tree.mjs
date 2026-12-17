// Misura la memoria con l'albero tutto aperto e con il filtro, su un progetto vero aperto in sola lettura (solo Windows).
// Uso: FANTINO_EXE=target/prova/release/fantino.exe node tools/bench/tree.mjs <progetto>
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const target = process.argv[2];
const base = mkdtempSync(join(tmpdir(), "fantino-misura-"));
/** Righe dell'elenco e righe presenti nella pagina. */
const rows = `[Math.round(parseFloat(document.querySelector("#tree .rows")?.style.height ?? "0") / 22), document.querySelectorAll("#tree .row").length]`;

await launchApp({ repo: target, out: base, data: join(base, "dati") }, async ({ js, until, ram }) => {
  await until(`document.querySelectorAll("#tree .row").length >= 2`);
  await sleep(4000);
  console.log("avvio:", ram());
  for (const v of ["solution", "folders"]) {
    if (await js(`document.querySelector('[data-view="${v}"]').disabled`)) continue;
    await js(`document.querySelector('[data-view="${v}"]').click()`);
    await sleep(500);
    const started = performance.now();
    await js(`document.getElementById("btn-expand").click()`);
    await until(`${rows}[0] > 50`);
    const [all, page] = await js(rows);
    console.log(`«Espandi tutto» in ${v}: ${all} righe (${page} nella pagina) in ${Math.round(performance.now() - started)} ms;`);
    await sleep(3000);
    console.log(`  dopo 3 s: ${ram()}`);
  }
  await js(`document.getElementById("btn-filter").click(); const f = document.getElementById("filter-text"); f.value = "a"; f.dispatchEvent(new Event("input"))`);
  await sleep(3000);
  const [all, page] = await js(rows);
  console.log(`filtro "a": ${all} righe (${page} nella pagina);`, ram());
  await js(`document.getElementById("filter-close").click()`);
  await sleep(3000);
  console.log("filtro chiuso:", ram());
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
