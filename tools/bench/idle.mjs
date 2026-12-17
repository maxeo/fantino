// Misura la CPU usata da fermo in 60 secondi, per processo: prima senza file, poi con un file aperto.
// Uso: node tools/bench/idle.mjs <repo> <file da aprire>
import { launchApp, sleep } from "../driver.mjs";
const [repo, file] = process.argv.slice(2);
await launchApp({ repo, out: "." }, async ({ click, cpu }) => {
  const idle = async (label) => {
    await sleep(15000);
    const before = cpu();
    await sleep(60000);
    const after = cpu();
    console.log(label, Object.entries(after).map(([k, v]) => `${k} ${Math.round(v - (before[k] ?? 0))}`).join(", "), "ms");
  };
  await idle("senza file:");
  await click('[data-view="folders"]');
  await sleep(500);
  await click(".row[data-path]", file);
  await idle("con un file:");
});
