// Prova dal vivo della barra di menu, di Ctrl+W e Ctrl+Shift+T e della conferma alla chiusura di un progetto
// (REQ-26, REQ-178, REQ-180, REQ-185). Solo Windows, su progetti finti in una cartella temporanea.
// Uso: node tools/e2e/menu.mjs
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-menu-"));
const projects = ["Officina", "Magazzino", "Scorte"].map((n) => join(base, n));
for (const p of projects) mkdirSync(p);
const lines = Array.from({ length: 300 }, (_, i) => `riga ${i + 1}`).join("\n");
for (const n of ["a", "b", "c"]) writeFileSync(join(projects[0], `${n}.txt`), `${n} ${lines}\n`);
writeFileSync(join(projects[1], "m.txt"), "magazzino\n");
writeFileSync(join(projects[2], "s.txt"), "scorte\n");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

await launchApp({ repo: projects[0], out: process.env.FANTINO_SHOTS ?? base, recent: projects, data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.names = (s) => [...document.querySelectorAll(s)].map((n) => n.textContent);
    window.row = (p) => [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === p);
    window.openRow = (p) => row(p).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    window.bar = () => getComputedStyle(qs("#menubar")).display !== "none";
    window.menuOpen = () => !!qs("#menu:popover-open");
    window.byText = (s, t) => [...document.querySelectorAll(s)].find((b) => b.textContent.startsWith(t));
    window.project = (n) => [...document.querySelectorAll("#projects:popover-open .project")].find((b) => b.querySelector(".name").textContent === n);
    window.ftabs = () => names(".ftab .name").join();
    window.active = () => qs(".ftab.on .name")?.textContent ?? "";
    window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  const arrow = async (k, code) => {
    for (const t of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type: t, key: k, code: k, windowsVirtualKeyCode: code });
  };
  const move = async (text) => {
    const r = await js(`(() => { const r = byText("#menubar button", "${text}").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: r[0], y: r[1] });
    await sleep(100);
  };
  for (const n of ["a", "b", "c"]) {
    await until(`!!row("${n}.txt")`);
    await js(`openRow("${n}.txt")`);
    await until(`active() === "${n}.txt"`);
  }

  // Barra di menu
  await js(`qs("#editor .cm-content").focus()`);
  await js(`qs("#btn-menu").click()`);
  check("REQ-180 la barra prende il posto delle schede", await js(`bar() && getComputedStyle(qs("#tabs")).display === "none" && getComputedStyle(qs("#btn-project")).display === "none"`));
  check("REQ-180 menu della barra", (await js(`names("#menubar button").join()`)) === "File,Modifica,Cerca,Visualizza,Vai,Git,Esegui,Progetti recenti,Aiuto");
  check("REQ-180 si apre File", (await js(`qs("#menubar .on").textContent`)) === "File" && (await js(`qs("#menu button span").textContent`)) === "Apri...");
  await move("Visualizza");
  check("REQ-180 col mouse si passa a un altro menu", (await js(`names("#menu button span:first-child").join()`)).startsWith("Albero dei file,Modifiche,Git,Compilazione,Mostra blame") && await js(`bar()`), await js(`names("#menu button").join()`));
  check("REQ-180 «Modifiche» con Alt+0", (await js(`names("#menu button").join("|")`)).includes("ModificheAlt+0"));
  check("REQ-180 il menu sta sotto il suo nome", await js(`Math.abs(qs("#menu").getBoundingClientRect().left - qs("#menubar .on").getBoundingClientRect().left) < 2`));
  await move("Cerca");
  check("REQ-180 voci di Cerca", (await js(`names("#menu button").join("|")`)) === "Cerca nei fileCtrl+Shift+F|Cerca un file per nomeCtrl+Shift+N|Cerca nel file apertoCtrl+F|Sostituisci nel file apertoCtrl+R", await js(`names("#menu button").join("|")`));
  await arrow("ArrowLeft", 37);
  check("REQ-180 freccia sinistra cambia menu", (await js(`qs("#menubar .on").textContent`)) === "Modifica");
  for (const [k, c] of [["ArrowRight", 39], ["ArrowDown", 40]]) await arrow(k, c);
  check("REQ-180 freccia giù sceglie la voce", (await js(`document.activeElement.textContent`)).startsWith("Cerca un file per nome"), await js(`document.activeElement.textContent`));
  await key("Escape");
  check("REQ-180 Esc rimette le schede e il cursore nel file", await js(`!bar() && !menuOpen() && qs("#editor").contains(document.activeElement)`));
  await js(`qs("#btn-menu").click()`);
  for (const t of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type: t, x: 900, y: 500, button: "left", clickCount: 1 });
  check("REQ-180 un clic fuori rimette le schede", await js(`!bar() && !menuOpen()`));
  await js(`qs("#btn-menu").click(); byText("#menubar button", "Cerca").click(); byText("#menu button", "Cerca un file").click()`);
  check("REQ-180 la voce scelta si esegue", await js(`!bar() && !qs("#names").hidden && qs("#names").contains(document.activeElement)`));
  await key("Escape");

  // Aiuto e «Informazioni su Fantino».
  await js(`qs("#btn-menu").click()`);
  await move("Aiuto");
  check("REQ-690 voci di Aiuto", (await js(`names("#menu button").join("|")`)) === "Guida|Novità delle versioni|Segnala un problema|Informazioni su Fantino", await js(`names("#menu button").join("|")`));
  await js(`byText("#menu button", "Informazioni su Fantino").click()`);
  await until(`!!qs("dialog.about[open]")`);
  const about = await js(`qs("dialog.about dl").textContent`);
  check("REQ-690 versione, commit, sistema e progetto", /^Versione\d+\.\d+\.\d+/.test(about) && about.includes("Commit") && about.includes("Sistema") && about.includes("github.com/maxeo/fantino"), about);
  await shot("informazioni");
  await key("Escape");
  // La finestra viene rimossa dal gestore di «close», dopo l'evento della tastiera.
  await until(`!qs("dialog.about")`);
  check("REQ-690 Esc chiude la finestra", true);

  // Progetti recenti: voce a sé, subito con elenco e ricerca
  await js(`qs("#editor .cm-content").focus(); qs("#btn-menu").click()`);
  await move("Progetti recenti");
  await until(`!!qs("#projects:popover-open .project")`);
  const recents = `names("#projects .project .name").join()`;
  check("REQ-180 «Progetti recenti» mostra subito elenco e ricerca", (await js(recents)).includes("Magazzino") && await js(`bar() && !menuOpen() && document.activeElement.matches("#projects .find") && !byText("#projects button", "Apri")`), await js(recents));
  const at = await js(`(() => { const r = qs("#menubar .on").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.left - qs("#projects").getBoundingClientRect().left]; })()`);
  check("REQ-180 l'elenco sta sotto la voce", Math.abs(at[2]) < 2, String(at[2]));
  for (const t of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type: t, x: at[0], y: at[1], button: "left", clickCount: 1 });
  check("REQ-180 un clic sulla voce non chiude l'elenco", await js(`bar() && !!qs("#projects:popover-open")`));
  await js(`qs("#projects .find").focus()`);
  await type("sco");
  await arrow("ArrowLeft", 37);
  check("REQ-181 ricerca dalla barra", (await js(recents)) === "Scorte" && await js(`!!qs("#projects:popover-open")`), await js(recents));
  await js(`qs("#projects .find").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); byText("#menu button", "Seleziona tutto").click()`);
  check("REQ-12 il menu della ricerca lascia attivi i recenti", await js(`bar() && !menuOpen() && document.activeElement.matches("#projects:popover-open .find") && document.activeElement.selectionEnd === 3`));
  await move("File");
  check("REQ-180 dai recenti si torna a un altro menu", await js(`bar() && menuOpen() && !qs("#projects:popover-open")`));
  await arrow("ArrowLeft", 37);
  check("REQ-690 da File la freccia sinistra porta ad Aiuto", (await js(`qs("#menubar .on").textContent`)) === "Aiuto" && await js(`menuOpen()`));
  await arrow("ArrowLeft", 37);
  check("REQ-180 le frecce arrivano ai recenti", await js(`!!qs("#projects:popover-open") && qs("#projects .find").value === ""`));
  await arrow("ArrowLeft", 37);
  check("REQ-180 con la ricerca vuota le frecce cambiano menu", (await js(`qs("#menubar .on").textContent`)) === "Esegui" && await js(`!qs("#projects:popover-open")`));
  await move("Progetti recenti");
  await key("Escape");
  // Il mouse lasciato su «Progetti recenti» riaprirebbe i recenti alla prossima apertura della barra.
  await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: 900, y: 500 });
  check("REQ-180 Esc dai recenti rimette le schede e il cursore nel file", await js(`!bar() && !qs("#projects:popover-open") && qs("#editor").contains(document.activeElement)`));
  await js(`qs("#btn-project").click()`);
  await key("f", { ctrl: true, shift: true });
  await sleep(200);
  check("REQ-181 aprendo la ricerca nei file l'elenco si chiude", await js(`qs("#search").open && !qs("#projects:popover-open")`));
  await js(`qs("#search").close()`);
  await js(`qs("#editor .cm-content").focus(); qs("#btn-menu").click()`);
  await key("f", { ctrl: true, shift: true });
  await until(`qs("#search").open`);
  check("REQ-180 la scorciatoia chiude il menu File", await js(`!bar() && !menuOpen()`));
  await js(`qs("#search").close()`);
  await key("Escape");

  // Modifica
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("NUOVO");
  await js(`qs("#btn-menu").click(); byText("#menubar button", "Modifica").click()`);
  check("REQ-180 Annulla attivo, Ripeti spento", await js(`!byText("#menu button", "Annulla").disabled && byText("#menu button", "Ripeti").disabled`));
  await js(`byText("#menu button", "Annulla").click()`);
  check("REQ-180 Annulla toglie il testo", !(await js(`qs("#editor .cm-content").textContent.includes("NUOVO")`)));

  // REQ-84, REQ-185: Ctrl+W e Ctrl+Shift+T
  await js(`[...document.querySelectorAll(".ftab")].find((t) => t.textContent.includes("b.txt")).click()`);
  await until(`active() === "b.txt"`);
  await sleep(300);
  await js(`qs("#editor .cm-scroller").scrollTop = 2000`);
  await sleep(200);
  const line = `(() => { const box = qs("#editor .cm-scroller").getBoundingClientRect(); return [...document.querySelectorAll("#editor .cm-line")].find((l) => l.getBoundingClientRect().bottom > box.top + 1).textContent; })()`;
  const top = await js(line);
  await js(`qs("#btn-menu").click()`);
  await key("w", { ctrl: true });
  await until(`ftabs() === "a.txt,c.txt" && !document.body.inert`);
  check("REQ-180 Ctrl+W chiude anche il menu File", await js(`!bar() && !menuOpen()`));
  check("REQ-84 Ctrl+W chiude la scheda attiva", (await js(`active()`)) === "c.txt", await js(`active()`));
  await key("w", { ctrl: true });
  await until(`ftabs() === "a.txt" && !document.body.inert`);
  await key("t", { ctrl: true, shift: true });
  await until(`active() === "c.txt"`);
  await key("t", { ctrl: true, shift: true });
  await until(`active() === "b.txt"`);
  await sleep(200);
  check("REQ-185 le schede tornano nel loro posto", (await js(`ftabs()`)) === "a.txt,b.txt,c.txt", await js(`ftabs()`));
  check("REQ-185 torna lo scorrimento", top !== "riga 1" && (await js(line)) === top, `${top} -> ${await js(line)} ${await js(`qs("#editor .cm-scroller").scrollTop`)}`);
  await key("t", { ctrl: true, shift: true });
  await sleep(100);
  check("REQ-185 niente da riaprire", (await js(`qs("#status").textContent`)) === "Nessuna scheda da riaprire");
  await js(`qs(".ftab").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); byText("#menu button", "Chiudi tutte").click()`);
  await until(`ftabs() === "" && !document.body.inert`);
  for (const n of ["c.txt", "b.txt", "a.txt"]) {
    await key("t", { ctrl: true, shift: true });
    await until(`active() === "${n}"`);
  }
  check("REQ-177 «Chiudi tutte», e le schede si riaprono una alla volta", (await js(`ftabs()`)) === "a.txt,b.txt,c.txt", await js(`ftabs()`));
  await js(`[...document.querySelectorAll(".ftab")].find((t) => t.textContent.includes("b.txt")).click()`);
  await until(`active() === "b.txt"`);
  await key("w", { ctrl: true });
  await until(`ftabs() === "a.txt,c.txt" && !document.body.inert`);
  await js(`openRow("b.txt")`);
  await until(`active() === "b.txt"`);
  await js(`qs("#btn-menu").click()`);
  check("REQ-185 la scheda riaperta dall'albero esce dalla cronologia", await js(`byText("#menu button", "Riapri").disabled`));
  await key("Escape");
  await key("w", { ctrl: true });
  await until(`ftabs() === "a.txt,c.txt" && !document.body.inert`);
  rmSync(join(projects[0], "b.txt"));
  await sleep(500);
  await key("t", { ctrl: true, shift: true });
  await sleep(400);
  check("REQ-185 un file eliminato non si riapre e la barra di stato lo dice", (await js(`ftabs()`)) === "a.txt,c.txt" && /b\.txt/.test(await js(`qs("#status").textContent`)), await js(`qs("#status").textContent`));

  // REQ-26, REQ-178: conferma alla chiusura di un progetto
  for (const n of ["Magazzino", "Scorte"]) {
    if (n === "Scorte") {
      await js(`qs(".tab").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); byText("#menu button", "Chiudi le altre").click()`);
      await until(`!!qs("dialog.confirm[open]")`);
      await key("Escape");
      await until(`!document.body.inert`);
      check("REQ-178 Annulla mantiene il progetto attivo", await js(`qs(".tab.on .name").textContent === "Magazzino"`));
    }
    await js(`qs("#btn-project").click()`);
    await until(`!!project("${n}")`);
    await js(`project("${n}").click()`);
    await until(`qs(".tab.on .name")?.textContent === "${n}"`);
  }
  const title = `qs("dialog.confirm[open] .title")?.textContent`;
  await js(`[...document.querySelectorAll(".tab")].find((t) => t.textContent.includes("Magazzino")).querySelector("button").click()`);
  await until(`!!${title}`);
  check("REQ-26 la chiusura chiede conferma", (await js(title)) === "Chiudere il progetto Magazzino?" && (await js(`names("dialog.confirm button").join()`)) === "Chiudi,Annulla");
  await key("Escape");
  await until(`!document.body.inert`);
  check("REQ-26 Annulla lascia il progetto", (await js(`names(".tab .name").length`)) === 3);
  await until(`!!row("s.txt")`);
  await js(`openRow("s.txt")`);
  await until(`active() === "s.txt"`);
  await type("mio");
  writeFileSync(join(projects[2], "s.txt"), "esterno");
  await until(`qs("#notice").textContent.includes("cambiato")`);
  await js(`qs(".tab").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); byText("#menu button", "Chiudi le altre").click()`);
  await until(`!!${title}`);
  check("REQ-178 la conferma collettiva avvisa subito dei file non salvati", await js(`qs("dialog.confirm").textContent.includes("s.txt") && qs("dialog.confirm .primary").textContent === "Chiudi senza salvare"`));
  await key("Escape");
  await until(`!document.body.inert`);
  check("REQ-27 Annulla conserva schede e testo", await js(`names(".tab .name").length === 3 && qs("#editor").textContent.includes("mio")`));
  await js(`byText("#notice button", "Ricarica dal disco").click()`);
  await until(`qs("#notice").textContent === ""`);
  await js(`[...document.querySelectorAll(".tab")].find((t) => t.textContent.includes("Officina")).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })); byText("#menu button", "Chiudi le altre").click()`);
  await until(`!!${title}`);
  check("REQ-178 una conferma sola per più progetti", (await js(title)) === "Chiudere gli altri 2 progetti?" && (await js(`names("dialog.confirm .item").join()`)) === "Magazzino,Scorte");
  await js(`qs("dialog.confirm .primary").click()`);
  await until(`names(".tab .name").join() === "Officina" && !document.body.inert`);
  check("REQ-178 gli altri progetti si chiudono", true);
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));
});

for (let i = 0; i < 20; i++) {
  try {
    rmSync(base, { recursive: true, force: true });
    break;
  } catch {
    await sleep(500);
  }
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
