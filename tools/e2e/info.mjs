// Prova REQ-103, REQ-165, REQ-189: i file che non si mostrano come testo hanno una scheda con le loro informazioni, che si
// aggiorna quando il file cambia; nel confronto le due versioni stanno affiancate.
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/info.mjs
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { launchApp, sleep } from "../driver.mjs";

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

/** Immagine PNG grigia di `w` × `h` pixel. */
function png(w, h) {
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head.set([8, 0, 0, 0, 0], 8);
  const rows = Buffer.concat(Array.from({ length: h }, () => Buffer.from([0, ...Array(w).fill(128)])));
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", head), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}

const base = mkdtempSync(join(tmpdir(), "fantino-info-"));
const repo = join(base, "Officina");
const git = (...args) => execFileSync("git", ["-C", repo, ...args]);
execFileSync("git", ["init", "-q", repo]);
git("config", "user.email", "prova@example.com");
git("config", "user.name", "Prova");
writeFileSync(join(repo, "logo.png"), png(2, 3));
writeFileSync(join(repo, "dati.bin"), Buffer.from([0, 1, 2]));
writeFileSync(join(repo, "testo.txt"), "riga\n");
git("add", ".");
git("commit", "-q", "-m", "Primo");
writeFileSync(join(repo, "dati.bin"), Buffer.from([0, 1, 2, 3, 4, 5]));
writeFileSync(join(repo, "prova.exe"), Buffer.from("MZ\0\0", "latin1"));
writeFileSync(join(repo, "diventa.dat"), Buffer.from([0, 9, 9]));

try {
  await launchApp({ repo, out: process.env.FANTINO_SHOTS ?? base, data: join(base, "dati") }, async ({ js, until, text, shot }) => {
    await js(`window.qs = (s) => document.querySelector(s); window.cells = () => [...document.querySelectorAll("#infopane dl > *")].map((e) => e.textContent)`);
    const open = async (name) => {
      await until(`!!qs('#tree .row[data-path="${name}"]')`);
      await js(`qs('#tree .row[data-path="${name}"] .label').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
      await until(`qs(".ftab.on .name")?.textContent === "${name}" && !!qs("#infopane dl")`);
    };
    const value = async (label) => {
      const c = await js(`cells()`);
      const i = c.indexOf(label);
      return i >= 0 ? c[i + 1] : undefined;
    };

    await open("logo.png");
    check("REQ-103 il motivo", (await text("#infopane .info-reason")) === "logo.png non si può aprire come testo: file binario", await text("#infopane .info-reason"));
    check("REQ-189 tipo e dimensioni in pixel", (await value("Tipo")) === "Immagine PNG" && (await value("Dimensioni")) === "2 × 3 pixel", JSON.stringify(await js(`cells()`)));
    check("REQ-189 dimensione del file", /^\d+ byte$/.test((await value("Dimensione")) ?? ""), await value("Dimensione"));
    check("REQ-189 date del file", !!(await value("Modificato")) && !!(await value("Creato")));
    await until(`qs("#infopane img")?.complete && qs("#infopane img").naturalWidth > 0`);
    await shot("info-immagine");
    check("REQ-189 l'immagine è mostrata", (await js(`[qs("#infopane img").naturalWidth, qs("#infopane img").naturalHeight].join()`)) === "2,3");

    // Il file cambia su disco: la scheda si aggiorna da sola.
    writeFileSync(join(repo, "logo.png"), png(4, 5));
    await until(`cells().includes("4 × 5 pixel")`).catch(() => {});
    check("REQ-103 la scheda si aggiorna se il file cambia", (await value("Dimensioni")) === "4 × 5 pixel", await value("Dimensioni"));

    // Un programma del progetto non si avvia con un clic.
    await open("prova.exe");
    await js(`qs("#infopane .info-actions button").click()`);
    await until(`qs("#status").textContent.includes("non avvia i programmi")`).catch(() => {});
    check("il pulsante non avvia un programma", (await text("#status")).includes("Fantino non avvia i programmi"), await text("#status"));

    // Un binario che diventa testo si mostra come testo.
    await open("diventa.dat");
    writeFileSync(join(repo, "diventa.dat"), "ora è testo\n");
    await until(`qs("#editor .cm-line")?.textContent === "ora è testo"`).catch(() => {});
    check("REQ-103 il file diventato testo si mostra come testo", await js(`!qs("#content").classList.contains("info") && qs("#editor .cm-line")?.textContent === "ora è testo"`));

    // Confronto di un binario modificato: le due versioni affiancate.
    await js(`qs('[data-view="changes"]').click()`);
    await until(`!!qs('#tree .change[title$="dati.bin"]')`);
    await js(`qs('#tree .change[title$="dati.bin"]').click()`);
    await until(`document.querySelectorAll("#infopane .info-card dl").length === 2`);
    await shot("info-confronto");
    const titles = await js(`[...document.querySelectorAll("#infopane .info-title")].map((e) => e.textContent)`);
    check("REQ-165 Ultimo commit a sinistra e Su disco a destra", JSON.stringify(titles) === JSON.stringify(["Ultimo commit", "Su disco"]), JSON.stringify(titles));
    const sizes = await js(`[...document.querySelectorAll("#infopane .info-card dl")].map((d) => d.textContent)`);
    check("REQ-165 le dimensioni delle due versioni", sizes[0].includes("Dimensione3 byte") && sizes[1].includes("Dimensione6 byte"), JSON.stringify(sizes));
    check("REQ-165 la versione del commit non ha date né pulsanti", !sizes[0].includes("Modificato") && sizes[1].includes("Modificato")
      && (await js(`document.querySelectorAll("#infopane .info-card")[0].querySelector(".info-actions") === null`)));
    check("REQ-165 niente scelta tra unificato e affiancato", await js(`getComputedStyle(qs(".modes") ?? document.body).display === "none" || !qs(".modes")`));

    // Un file di testo confrontato che diventa binario mostra le informazioni.
    writeFileSync(join(repo, "testo.txt"), "riga\naltra\n");
    await until(`!!qs('#tree .change[title$="testo.txt"]')`);
    await js(`qs('#tree .change[title$="testo.txt"]').click()`);
    await until(`qs("#editor .cm-content")?.textContent.includes("altra") && !qs("#content").classList.contains("info")`);
    writeFileSync(join(repo, "testo.txt"), Buffer.from([0, 1, 2, 3]));
    await until(`qs("#content").classList.contains("info") && document.querySelectorAll("#infopane .info-card dl").length === 2`).catch(() => {});
    check("REQ-165 il testo diventato binario passa alle informazioni", await js(`qs("#content").classList.contains("info") && document.querySelectorAll("#infopane .info-card dl").length === 2`));

    // Tornando a un file di testo il pannello sparisce.
    writeFileSync(join(repo, "nota.txt"), "testo\n");
    await js(`qs('[data-view="folders"]').click()`);
    await until(`!!qs('#tree .row[data-path="nota.txt"]')`);
    await js(`qs('#tree .row[data-path="nota.txt"] .label').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`qs("#editor .cm-line")?.textContent === "testo"`);
    check("REQ-103 il testo torna al posto delle informazioni", await js(`!qs("#content").classList.contains("info") && !qs("#infopane").children.length`));
    await sleep(200);
  });
} finally {
  await sleep(500);
  rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
