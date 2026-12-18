// Prova dal vivo schede, salvataggio, conflitti e menu su un progetto finto creato in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova/release/fantino.exe node tools/e2e/file.mjs
import { execFileSync, spawn } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = join(tmpdir(), `fantino-prova-file-${process.pid}`);
const repo = join(base, "Officina");
const other = join(base, "Magazzino");
const data = join(base, "dati");
const at = (p) => join(repo, p);
const bytes = (p) => readFileSync(at(p));
const disk = (p) => readFileSync(at(p), "latin1");
const BOM = "\xef\xbb\xbf";

function create() {
  rmSync(base, { recursive: true, force: true });
  const files = {
    "src/Ordini.cs": `${BOM}class Ordini\r\n{\r\n    int conta;\r\n}\r\n`,
    "src/Clienti.cs": "class Clienti\n{\n}\n",
    "src/Fornitori.cs": "class Fornitori\n{\n}\n",
    "src/Righe.cs": "class Righe\n{\n}\n",
    "Pages/Ordini/Index.razor": "<h1>Ordini</h1>\n",
    "Pages/Clienti/Index.razor": "<h1>Clienti</h1>\n",
    "note-1252.txt": "caff\xe8 lungo\r\n",
    "sola-lettura.txt": "non toccare\n",
    "lungo.txt": ("riga".repeat(60) + "\n").repeat(800),
    "bloccato.txt": "riservato",
    "dati.bin": "MZ\x00\x00\x01",
  };
  for (const [p, t] of Object.entries(files)) {
    mkdirSync(join(repo, p, ".."), { recursive: true });
    writeFileSync(at(p), Buffer.from(t, "latin1"));
  }
  mkdirSync(at("altri"));
  for (let i = 1; i <= 12; i++) writeFileSync(at(`altri/Modulo${String(i).padStart(2, "0")}.cs`), `class Modulo${i} {}\n`, { flag: "w" });
  writeFileSync(at("grande.txt"), "x".repeat(10 * 1024 * 1024 + 10));
  const git = (...a) => execFileSync("git", ["-c", "user.name=Prova", "-c", "user.email=prova@example.invalid", ...a], { cwd: repo });
  git("init", "-q");
  git("add", "-A");
  git("commit", "-q", "-m", "iniziale");
  chmodSync(at("sola-lettura.txt"), 0o444);
  mkdirSync(other, { recursive: true });
  git("-C", other, "init", "-q");
  writeFileSync(join(other, "Altro.cs"), "class Altro {}");
  git("-C", other, "add", "Altro.cs");
  git("-C", other, "commit", "-q", "-m", "iniziale");
  writeFileSync(join(other, "Altro.cs"), "class Altro { int valore; }");
  writeFileSync(join(other, "Scorte.cs"), "class Scorte {}\n");
}

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
async function waitFor(fn, ms = 8000) {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(50)) if (fn()) return true;
  return false;
}

/** Funzioni nella pagina per aprire i file dall'albero e leggere l'editor. */
const HELPERS = `
  window.t = {
    async expand() {
      for (let i = 0; i < 50; i++) {
        const r = [...document.querySelectorAll("#tree .row")].find((r) => !r.dataset.path && r.querySelector("i.closed"));
        if (!r) return;
        r.click();
        await new Promise((ok) => setTimeout(ok, 30));
      }
    },
    row: (p) => [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === p),
    async open(p) {
      await t.expand();
      t.row(p).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    },
    tabs: () => [...document.querySelectorAll(".ftab")].map((e) => e.querySelector(".name").textContent + (e.querySelector(".dir")?.textContent ? " " + e.querySelector(".dir").textContent : "")),
    active: () => document.querySelector(".ftab.on .name")?.textContent ?? "",
    text: () => [...document.querySelectorAll("#editor .cm-line")].map((l) => l.textContent).join("\\n"),
    focus: () => document.querySelector("#editor .cm-content").focus(),
    notice: () => (document.getElementById("notice").hidden ? "" : document.getElementById("notice").textContent),
    menu(el) {
      const r = el.getBoundingClientRect();
      el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));
      const m = document.getElementById("menu");
      return m?.matches(":popover-open") ? [...m.querySelectorAll("button")].map((b) => b.textContent + (b.disabled ? " (off)" : "")) : [];
    },
    closeMenu: () => document.getElementById("menu")?.hidePopover(),
  };`;

