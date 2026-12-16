// Prova dal vivo REQ-30: progetto spostato o cancellato mentre una sua scheda ha testo non salvato, su progetti finti
// in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/prove/mancante.mjs
import { spawn } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, pilota, sleep } from "../pilota.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-mancante-"));
const data = join(base, "dati");
const officina = join(base, "Officina");
const spostata = join(base, "Officina-spostata");
const magazzino = join(base, "Magazzino");
const scorte = join(base, "Scorte");
const files = {
  "Officina/a.txt": "primo\n",
  "Officina/b.txt": "secondo\n",
  "Officina/lento.txt": "lettura in corso\n",
  "Officina/src/c.cs": "class C {}\n",
  "Magazzino/m.txt": "magazzino\n",
  "Magazzino/note.md": "# Note\n",
  "Scorte/s.txt": "scorte\n",
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(base, p, ".."), { recursive: true });
  writeFileSync(join(base, p), t);
}

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  " } ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

/** Una cartella appena lasciata può restare occupata per un attimo (antivirus, indicizzazione): si riprova. */
async function move(from, to) {
  for (let i = 0; ; i++) {
    try {
      return renameSync(from, to);
    } catch (e) {
      if (i > 40) throw e;
      await sleep(100);
    }
  }
}

/** Lancio successivo, che consegna il percorso al Fantino già aperto con gli stessi dati (REQ-39). */
function launch(argv) {
  const env = { ...process.env, FANTINO_DATA: data, WEBVIEW2_USER_DATA_FOLDER: join(data, "webview") };
  delete env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS;
  const p = spawn(exe(), argv, { cwd: base, env });
  return new Promise((ok) => {
    const timer = setTimeout(() => { p.kill(); ok(null); }, 5000);
    p.on("exit", (code) => { clearTimeout(timer); ok(code); });
  });
}

const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.active = () => qs(".tab.on .name")?.textContent ?? "";
  window.tabs = () => [...document.querySelectorAll(".tab .name")].map((t) => t.textContent);
  window.tab = (name) => [...document.querySelectorAll(".tab")].find((t) => t.querySelector(".name").textContent === name);
  window.ftabs = () => [...document.querySelectorAll(".ftab .name")].map((t) => t.textContent);
  window.ftab = (name) => [...document.querySelectorAll(".ftab")].find((t) => t.querySelector(".name").textContent === name);
  window.rows = () => document.querySelectorAll("#tree .row").length;
  window.row = (p) => qs('#tree .row[data-path="' + p + '"]');
  window.openRow = (p) => row(p).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  window.text = () => [...document.querySelectorAll("#editor .cm-line")].map((l) => l.textContent).join("\\n");
  window.notice = () => (qs("#notice").hidden ? "" : qs("#notice").textContent);
  window.errors = [];
  addEventListener("error", (e) => errors.push(String(e.message)));
  addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

