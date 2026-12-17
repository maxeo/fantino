// Misura memoria, avvio e prima risposta della ricerca (REQ-173, REQ-174, REQ-175) su un progetto vero, in sola lettura
// (solo Windows). Nessun testo viene scritto: si aprono file, si sfoglia l'albero e si cerca.
// Uso: GIT_OPTIONAL_LOCKS=0 FANTINO_EXE=target/prova-finale/release/fantino.exe node tools/bench/performance.mjs <progetto>
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const target = process.argv[2];
const base = mkdtempSync(join(tmpdir(), "fantino-misura-"));
const data = join(base, "dati");
const ready = `!!document.getElementById("status")?.textContent.includes("pronto")`;

// Primo avvio: prepara la cartella della WebView, che non conta (REQ-174).
await launchApp({ repo: target, out: base, data }, async ({ until }) => { await until(ready); });

const launched = performance.now();
await launchApp({ repo: target, out: base, data }, async ({ js, until, key, ram, text }) => {
  await until(ready);
  console.log(`REQ-174 dal lancio alla finestra utilizzabile: ${Math.round(performance.now() - launched)} ms (${await text("#status")})`);
  await sleep(3000);
  console.log("dopo l'avvio:", ram());

  // Si sfoglia l'albero: si aprono le prime cartelle e progetti, uno alla volta, e si scorre.
  for (let i = 0; i < 12; i++) {
    const opened = await js(`(() => { const r = [...document.querySelectorAll("#tree .row")].find((r) => !r.dataset.path && r.querySelector("i.closed")); if (!r) return false; r.click(); return true; })()`);
    if (!opened) break;
    await sleep(150);
  }
  await js(`document.getElementById("tree").scrollTop = 400`);
  await sleep(300);

  /** Ricerca come digitata; restituisce il tempo fino ai primi risultati visibili, attesa dopo la digitazione compresa (REQ-175). */
  const search = (query, mask = "") => js(`new Promise((ok) => {
    if (!document.getElementById("search").open) document.getElementById("btn-search").click();
    document.getElementById("mask").value = ${JSON.stringify(mask)};
    const q = document.getElementById("q");
    q.value = ${JSON.stringify(query)};
    document.getElementById("info").textContent = "";
    const t0 = performance.now();
    q.dispatchEvent(new Event("input"));
    let first = 0;
    const wait = () => {
      // Contano solo le righe della nuova ricerca, non quelle rimaste dalla precedente.
      const mark = document.querySelector(".hit mark")?.textContent.toLowerCase();
      if (!first && mark === ${JSON.stringify(query.toLowerCase())}) first = performance.now() - t0;
      const info = document.getElementById("info").textContent;
      if (info && (first || info.startsWith("0 "))) ok({ first: Math.round(first), info });
      else requestAnimationFrame(wait);
    };
    requestAnimationFrame(wait);
  })`);
  /** Apre in una scheda il risultato `n`, come con le frecce e Invio. */
  const open = async (n) => {
    await js(`document.getElementById("status").textContent = ""`);
    for (let i = 0; i < n; i++) await key("ArrowDown");
    await key("Enter");
    await until(`document.getElementById("status").textContent !== ""`);
    console.log("  aperto:", await text("#file"), "-", await text("#status"));
    await sleep(300);
  };
  const queries = [["string"], ["public class"], ["async Task", "*.cs"], ["@inject", "*.razor"], ["</div>", "*.razor"], ["namespace"], ["SaveChanges"]];
  const firsts = [];
  for (const [i, [q, mask]] of queries.entries()) {
    const r = await search(q, mask);
    firsts.push(r.first);
    console.log(`REQ-175 "${q}" ${mask ?? ""}: primi risultati dopo ${r.first} ms; ${r.info}`);
    if (i < 5 && !r.info.startsWith("0 ")) await open(i * 3);
  }
  await key("Escape");
  console.log(`REQ-175 primi risultati: massimo ${Math.max(...firsts)} ms, media ${Math.round(firsts.reduce((a, b) => a + b, 0) / firsts.length)} ms`);
  console.log(`schede aperte: ${await js(`document.querySelectorAll(".ftab").length`)}`);
  await sleep(5000);
  console.log("REQ-173 dopo l'uso:", ram());
  await sleep(20000);
  console.log("REQ-173 dopo 20 s fermo:", ram());
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