create();
const recent = [repo, other];
await launchApp({ repo, out: base, recent, data }, async ({ js, until, key, type, cdp, closes, text }) => {
  // La finestra di prova può non essere in primo piano: la pagina si comporta come se lo fosse.
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await until(`document.querySelectorAll("#tree .row").length > 3`);
  const status = () => text("#status");

  // REQ-81, REQ-82, REQ-79, REQ-80
  await js(`t.expand()`);
  await js(`t.row("src/Ordini.cs").click()`);
  await sleep(300);
  check("REQ-81 un clic nell'albero seleziona soltanto", (await js(`t.tabs().length`)) === 0);
  await js(`t.open("src/Ordini.cs")`);
  await until(`t.active() === "Ordini.cs"`);
  await js(`t.open("src/Ordini.cs")`);
  await sleep(300);
  check("REQ-81/82 il doppio clic apre una sola scheda", (await js(`t.tabs().length`)) === 1);
  check("REQ-79 suggerimento con il percorso", (await js(`document.querySelector(".ftab").title`)) === "src/Ordini.cs");
  check("REQ-9 percorso nella barra di stato", (await text("#file")).includes("Ordini.cs"));

  // REQ-107: apertura esclusiva su un file del progetto finto.
  const lock = spawn("powershell", ["-NoProfile", "-Command", "$f=[IO.File]::Open($env:LOCK_FILE,'Open','Read','None'); Write-Output 'ok'; [Console]::ReadLine(); $f.Dispose()"],
    { env: { ...process.env, LOCK_FILE: at("bloccato.txt") }, windowsHide: true });
  try {
    await new Promise((ok, fail) => { lock.stdout.once("data", ok); lock.once("exit", () => fail(Error("blocco non riuscito"))); });
    await js(`t.open("bloccato.txt")`);
    await until(`t.active() === "bloccato.txt" && !!document.querySelector("#infopane .info-reason")`);
    const reason = await text("#infopane .info-reason");
    check("REQ-107 REQ-103 file bloccato: scheda con il motivo", reason.startsWith("bloccato.txt non si può aprire come testo:") && reason.includes("bloccato da"), reason);
    await until(`!!document.querySelector("#infopane dl")`);
    check("REQ-189 file bloccato: dimensione e tipo", (await text("#infopane dl")).includes("Dimensione9 byte") && (await text("#infopane dl")).includes("TipoFile TXT"), await text("#infopane dl"));
    await js(`[...document.querySelectorAll(".ftab")].find((e) => e.querySelector(".name").textContent === "bloccato.txt").querySelector(".x").click()`);
    await until(`t.active() === "Ordini.cs"`);
  } finally { lock.stdin.end("\n"); }

  await js(`t.row("lungo.txt").click()`);
  await key("Enter");
  await until(`t.active() === "lungo.txt"`);
  check("REQ-81 Invio apre il file selezionato", true);
  await sleep(200);
  await js(`document.querySelector("#editor .cm-scroller").scrollTo(240, 3200)`);
  await sleep(200);
  await js(`document.querySelector(".ftab").click()`);
  await sleep(150);
  writeFileSync(at("lungo.txt"), disk("lungo.txt").replaceAll("riga", "test"));
  await js(`document.querySelectorAll(".ftab")[1].click()`);
  await sleep(250);
  check("REQ-98 aggiornamento di una scheda nascosta", await js(`t.text().includes("testtest")`));
  check("REQ-83 scorrimento e selezione nell'albero", await js(`Math.abs(document.querySelector("#editor .cm-scroller").scrollTop - 3200) < 3 && document.querySelector("#editor .cm-scroller").scrollLeft === 240 && t.row("lungo.txt").classList.contains("sel")`), await js(`[document.querySelector("#editor .cm-scroller").scrollTop, document.querySelector("#editor .cm-scroller").scrollLeft, t.row("lungo.txt").className].join()`));
  await key("F4", { ctrl: true });
  await until(`t.active() === "Ordini.cs"`);

  // REQ-94, REQ-95: salvataggio automatico dopo 2 secondi con BOM e CRLF conservati
  await js(`t.focus()`);
  await type("// nota\n");
  await sleep(1000);
  check("REQ-94 nessun salvataggio prima di 2 secondi", disk("src/Ordini.cs").startsWith(`${BOM}class`));
  const paused = await waitFor(() => disk("src/Ordini.cs") === `${BOM}// nota\r\nclass Ordini\r\n{\r\n    int conta;\r\n}\r\n`);
  check("REQ-94 salvato dopo la pausa", paused, JSON.stringify({ disk: disk("src/Ordini.cs"), notice: await js(`t.notice()`), status: await status() }));

  // REQ-97: annulla dopo il salvataggio, il testo annullato si salva
  await key("z", { ctrl: true });
  check("REQ-97 annulla dopo il salvataggio", await waitFor(() => disk("src/Ordini.cs") === `${BOM}class Ordini\r\n{\r\n    int conta;\r\n}\r\n`, 5000), JSON.stringify(disk("src/Ordini.cs")));
  await key("z", { ctrl: true, shift: true });
  check("REQ-97 ripeti con Ctrl+Shift+Z", (await js(`t.text()`)).startsWith("// nota"));
  await key("s", { ctrl: true });
  await until(`document.getElementById("status").textContent === "Salvato"`);
  check("REQ-94 Ctrl+S salva subito", disk("src/Ordini.cs").startsWith(`${BOM}// nota\r\n`));

  // REQ-98: cambio esterno senza testo non salvato
  await js(`t.open("src/Clienti.cs")`);
  await until(`t.active() === "Clienti.cs"`);
  writeFileSync(at("src/Clienti.cs"), "class Clienti\n{\n    // da un agente\n}\n");
  check("REQ-98 la scheda si aggiorna da sola", await js(`new Promise(async (ok) => { for (let i = 0; i < 200; i++) { if (t.text().includes("da un agente")) return ok(true); await new Promise((r) => setTimeout(r, 50)); } ok(false); })`));
  check("REQ-98 nessun segno dopo la ricarica", (await js(`!!document.querySelector(".ftab.on .warn")`)) === false);

  // REQ-99: cambio esterno con testo non salvato
  await js(`t.focus()`);
  await type("// mio\n");
  writeFileSync(at("src/Clienti.cs"), "class Clienti { /* esterno */ }\n");
  await until(`t.notice().includes("Il file è cambiato su disco")`);
  check("REQ-99 barra del conflitto", true);
  check("REQ-86 segno ! sulla scheda", await js(`!!document.querySelector(".ftab.on .warn")`));
  await key("s", { ctrl: true });
  await sleep(2600);
  check("REQ-99 nessun salvataggio, nemmeno con Ctrl+S", disk("src/Clienti.cs") === "class Clienti { /* esterno */ }\n", disk("src/Clienti.cs"));
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Salva il mio testo").click()`);
  check("REQ-99 «Salva il mio testo»", await waitFor(() => disk("src/Clienti.cs").startsWith("// mio\n")), disk("src/Clienti.cs"));
  await until(`t.notice() === "" && !document.querySelector(".ftab.on .warn")`);
  await js(`t.focus()`);
  await type("x");
  writeFileSync(at("src/Clienti.cs"), "class Clienti { /* ancora esterno */ }\n");
  await until(`t.notice().includes("cambiato")`);
  // La modifica avviene nello stesso turno, prima della risposta alla lettura.
  await js(`document.querySelector("#notice button").click(); t.focus(); document.execCommand("insertText", false, "durante")`);
  await sleep(350);
  check("REQ-99 la ricarica non cancella la digitazione successiva", await js(`t.text().includes("durante") && t.notice().includes("cambiato")`));
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Ricarica dal disco").click()`);
  check("REQ-99 «Ricarica dal disco»", await js(`new Promise(async (ok) => { for (let i = 0; i < 100; i++) { if (t.text().includes("ancora esterno") && !t.notice()) return ok(true); await new Promise((r) => setTimeout(r, 50)); } ok(false); })`));

  // REQ-94: cambio di scheda e finestra non attiva salvano subito
  await js(`t.focus()`);
  await type("// a ");
  await js(`t.open("src/Fornitori.cs")`);
  const switched = await waitFor(() => disk("src/Clienti.cs").includes("// a "), 1500);
  check("REQ-94 salvato al cambio di scheda", switched, JSON.stringify({ disk: disk("src/Clienti.cs"), active: await js(`t.active()`), notice: await js(`t.notice()`), tabs: await js(`t.tabs()`) }));
  await until(`t.active() === "Fornitori.cs"`);
  await js(`t.focus()`);
  await type("// b ");
  await js(`window.dispatchEvent(new Event("blur"))`);
  const blurred = await waitFor(() => disk("src/Fornitori.cs").startsWith("// b "), 1500);
  check("REQ-94 salvato quando la finestra perde lo stato attivo", blurred, JSON.stringify({ disk: disk("src/Fornitori.cs"), notice: await js(`t.notice()`), status: await status(), text: await js(`t.text()`) }));

  // REQ-100: eliminato senza testo non salvato
  await sleep(500);
  unlinkSync(at("src/Fornitori.cs"));
  await until(`!t.tabs().includes("Fornitori.cs")`);
  check("REQ-100 la scheda si chiude", true);
  check("REQ-100 messaggio nella barra di stato", (await status()).includes("Fornitori.cs è stato eliminato"), await status());

  // REQ-101: eliminato con testo non salvato
  await js(`t.open("src/Righe.cs")`);
  await until(`t.active() === "Righe.cs"`);
  await js(`t.focus()`);
  await type("// salvami\n");
  unlinkSync(at("src/Righe.cs"));
  await until(`t.notice().includes("Il file è stato eliminato dal disco")`);
  check("REQ-101 nome barrato", await js(`!!document.querySelector(".ftab.on.gone")`));
  await key("s", { ctrl: true });
  await sleep(2600);
  check("REQ-101 mai ricreato da solo", !existsSync(at("src/Righe.cs")));
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Ricrea il file").click()`);
  check("REQ-101 «Ricrea il file»", await waitFor(() => existsSync(at("src/Righe.cs")) && disk("src/Righe.cs").startsWith("// salvami\nclass Righe")));

  // REQ-102: sola lettura
  await js(`t.open("sola-lettura.txt")`);
  await until(`t.active() === "sola-lettura.txt"`);
  check("REQ-102 lucchetto sulla scheda", await js(`!!document.querySelector(".ftab.on .lock")`));
  await js(`t.focus()`);
  await type("zzz");
  await sleep(300);
  check("REQ-102 il testo non cambia", !(await js(`t.text()`)).includes("zzz") && disk("sola-lettura.txt") === "non toccare\n");
  check("REQ-102 «File in sola lettura»", (await status()) === "File in sola lettura", await status());
  check("REQ-11 Taglia e Incolla disattivati in sola lettura", JSON.stringify(await js(`t.menu(document.querySelector("#editor .cm-content"))`)) === JSON.stringify(["TagliaCtrl+X (off)", "CopiaCtrl+C (off)", "IncollaCtrl+V (off)", "Seleziona tuttoCtrl+A", "Mostra cronologia"]));
  await js(`t.closeMenu()`);

  // REQ-103: binario
  await js(`t.open("dati.bin")`);
  await sleep(500);
  await until(`t.active() === "dati.bin" && !!document.querySelector("#infopane dl")`);
  check("REQ-103 il binario si apre nella sua scheda con le informazioni", (await text("#infopane .info-reason")) === "dati.bin non si può aprire come testo: file binario" && await js(`document.getElementById("content").classList.contains("info")`));
  const infoText = await text("#infopane dl");
  check("REQ-189 nome, dimensione e tipo", ["Nomedati.bin", "Dimensione5 byte", "TipoFile BIN"].every((s) => infoText.includes(s)), infoText);
  check("REQ-189 i pulsanti del file", JSON.stringify(await js(`[...document.querySelectorAll("#infopane .info-actions button")].map((b) => b.textContent)`)) === JSON.stringify(["Apri con il programma predefinito", "Mostra nella cartella"]));
  await js(`[...document.querySelectorAll(".ftab")].find((e) => e.querySelector(".name").textContent === "dati.bin").querySelector(".x").click()`);
  await until(`t.active() === "sola-lettura.txt"`);
  check("REQ-103 chiusa la scheda torna il testo", await js(`!document.getElementById("content").classList.contains("info")`));

  // REQ-106: Windows-1252 e carattere non rappresentabile
  await js(`t.open("note-1252.txt")`);
  await until(`t.active() === "note-1252.txt"`);
  check("REQ-106 lettere accentate in Windows-1252", (await js(`t.text()`)).startsWith("caffè lungo"));
  await js(`t.focus()`);
  await type("però ");
  check("REQ-95 salvato in Windows-1252 con CRLF", await waitFor(() => disk("note-1252.txt") === "per\xf2 caff\xe8 lungo\r\n"), JSON.stringify(disk("note-1252.txt")));
  await type("✓");
  await until(`t.notice().includes("Salvataggio non riuscito")`);
  check("REQ-96 barra rossa con il motivo", (await js(`t.notice()`)).includes("«✓»") && (await js(`document.getElementById("notice").className`)) === "error");
  check("REQ-96 file intatto", disk("note-1252.txt") === "per\xf2 caff\xe8 lungo\r\n");

  // REQ-85: chiusura con salvataggio non riuscito
  await key("F4", { ctrl: true });
  await until(`!!document.querySelector("dialog.confirm[open]")`);
  check("REQ-85 conferma alla chiusura", (await text("dialog.confirm .title")).startsWith("note-1252.txt non è stato salvato: salvataggio non riuscito"), await text("dialog.confirm .title"));
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Annulla").click()`);
  await sleep(200);
  check("REQ-85 «Annulla» lascia la scheda aperta", (await js(`t.tabs()`)).includes("note-1252.txt"));
  await js(`t.focus()`); await key("z", { ctrl: true });
  check("REQ-96 tornando a un testo salvabile la barra sparisce", await js(`new Promise(async (ok) => { for (let i = 0; i < 100; i++) { if (!t.notice()) return ok(true); await new Promise((r) => setTimeout(r, 50)); } ok(false); })`));

  // REQ-109 - REQ-112: cerca e sostituisci
  await js(`t.open("src/Ordini.cs")`);
  await until(`t.active() === "Ordini.cs"`);
  await js(`t.focus()`);
  await key("f", { ctrl: true });
  await until(`!!document.querySelector(".cm-find")`);
  check("REQ-109 Ctrl+F senza riga di sostituzione", await js(`document.querySelector(".cm-find .row + .row").hidden`));
  check("REQ-109 comandi in italiano", (await text(".cm-find")).includes("PrecedenteSuccessivoSeleziona tutti"));
  await type("inesistente");
  await sleep(200);
  check("REQ-112 nessuna corrispondenza: casella rossa", await js(`document.querySelector(".cm-find input").classList.contains("bad")`));
  await js(`[...document.querySelectorAll(".cm-find label")][2].querySelector("input").click()`);
  await js(`{ const i = document.querySelector(".cm-find input"); i.value = "(conta"; i.dispatchEvent(new Event("input")); }`);
  await sleep(200);
  check("REQ-112 espressione non valida spiegata", (await js(`document.querySelector(".cm-find input").title`)).startsWith("Espressione regolare non valida"), await js(`document.querySelector(".cm-find input").title`));
  await js(`[...document.querySelectorAll(".cm-find label")][2].querySelector("input").click()`);
  await key("Escape");
  await js(`t.focus()`);
  await key("Home", { ctrl: true });
  await key("End", { shift: true });
  await key("r", { ctrl: true });
  await sleep(200);
  check("REQ-111 la selezione su una riga riempie la ricerca", (await js(`document.querySelector(".cm-find input").value`)) === "// nota");
  check("REQ-110 Ctrl+R mostra la sostituzione", !(await js(`document.querySelector(".cm-find .row + .row").hidden`)));
  await js(`{ const i = document.querySelector(".cm-find input"); i.value = "o"; i.dispatchEvent(new Event("input")); const r = document.querySelectorAll(".cm-find input:not([type=checkbox])")[1]; r.value = "0"; r.dispatchEvent(new Event("input")); }`);
  await js(`[...document.querySelectorAll(".cm-find button")].find((b) => b.textContent === "Sostituisci tutto").click()`);
  const replaced = await js(`t.text()`);
  await js(`t.focus()`);
  await key("z", { ctrl: true });
  check("REQ-97 «Sostituisci tutto» si annulla con un Ctrl+Z", !replaced.includes("o") && (await js(`t.text()`)).startsWith("// nota\nclass Ordini"), replaced);
  await key("Escape");

  // REQ-10, REQ-11, REQ-12, REQ-14, REQ-177: menu del clic destro
  await js(`t.focus()`);
  await key("Home", { ctrl: true });
  check("REQ-11 menu nel testo", JSON.stringify(await js(`t.menu(document.querySelector("#editor .cm-content"))`)) === JSON.stringify(["Vai alla dichiarazioneCtrl+B (off)", "TagliaCtrl+X (off)", "CopiaCtrl+C (off)", "IncollaCtrl+V", "Seleziona tuttoCtrl+A", "Mostra cronologia"]));
  const menuOpen = () => js(`document.getElementById("menu").matches(":popover-open")`);
  const openMenu = () => js(`document.querySelector("#editor .cm-content").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 600, clientY: 200 }))`);
  await openMenu();
  await js(`document.querySelector("#editor .cm-content").dispatchEvent(new PointerEvent("pointerup", { bubbles: true, button: 2 }))`);
  check("REQ-11 il menu resta aperto al rilascio del tasto destro", await menuOpen());
  await key("Escape");
  check("REQ-11 Esc chiude il menu", !(await menuOpen()));
  await openMenu();
  await js(`document.querySelector("footer").dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }))`);
  check("REQ-11 un clic fuori chiude il menu", !(await menuOpen()));
  await js(`t.closeMenu()`);
  await key("End", { shift: true });
  await js(`Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
    writeText: async () => { throw Error("negato"); }, readText: () => new Promise(ok => window.pasteLater = ok)
  }}); t.menu(document.querySelector("#editor .cm-content")); [...document.querySelectorAll("#menu button")].find((b) => b.textContent.startsWith("Taglia")).click()`);
  await sleep(100);
  check("REQ-11 Taglia con appunti negati conserva il testo", await js(`t.text().startsWith("// nota")`));
  await js(`t.menu(document.querySelector("#editor .cm-content")); [...document.querySelectorAll("#menu button")].find((b) => b.textContent.startsWith("Incolla")).click();
    document.querySelectorAll(".ftab")[1].click(); window.pasteLater("incolla in ritardo"); delete navigator.clipboard`);
  await sleep(100);
  check("REQ-11 Incolla non cambia scheda di destinazione", await js(`!t.text().includes("incolla in ritardo")`));
  await js(`document.querySelector(".ftab").click()`);
  check("REQ-14 nessun menu sulla barra di stato", (await js(`t.menu(document.querySelector("footer"))`)).length === 0);
  check("REQ-177 menu della scheda", JSON.stringify(await js(`t.menu(document.querySelector(".ftab"))`)) === JSON.stringify(["Copia percorso", "Mostra nella cartella", "Mostra cronologia", "ChiudiCtrl+W", "Chiudi le altre", "Chiudi tutte"]));
  await js(`t.closeMenu()`);
  await key("f", { ctrl: true, shift: true });
  await until(`document.getElementById("search").open`);
  check("REQ-12 menu nella casella della ricerca", (await js(`t.menu(document.getElementById("mask"))`)).length === 4);
  await js(`t.closeMenu(); document.getElementById("search").close()`);

  // REQ-88: nomi uguali con la cartella
  await js(`t.open("Pages/Ordini/Index.razor")`);
  await until(`t.active() === "Index.razor"`);
  await js(`t.open("Pages/Clienti/Index.razor")`);
  await sleep(400);
  const names = await js(`t.tabs()`);
  check("REQ-88 cartella accanto ai nomi uguali", names.includes("Index.razor Pages/Ordini") && names.includes("Index.razor Pages/Clienti"), names.join(", "));

  // REQ-87: molte schede
  for (let i = 1; i <= 12; i++) await js(`t.open("altri/Modulo${String(i).padStart(2, "0")}.cs")`);
  await until(`t.active() === "Modulo12.cs"`);
  check("REQ-87 pulsante con l'elenco dei file aperti", !(await js(`document.querySelector("#filetabs .more").hidden`)));
  check("REQ-87 la scheda attiva è visibile", await js(`{ const s = document.querySelector("#filetabs .strip").getBoundingClientRect(); const a = document.querySelector(".ftab.on").getBoundingClientRect(); a.left >= s.left - 1 && a.right <= s.right + 1 }`));

  const strip = await js(`(() => { const s = document.querySelector(".strip"); const r = s.getBoundingClientRect(); return [r.left + 20, r.top + 10, s.scrollLeft]; })()`);
  await cdp("Input.dispatchMouseEvent", { type: "mouseWheel", x: strip[0], y: strip[1], deltaX: 0, deltaY: -180 });
  await sleep(200);
  check("REQ-87 rotella sulla riga", (await js(`document.querySelector(".strip").scrollLeft`)) < strip[2]);
  const press = async (selector) => {
    const [x, y] = await js(`(() => { const r = document.querySelector($SEL).getBoundingClientRect(); return [r.left + 15, r.top + 10]; })()`.replace("$SEL", JSON.stringify(selector)));
    for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  };
  await press("#filetabs .more");
  await until(`document.querySelector("#tablist:popover-open") !== null`);
  await press("#tablist button");
  check("REQ-87 clic nell'elenco", await js(`t.active() === "Ordini.cs" && !document.querySelector("#tablist:popover-open")`));

  // REQ-104: file grande
  await js(`t.open("grande.txt")`);
  await until(`!!document.querySelector("dialog.confirm[open]")`);
  check("REQ-104 conferma per il file grande", (await text("dialog.confirm .title")).includes("molto grande"));
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Apri").click()`);
  await until(`t.active() === "grande.txt"`);
  check("REQ-104 aperto in sola lettura", await js(`!!document.querySelector(".ftab.on .lock")`));
  await key("F4", { ctrl: true });
  await sleep(300);

  // REQ-90: confronto in un'unica scheda «(modifiche)»
  await js(`document.querySelector('[data-view="changes"]').click()`);
  await until(`document.querySelectorAll(".change").length >= 2`);
  const change = (name) => js(`[...document.querySelectorAll(".change")].find((r) => r.querySelector(".name")?.textContent === ${JSON.stringify(name)}).click()`);
  await change("Ordini.cs");
  await until(`t.active() === "Ordini.cs (modifiche)"`);
  await change("Clienti.cs");
  await until(`t.active() === "Clienti.cs (modifiche)" && !!document.querySelector("#editor .cm-merge-b")`);
  check("REQ-90 una sola scheda «(modifiche)», riusata", (await js(`t.tabs().filter((n) => n.includes("(modifiche)")).length`)) === 1);
  check("REQ-90 nel confronto si può incollare", JSON.stringify(await js(`t.menu(document.querySelector("#editor .cm-content"))`)).includes('"IncollaCtrl+V"'));
  await js(`t.closeMenu()`);
  await js(`[...document.querySelectorAll("#tree .othershead")].find((r) => r.textContent === "Progetti recenti")?.click()`);
  await until(`!!document.querySelector(".change.other")`);
  await js(`document.querySelector(".change.other").click()`);
  await change("Altro.cs");
  await until(`t.text().includes("valore")`);
  check("REQ-91 confronto di un altro progetto", await js(`document.querySelector(".ftab.on").title === "Magazzino - Altro.cs" && document.querySelector(".tab.on .name").textContent === "Officina"`));
  await js(`document.querySelector('[data-view="folders"]').click()`);
  await sleep(300);

  // REQ-67 - REQ-71: bordo della colonna; `to` si conta dall'inizio della colonna, dopo la striscia dei pannelli (REQ-72).
  const stripWidth = await js(`Math.round(document.querySelector("aside").getBoundingClientRect().left)`);
  const drag = async (to) => {
    const r = await js(`(() => { const b = document.getElementById("splitter").getBoundingClientRect(); return [b.left + 2, b.top + 100]; })()`);
    await cdp("Input.dispatchMouseEvent", { type: "mousePressed", x: r[0], y: r[1], button: "left", clickCount: 1 });
    await cdp("Input.dispatchMouseEvent", { type: "mouseMoved", x: to + stripWidth, y: r[1], button: "left" });
    await cdp("Input.dispatchMouseEvent", { type: "mouseReleased", x: to + stripWidth, y: r[1], button: "left", clickCount: 1 });
    return js(`Math.round(document.querySelector("aside").getBoundingClientRect().width)`);
  };
  check("REQ-68 la colonna si stringe fino a 5 pixel", (await drag(50)) === 50 && (await drag(-100)) === 5);
  check("REQ-68 colonna stretta: il contenuto si taglia", await js(`getComputedStyle(document.querySelector("aside")).overflowX === "clip" && document.getElementById("files").getBoundingClientRect().left <= document.querySelector("aside").getBoundingClientRect().left + 6`));
  check("REQ-67 il bordo evidenziato è grigio", await js(`(() => { const s = document.getElementById("splitter"); s.classList.add("drag"); const c = getComputedStyle(s).backgroundColor; s.classList.remove("drag"); return c; })()`) === "rgb(110, 112, 115)");
  const wide = await drag(5000);
  check("REQ-68 l'area dei file resta di almeno 300 pixel", (await js(`Math.round(document.getElementById("files").getBoundingClientRect().width)`)) >= 299, String(wide));
  check("REQ-67 trascinando la colonna si allarga", (await drag(520)) === 520);
  check("REQ-70 larghezza ricordata", (await js(`localStorage.getItem("colonna")`)) === "520");
  const widths = () => js(`[document.querySelector("aside"), document.getElementById("files")].map((e) => Math.round(e.getBoundingClientRect().width))`);
  await cdp("Emulation.setDeviceMetricsOverride", { width: 700, height: 800, deviceScaleFactor: 0, mobile: false });
  await sleep(200);
  const narrow = await widths();
  await cdp("Emulation.clearDeviceMetricsOverride");
  await sleep(200);
  const back = await widths();
  check("REQ-69 finestra stretta: prima cede l'area dei file, poi la colonna", narrow[1] === 300 && narrow[0] === 400 - stripWidth && back[0] === 520, `${narrow} -> ${back}`);
  await js(`document.getElementById("splitter").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  check("REQ-71 doppio clic: larghezza iniziale", (await js(`Math.round(document.querySelector("aside").getBoundingClientRect().width)`)) === 390);

  // REQ-24, REQ-89: le schede appartengono al progetto
  await js(`t.open("src/Clienti.cs")`);
  await until(`t.active() === "Clienti.cs"`);
  await js(`t.focus()`);
  await type("// prima del cambio\n");
  const before = await js(`t.tabs()`);
  await js(`document.getElementById("btn-project").click()`);
  await sleep(300);
  await js(`[...document.querySelectorAll("#projects button")].find((b) => b.textContent.includes("Magazzino")).click()`);
  await until(`document.querySelector(".tab.on .name")?.textContent === "Magazzino"`);
  check("REQ-94 salvato al cambio di progetto", disk("src/Clienti.cs").includes("// prima del cambio\n"));
  check("REQ-89 il nuovo progetto ha le sue schede", (await js(`t.tabs().length`)) === 0);
  check("REQ-84 senza schede nessun percorso", (await text("#file")) === "");
  writeFileSync(at("src/Clienti.cs"), "class Clienti { /* mentre ero altrove */ }\n");
  await sleep(500);
  await js(`[...document.querySelectorAll(".tab")].find((b) => b.textContent.includes("Officina")).click()`);
  await until(`document.querySelector(".tab.on .name")?.textContent === "Officina"`);
  await sleep(300);
  check("REQ-24 tornando si ritrovano schede e scheda attiva", JSON.stringify(await js(`t.tabs()`)) === JSON.stringify(before) && (await js(`t.active()`)) === "Clienti.cs");
  check("REQ-25 la scheda corrisponde al disco", await js(`new Promise(async (ok) => { for (let i = 0; i < 100; i++) { if (t.text().includes("mentre ero altrove")) return ok(true); await new Promise((r) => setTimeout(r, 50)); } ok(false); })`));

  // REQ-27: chiusura di un progetto con un salvataggio sospeso
  await js(`[...document.querySelectorAll(".tab")].find((b) => b.textContent.includes("Magazzino")).click()`);
  await until(`document.querySelector(".tab.on .name")?.textContent === "Magazzino"`);
  await js(`t.open("Scorte.cs")`);
  await until(`t.active() === "Scorte.cs"`);
  await js(`t.focus()`);
  await type("// mio ");
  writeFileSync(join(other, "Scorte.cs"), "class Scorte { /* esterno */ }\n");
  await until(`t.notice().includes("cambiato")`);
  const closeTab = `[...document.querySelectorAll(".tab")].find((b) => b.textContent.includes("Magazzino")).querySelector("button").click()`;
  await js(closeTab);
  await until(`!!document.querySelector("dialog.confirm[open]")`);
  check("REQ-27 conferma alla chiusura del progetto", (await text("dialog.confirm .title")) === "Il progetto Magazzino ha file non salvati" && (await text("dialog.confirm .list")).includes("Scorte.cs: il file è cambiato su disco"));
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Annulla").click()`);
  await sleep(300);
  check("REQ-27 «Annulla» lascia il progetto aperto", (await js(`[...document.querySelectorAll(".tab .name")].map((n) => n.textContent)`)).includes("Magazzino"));
  await js(closeTab);
  await until(`!!document.querySelector("dialog.confirm[open]")`);
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Chiudi senza salvare").click()`);
  await until(`document.querySelector(".tab.on .name")?.textContent === "Officina"`);
  check("REQ-27 «Chiudi senza salvare» chiude senza scrivere", !(await js(`[...document.querySelectorAll(".tab .name")].map((n) => n.textContent)`)).includes("Magazzino") && readFileSync(join(other, "Scorte.cs"), "utf8") === "class Scorte { /* esterno */ }\n");
  await until(`t.active() === "Clienti.cs"`);

  // REQ-31: chiusura della finestra con un salvataggio sospeso, poi REQ-32 con tutto salvato
  await js(`t.focus()`);
  await type("// sospeso\n");
  writeFileSync(at("src/Clienti.cs"), "esterno\n");
  await until(`t.notice().includes("cambiato")`);
  await js(`document.getElementById("win-close").click()`);
  await until(`!!document.querySelector("dialog.confirm[open]")`);
  const list = await text("dialog.confirm .list");
  check("REQ-31 conferma con i file raggruppati per progetto", list.startsWith("Officina") && list.includes("src/Clienti.cs: il file è cambiato su disco"), list);
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Annulla").click()`);
  await sleep(500);
  check("REQ-31 «Annulla» lascia Fantino aperto", await js(`!document.querySelector("dialog.confirm[open]")`));
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Ricarica dal disco").click()`);
  await until(`t.notice() === ""`);
  await js(`t.focus()`);
  await type("// alla chiusura\n");
  const closing = closes();
  void js(`document.getElementById("win-close").click()`).catch(() => {});
  check("REQ-32 con tutto salvabile si chiude subito", await closing);
  check("REQ-31 il testo viene salvato alla chiusura", disk("src/Clienti.cs").includes("// alla chiusura\n"), disk("src/Clienti.cs"));
});

// REQ-29: riaprendo ricompaiono le schede e la scheda attiva
await launchApp({ repo, out: base, recent, data }, async ({ js, until }) => {
  await js(HELPERS);
  await until(`t.tabs().length > 0 && t.active() !== ""`);
  check("REQ-29 schede ritrovate alla riapertura", (await js(`t.tabs().length`)) > 10 && (await js(`t.active()`)) === "Clienti.cs", (await js(`t.tabs()`)).join(", "));
});

chmodSync(at("sola-lettura.txt"), 0o666);
// WebView2 può tenere ancora per poco i suoi file: la cartella temporanea si toglie appena possibile.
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