await pilota({ repo: magazzino, out: base, data, recent: [magazzino, scorte] }, async ({ js, until, key, type, cdp, text }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await until(`active() === "Magazzino" && !!row("m.txt")`);
  check("REQ-39 il secondo lancio apre Officina nella stessa finestra", (await launch([officina])) === 0);
  await until(`active() === "Officina" && !!row("a.txt")`);
  await js(`qs("#tree .row:not([data-path]) i.closed")?.click()`);
  await until(`!!row("src/c.cs")`);

  // a.txt: testo sospeso perché il file è cambiato su disco (REQ-99); b.txt: salvataggio non riuscito (REQ-96).
  await js(`openRow("a.txt")`);
  await until(`qs(".ftab.on .name")?.textContent === "a.txt" && qs("#editor .cm-content")?.contentEditable === "true"`);
  await js(`qs("#editor .cm-content").focus()`);
  await type("mio testo ");
  writeFileSync(join(officina, "a.txt"), "esterno\n");
  await until(`notice().includes("cambiato su disco")`);
  await js(`openRow("b.txt")`);
  await until(`qs(".ftab.on .name")?.textContent === "b.txt" && qs("#editor .cm-content")?.contentEditable === "true"`);
  chmodSync(join(officina, "b.txt"), 0o444);
  await js(`qs("#editor .cm-content").focus()`);
  await type("altro testo ");
  await until(`notice().includes("Salvataggio non riuscito")`);
  await js(`openRow("src/c.cs")`);
  await until(`qs(".ftab.on .name")?.textContent === "c.cs"`);
  check("REQ-86 tre schede, due con il segno di avviso", (await js(`ftabs().join()`)) === "a.txt,b.txt,c.cs" && (await js(`document.querySelectorAll(".ftab .warn").length`)) === 2);

  // Si passa a Magazzino e Officina viene spostata.
  await js(`const original = window.fetch;
    window.fetch = async (url, init) => {
      const result = await original(url, init);
      if (String(url).endsWith("/read_doc")) await new Promise((ok) => { window.release = ok; });
      return result;
    };
    openRow("lento.txt")`);
  await until(`!!window.release`);
  await js(`tab("Magazzino").click()`);
  await until(`active() === "Magazzino" && !!row("m.txt")`);
  await move(officina, spostata);

  // REQ-30: la scheda resta, il progetto si apre vuoto con le sole schede di testo non salvato.
  await js(`tab("Officina").click()`);
  await until(`active() === "Officina" && qs("#status").textContent.includes("non esiste più")`);
  await until(`ftabs().length === 2 && !!qs("#editor .cm-content")`);
  check("REQ-30 la barra di stato dice che il percorso non esiste più", (await text("#status")) === `${officina} non esiste più`, await text("#status"));
  check("REQ-30 la scheda del progetto resta ed è attiva", (await js(`tabs().join()`)) === "Magazzino,Officina" && (await js(`active()`)) === "Officina");
  check("REQ-30 albero vuoto", (await js(`rows()`)) === 0, String(await js(`rows()`)));
  check("REQ-30 solo le schede con testo non salvato", (await js(`ftabs().join()`)) === "a.txt,b.txt", await js(`ftabs().join()`));
  await js(`window.fetch = original; release()`);
  await sleep(200);
  check("REQ-30 una lettura tardiva non riapre una scheda salvata", (await js(`ftabs().join()`)) === "a.txt,b.txt");
  await js(`ftab("a.txt").click()`);
  await until(`qs(".ftab.on .name")?.textContent === "a.txt" && text().includes("mio testo")`);
  check("REQ-30 il testo non salvato si legge", (await js(`text()`)).startsWith("mio testo primo"), await js(`text()`));
  check("REQ-101 la barra dice che il file non c'è più", (await js(`notice()`)).includes("eliminato dal disco"), await js(`notice()`));
  await js(`qs("#editor .cm-content").focus()`);
  await key("a", { ctrl: true });
  const menu = await js(`(() => {
    const r = qs("#editor .cm-line").getBoundingClientRect();
    qs("#editor .cm-line").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));
    const m = qs("#menu");
    const items = [...m.querySelectorAll("button")].map((b) => b.firstChild.textContent + (b.disabled ? " (off)" : ""));
    m.hidePopover();
    return items.join();
  })()`);
  check("REQ-30 il testo si seleziona e si copia", (await js(`getSelection().toString().includes("mio testo")`)) && menu.includes("Copia") && !menu.includes("Copia (off)"), menu);
  check("REQ-30 comandi del progetto disattivati", await js(`qs("#btn-filter").disabled && qs("#btn-search").disabled && qs("#btn-all").disabled && qs("#btn-locate").disabled`));
  await key("f", { ctrl: true, shift: true });
  await key("n", { ctrl: true, shift: true });
  await sleep(200);
  check("REQ-30 niente ricerca su un progetto che non esiste", await js(`!qs("#search").open && qs("#names").hidden`));

  await key("z", { ctrl: true });
  check("REQ-30 il recupero non permette di annullare il testo o ricreare il file", await js(`text().includes("mio testo") && !qs("#notice button")`));
  check("REQ-101 «Ricrea il file» non ricrea la cartella del progetto", !existsSync(officina) && (await js(`text()`)).includes("mio testo"));

  // Il testo si perde solo con la conferma: chiusura della scheda del file, poi della finestra.
  await js(`ftab("a.txt").querySelector("button").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  check("REQ-85 conferma alla chiusura della scheda", (await text("dialog.confirm .title")).startsWith("a.txt non è stato salvato"), await text("dialog.confirm .title"));
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Annulla").click()`);
  await until(`!qs("dialog.confirm[open]") && !document.body.inert`);
  check("REQ-30 con «Annulla» la scheda resta", (await js(`ftabs().join()`)) === "a.txt,b.txt");
  await js(`qs("#win-close").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  const list = await text("dialog.confirm .list");
  check("REQ-31 la chiusura della finestra elenca il testo del progetto spostato", list.startsWith("Officina") && list.includes("a.txt") && list.includes("b.txt"), list);
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Annulla").click()`);
  await until(`!qs("dialog.confirm[open]") && !document.body.inert`);

  // Cambio di progetto e ritorno: il testo è ancora lì.
  await js(`tab("Magazzino").click()`);
  await until(`active() === "Magazzino" && !!row("m.txt")`);
  check("tornando su un progetto che esiste l'albero c'è di nuovo", (await js(`rows()`)) > 0 && !(await js(`qs("#btn-filter").disabled`)));

  // REQ-39: un nuovo lancio sul percorso che non esiste più porta alla scheda con il testo non salvato.
  check("REQ-39 il secondo lancio sul percorso mancante termina", (await launch([officina])) === 0);
  await until(`active() === "Officina" && ftabs().length === 2`);
  check("REQ-30 REQ-39 il secondo lancio attiva la scheda del progetto mancante", (await text("#status")) === `${officina} non esiste più` && (await js(`rows()`)) === 0, await text("#status"));

  // Il percorso torna: al clic successivo il progetto si apre normalmente e il testo non salvato c'è ancora.
  await move(spostata, officina);
  await js(`tab("Officina").click()`);
  await until(`!!row("a.txt") && qs("#status").textContent.includes("pronto")`);
  await until(`qs(".ftab.on") && text().includes("mio testo")`);
  check("REQ-30 il progetto torna e si apre normalmente", (await js(`rows()`)) > 0 && (await js(`ftabs().join()`)) === "a.txt,b.txt");
  await js(`ftab("a.txt").click()`);
  await until(`qs(".ftab.on .name")?.textContent === "a.txt" && notice().includes("cambiato su disco")`);
  check("REQ-30 REQ-99 il testo non salvato c'è ancora e il disco non è stato toccato", (await js(`text()`)).includes("mio testo") && readFileSync(join(officina, "a.txt"), "utf8") === "esterno\n");
  check("REQ-30 comandi del progetto di nuovo attivi", await js(`!qs("#btn-filter").disabled && !qs("#btn-search").disabled`));
  chmodSync(join(officina, "b.txt"), 0o666);
  await sleep(3200);
  check("REQ-94 al ritorno del file identico si salva anche senza cambiare scheda", readFileSync(join(officina, "b.txt"), "utf8").startsWith("altro testo"));

  // Il progetto sparisce di nuovo e lo si chiude: «Chiudi senza salvare» perde il testo, come previsto.
  await js(`tab("Magazzino").click()`);
  await until(`active() === "Magazzino"`);
  await move(officina, spostata);
  await js(`tab("Officina").click()`);
  await until(`active() === "Officina" && qs("#status").textContent.includes("non esiste più")`);
  await js(`tab("Officina").querySelector("button").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  check("REQ-27 chiudendo il progetto mancante compare la conferma", (await text("dialog.confirm .title")) === "Il progetto Officina ha file non salvati", await text("dialog.confirm .title"));
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Chiudi senza salvare").click()`);
  await until(`active() === "Magazzino" && !tab("Officina") && !document.body.inert`);
  check("REQ-27 «Chiudi senza salvare» chiude il progetto", (await js(`tabs().join()`)) === "Magazzino");

  // Senza testo non salvato il comportamento non cambia: la scheda sparisce e resta il progetto di prima.
  check("REQ-39 il secondo lancio apre Scorte", (await launch([scorte])) === 0);
  await until(`active() === "Scorte" && !!row("s.txt")`);
  await js(`openRow("s.txt")`);
  await until(`qs(".ftab.on .name")?.textContent === "s.txt"`);
  const solution = join(scorte, "Prodotti.slnx");
  writeFileSync(solution, "<Solution/>");
  await launch([solution]);
  await until(`active() === "Prodotti"`);
  await js(`qs('[data-view="folders"]').click()`);
  await until(`!!row("s.txt")`);
  await js(`openRow("s.txt")`);
  await until(`text().includes("scorte")`);
  await js(`qs("#editor .cm-content").focus()`);
  await type("rimane ");
  writeFileSync(join(scorte, "s.txt"), "diverso\n");
  await until(`notice().includes("cambiato")`);
  await js(`tab("Magazzino").click()`);
  await until(`active() === "Magazzino"`);
  rmSync(scorte, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  await launch([scorte]);
  await until(`active() === "Prodotti" && text().includes("rimane")`);
  check("REQ-39 tra cartella e soluzione si recupera quella con testo non salvato", await js(`rows() === 0`));
  await js(`tab("Magazzino").click()`);
  await until(`active() === "Magazzino"`);
  await js(`tab("Scorte").click()`);
  await until(`!tab("Scorte")`);
  check("REQ-30 senza testo non salvato la scheda sparisce e resta il progetto di prima", (await js(`active()`)) === "Magazzino" && (await text("#status")) === `${scorte} non esiste più`, await text("#status"));
  await js(`openRow("note.md")`);
  await until(`text().includes("# Note") && qs("#mdpreview")?.hidden === false`);
  await js(`qs("#editor .cm-content").focus()`);
  await type("bozza ");
  writeFileSync(join(magazzino, "note.md"), "esterno\n");
  await until(`notice().includes("cambiato")`);
  await move(magazzino, join(base, "Altrove"));
  await js(`tab("Magazzino").click()`);
  await until(`qs("#btn-search").disabled && rows() === 0 && text().includes("bozza")`);
  await js(`qs("#strip-changes").click(); qs("#file").click();
    window.dispatchEvent(new KeyboardEvent("keydown", { altKey: true, code: "Digit1" }));
    qs("#editor .cm-gutters").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }))`);
  check("REQ-30 progetto attivo scomparso, testo visibile senza anteprima, blame o modifiche", await js(`!qs("#editor").hidden && qs("#mdpreview").hidden && !qs("#menu:popover-open") && !rows() && text().includes("bozza")`));
  await js(`qs("#win-close").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  const both = await text("dialog.confirm .list");
  check("REQ-31 due progetti mancanti nella stessa conferma", ["Magazzino", "note.md", "Prodotti", "s.txt"].every((s) => both.includes(s)), both);
  await key("Escape");
  await until(`!document.body.inert && text().includes("bozza")`);
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
});

await sleep(500);
for (const d of [officina, spostata]) try { chmodSync(join(d, "b.txt"), 0o666); } catch {}
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
