// Prova dal vivo di impostazioni e aggiornamenti (REQ-419 - REQ-424) con un finto elenco delle release su un server
// locale: Fantino non contatta mai GitHub. L'eseguibile si copia in una cartella con un `unins000.exe` finto, così vale
// come installato dal programma di installazione; nessun installer viene mai avviato.
// Uso: FANTINO_EXE=<exe> node tools/e2e/updates.mjs (solo Windows)
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-updates-"));
const project = join(base, "Officina");
mkdirSync(project);
writeFileSync(join(project, "leggimi.txt"), "prova\n");
const data = join(base, "dati");
const app = join(base, "programma");
mkdirSync(app);
copyFileSync(exe(), join(app, "fantino.exe"));
writeFileSync(join(app, "unins000.exe"), "");
process.env.FANTINO_EXE = join(app, "fantino.exe");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  " } ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

/** Richieste arrivate al server, con le intestazioni. */
const seen = [];
let url = "";
const release = (v, notes) => ({
  tag_name: `v${v}`, draft: false, prerelease: true, published_at: "2026-12-19T10:00:00Z", body: notes,
  html_url: `https://github.com/maxeo/fantino/releases/tag/v${v}`,
  assets: [
    { name: "update.json", browser_download_url: `${url}/${v}/update.json` },
    { name: `fantino-${v}-windows-x64-installer.exe`, browser_download_url: `${url}/${v}/installer.exe` },
  ],
});
const server = createServer((req, res) => {
  seen.push({ url: req.url, headers: req.headers });
  const v = req.url.split("/")[1];
  if (req.url.startsWith("/releases")) {
    res.setHeader("content-type", "application/json");
    return res.end(JSON.stringify([release("99.0.1-alpha.1", "Solo alpha"), release("99.0.0", "**Novità** della versione\n\n- prima\n- seconda"), release("0.0.1-alpha.3", "vecchia")]));
  }
  if (req.url.endsWith("/update.json")) {
    // Firma di minisign valida nella forma, ma non fatta con la chiave di Fantino.
    const signature = "untrusted comment: firma di prova\nRUSFyx8kAaWfUxqJmUDdgzgP0q6hO5JSwRkFTpdEsU+7UuZE4HvgVMFRVmNLkrhqp30uyJ+V3nBUtGwhnfxBDE6nN2Bp1h2ZKA4=\ntrusted comment: prova\nvAVvXz/F4CTd6Pd0ZfhqXjflQyxxK9qN7z4mH/SuC7Ab8uR4jzXT6qLx2oZtwBJx4OHmUx/E2lbgzPu39zgMCA==";
    return res.end(JSON.stringify({ version: v, windows: { file: `fantino-${v}-windows-x64-installer.exe`, signature } }));
  }
  if (req.url.endsWith("/installer.exe")) {
    res.setHeader("content-length", String(3 << 20));
    return res.end(Buffer.alloc(3 << 20, 7));
  }
  res.statusCode = 404;
  res.end();
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
url = `http://127.0.0.1:${server.address().port}`;
process.env.FANTINO_UPDATES_URL = `${url}/releases`;
const settings = () => JSON.parse(readFileSync(join(data, "impostazioni.json"), "utf8"));

await launchApp({ repo: project, out: base, recent: [project], data }, async ({ js, until, key, cdp, text, closes }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`window.qs = (s) => document.querySelector(s); window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));`);
  // REQ-421: il primo controllo parte da solo, dopo l'apertura, e chiede solo l'elenco delle release.
  await until(`!qs("#btn-update").hidden`);
  check("REQ-421 controllo automatico dopo l'apertura, solo l'elenco delle release", seen.length === 1 && seen[0].url === "/releases", JSON.stringify(seen.map((s) => s.url)));
  const h = seen[0].headers;
  check("REQ-421 nessun dato in più nella richiesta", h["user-agent"] === "Fantino" && !h.cookie && !h.authorization, JSON.stringify(h));
  check("REQ-422 icona con il suggerimento", (await js(`qs("#btn-update").title`)) === "Fantino 99.0.0 disponibile", await js(`qs("#btn-update").title`));
  check("REQ-422 l'icona sta prima dei pulsanti della finestra", await js(`qs("#btn-update").nextElementSibling === qs("#window")`));

  // REQ-422: il riquadro con versione, data, note e pulsanti.
  await js(`qs("#btn-update").click()`);
  await until(`!!qs(".update-panel .notes strong")`);
  check("REQ-422 riquadro con versione e data", (await text(".update-panel .title")) === "Fantino 99.0.0 disponibile" && (await text(".update-panel .date")) === "19 dicembre 2026", await text(".update-panel .head"));
  check("REQ-422 note mostrate come Markdown", (await js(`qs(".update-panel .notes li:nth-child(2)")?.textContent.trim()`)) === "seconda", await js(`qs(".update-panel .notes").innerHTML`));
  check("REQ-422 pulsanti", (await js(`[...document.querySelectorAll(".update-panel .buttons button")].map((b) => b.textContent).join()`)) === "Installa e riavvia,Più tardi,Salta questa versione");

  // REQ-423, REQ-424: download con l'avanzamento, firma non valida, nulla cambia.
  await js(`byText(".update-panel button", "Installa e riavvia").click()`);
  await until(`!!qs(".update-panel .failure")`);
  const failure = await text(".update-panel .failure");
  check("REQ-424 firma non valida: il riquadro dice il motivo", failure.startsWith("Aggiornamento non riuscito: controllo della firma non riuscito"), failure);
  check("REQ-423 nulla cambia: Fantino resta aperto e il file scaricato è tolto", !existsSync(join(data, "aggiornamenti")) && !!(await js(`!!qs("#tabs")`)));
  check("REQ-423 il download ha chiesto i file della release", seen.some((s) => s.url === "/99.0.0/update.json") && seen.some((s) => s.url === "/99.0.0/installer.exe"));

  // «Più tardi» nasconde l'icona fino al prossimo avvio.
  await js(`byText(".update-panel button", "Più tardi").click()`);
  check("REQ-422 «Più tardi» nasconde l'icona", await js(`qs("#btn-update").hidden && !qs(".update-panel")`));

  // REQ-419, REQ-420: la finestra «Impostazioni» con Ctrl+Alt+S.
  await key("s", { ctrl: true, alt: true });
  await until(`!!qs("dialog.settings[open]")`);
  const fields = await js(`[...document.querySelectorAll("dialog.settings .fields label .caption")].map((c) => c.textContent).join("|")`);
  check("REQ-419 Ctrl+Alt+S apre «Impostazioni» con la sezione «Aggiornamenti»", (await text("dialog.settings .side")).trim() === "Aggiornamenti" && fields === "Versione installata|Ultimo controllo|Controlla gli aggiornamenti|Canale|Quando c'è una versione nuova", fields);
  const values = await js(`[...document.querySelectorAll("dialog.settings select")].map((s) => s.selectedOptions[0].textContent).join("|")`);
  check("REQ-420 scelte iniziali", values === "Ogni 24 ore|Stabile|Avvisa e chiedi", values);
  check("REQ-420 ultimo controllo mostrato", !(await text("dialog.settings .fields .row .value")).includes("mai"));
  const pick = (i, value) => js(`(() => { const s = document.querySelectorAll("dialog.settings select")[${i}]; s.value = "${value}"; s.dispatchEvent(new Event("change")); })()`);
  await pick(0, "manual");
  await sleep(300);
  check("REQ-419 la scelta vale subito e resta", settings().frequency === "manual", JSON.stringify(settings()));
  // «Cerca ora» propone anche dopo «Più tardi».
  await js(`byText("dialog.settings button", "Cerca ora").click()`);
  await until(`qs("dialog.settings .outcome").textContent.startsWith("Fantino 99")`);
  check("REQ-421 «Cerca ora» dice l'esito", (await text("dialog.settings .outcome")) === "Fantino 99.0.0 disponibile", await text("dialog.settings .outcome"));
  await pick(1, "alpha");
  await sleep(300);
  check("REQ-420 canale «Alpha» salvato", settings().channel === "alpha", JSON.stringify(settings()));
  await key("Escape");
  await until(`!qs("dialog.settings")`);
  check("REQ-419 Esc chiude la finestra", true);

  // REQ-419: «Cerca aggiornamenti» nel menu «File»; nel canale «Alpha» vale anche la alpha più recente.
  await js(`qs("#btn-menu").click()`);
  const items = await js(`[...document.querySelectorAll("#menu button span:first-child")].map((s) => s.textContent).join()`);
  check("REQ-419 voci del menu «File»", items.includes("Collega un agente...,Impostazioni...,Cerca aggiornamenti,Chiudi progetto"), items);
  await js(`byText("#menu button", "Cerca aggiornamenti").click()`);
  await until(`qs("#status").textContent.startsWith("Fantino 99")`);
  check("REQ-421 esito nella barra di stato, canale «Alpha»", (await text("#status")) === "Fantino 99.0.1 alpha 1 disponibile", await text("#status"));
  check("REQ-422 l'icona torna con la versione trovata", (await js(`!qs("#btn-update").hidden && qs("#btn-update").title`)) === "Fantino 99.0.1 alpha 1 disponibile");

  // «Salta questa versione».
  await js(`qs("#btn-update").click()`);
  await until(`!!qs(".update-panel")`);
  await js(`byText(".update-panel button", "Salta questa versione").click()`);
  await sleep(300);
  check("REQ-422 «Salta questa versione» non la propone più", (await js(`qs("#btn-update").hidden`)) && settings().skipped.includes("99.0.1-alpha.1"), JSON.stringify(settings()));

  // Senza connessione «Cerca ora» lo dice.
  server.close();
  server.closeAllConnections();
  await js(`qs("#btn-menu").click()`);
  await js(`byText("#menu button", "Cerca aggiornamenti").click()`);
  await until(`qs("#status").textContent.startsWith("Impossibile")`);
  check("REQ-421 «Impossibile controllare: <motivo>»", (await text("#status")).startsWith("Impossibile controllare: nessuna connessione"), await text("#status"));
  await closes();
});

// REQ-420: con «Solo a mano» Fantino riaperto non controlla da solo; le scelte restano.
const before = seen.length;
await new Promise((r) => server.listen(new URL(url).port, "127.0.0.1", r));
await launchApp({ repo: project, out: base, recent: [project], data }, async ({ js, until }) => {
  await until(`!!document.querySelector("#tabs .tab")`);
  await sleep(6000);
  check("REQ-420 «Solo a mano»: nessun controllo all'avvio", seen.length === before, JSON.stringify(seen.slice(before).map((s) => s.url)));
  check("REQ-419 le scelte restano riaprendo Fantino", settings().frequency === "manual" && settings().channel === "alpha");
});
server.close();
console.log(failed ? `\n${failed} controlli non riusciti` : "\nTutti i controlli riusciti");
process.exit(failed ? 1 : 0);
