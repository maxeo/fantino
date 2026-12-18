// Prova dal vivo della modifica nel confronto (REQ-90): il lato «Su disco» è il testo del file, lo stesso della sua scheda.
// Uso: node tools/e2e/diffedit.mjs   (FANTINO_EXE indica l'eseguibile)
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-confronto-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const repo = join(base, "Officina");
const git = (...args) => execFileSync("git", ["-C", repo, ...args], { encoding: "utf8" });
const write = (name, text) => writeFileSync(join(repo, name), text);
/** Mentre Fantino sostituisce il file, per un istante può non esserci. */
const read = (name) => { try { return readFileSync(join(repo, name), "utf8"); } catch { return ""; } };

execFileSync("git", ["init", "-q", repo]);
write("uno.txt", "prima\r\ncentro\r\nfine\r\n");
write("due.txt", "a\nb\n");
write("via.txt", "via\n");
git("add", ".");
git("commit", "-qm", "base");
write("uno.txt", "prima\r\nCENTRO\r\nfine\r\n");
write("due.txt", "a\nB\n");
write("nuovo.txt", "nuovo\n");
// Secondo progetto, con un file modificato.
const other = join(base, "Magazzino");
execFileSync("git", ["init", "-q", other]);
writeFileSync(join(other, "scorte.txt"), "scorte\n");
execFileSync("git", ["-C", other, "add", "."]);
execFileSync("git", ["-C", other, "commit", "-qm", "base"]);
writeFileSync(join(other, "scorte.txt"), "scorte cambiate\n");
unlinkSync(join(repo, "via.txt"));

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.row = (n) => [...document.querySelectorAll("#tree .change")].find((r) => r.querySelector(".name")?.textContent === n);
  window.mode = (t) => qs('#diffmodes button[title="' + t + '"]').click();
  window.side = (s) => qs("#split .cm-merge-" + s);
  window.lines = (e) => [...e.querySelectorAll(".cm-line")].map((l) => l.textContent).join("|");
  window.right = () => side("b") ? lines(side("b")) : "";
  window.tabs = () => [...document.querySelectorAll("#filetabs .ftab")].map((t) => t.textContent.replace("×", "").trim()).join("|");
  window.tab = (n) => [...document.querySelectorAll("#filetabs .ftab")].find((t) => t.querySelector(".name").textContent === n);
  window.say = () => qs("#status").textContent;
  window.notice = () => qs("#notice").hidden ? "" : qs("#notice").textContent;
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;
const eventually = async (f) => { for (let i = 0; i < 200; i++) { if (f()) return true; await sleep(25); } return false; };

await launchApp({ repo, out, recent: [repo, other], data: join(base, "dati") }, async ({ js, until, key, type: insert, cdp, shot }) => {
  // Il completamento di CodeMirror guarda il testo poco dopo: cambiando scheda prima, nella pagina resta un suo errore senza effetti.
  const type = async (text) => { await insert(text); await sleep(250); };
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await js(`localStorage.removeItem("confronto"); qs('[data-view="changes"]').click()`);
  await until(`!!row("uno.txt")`);

  // Affiancato.
  await js(`row("uno.txt").click()`);
  await until(`tabs() === "uno.txt (modifiche)" && !qs("#diffmodes").hidden`);
  await js(`mode("Affiancato")`);
  await until(`right().includes("CENTRO")`);
  await js(`side("b").querySelector(".cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("X");
  check("REQ-90 si scrive nel lato «Su disco»", (await js(`right()`)) === "Xprima|CENTRO|fine|", await js(`right()`));
  await until(`side("b").querySelectorAll(".cm-changedLine").length === 2`);
  check("REQ-90 la riga cambiata si colora subito", true);
  await key("s", { ctrl: true });
  check("REQ-94 Ctrl+S salva il testo del confronto, REQ-95 con le stesse fini riga", await eventually(() => read("uno.txt") === "Xprima\r\nCENTRO\r\nfine\r\n"), JSON.stringify(read("uno.txt")));
  await type("Y");
  check("REQ-94 il testo si salva da solo", await eventually(() => read("uno.txt").startsWith("XYprima")));
  await sleep(600);
  await key("z", { ctrl: true });
  check("REQ-97 Ctrl+Z annulla anche dopo il salvataggio", (await js(`right()`)).startsWith("prima") || (await js(`right()`)).startsWith("Xprima"), await js(`right()`));
  await js(`side("a").querySelector(".cm-content").focus()`);
  await type("NO");
  check("REQ-230 il lato «Ultimo commit» resta in sola lettura", (await js(`lines(side("a"))`)) === "prima|centro|fine|", await js(`lines(side("a"))`));

  // Cambio di modalità con testo non salvato.
  await js(`side("b").querySelector(".cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("Q");
  await js(`mode("Unificato")`);
  await until(`!!qs("#editor .cm-deletedChunk")`);
  check("REQ-228 cambiando modalità il testo appena scritto resta", (await js(`lines(qs("#editor"))`)).startsWith("Q"), await js(`lines(qs("#editor"))`));
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("W");
  check("REQ-90 si scrive anche in «Unificato»", (await js(`lines(qs("#editor"))`)).startsWith("WQ"), await js(`lines(qs("#editor"))`));
  await shot("confronto-modifica");

  // Stessa scheda del file: testo non salvato e cronologia sono gli stessi.
  await js(`qs('[data-view="folders"]').click()`);
  await until(`!!qs('#tree .row[data-path="uno.txt"]')`);
  await js(`qs('#tree .row[data-path="uno.txt"]').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`tab("uno.txt")?.classList.contains("on") && lines(qs("#editor")).startsWith("WQ")`);
  check("REQ-90 la scheda del file ha lo stesso testo", true);
  await key("z", { ctrl: true });
  await until(`!lines(qs("#editor")).startsWith("WQ")`);
  check("REQ-97 e la stessa cronologia", true);
  await key("End", { ctrl: true });
  await type("coda");
  await js(`tab("uno.txt (modifiche)").click()`);
  await until(`!!qs("#editor .cm-changedLine") && lines(qs("#editor")).includes("coda")`);
  check("REQ-90 tornando al confronto si vede il testo scritto nel file", true);
  check("REQ-94 cambiando scheda il testo si salva", await eventually(() => read("uno.txt").endsWith("coda")), JSON.stringify(read("uno.txt")));

  // Il file cambia fuori da Fantino.
  await sleep(500);
  write("uno.txt", "prima\r\nda fuori\r\n");
  await until(`lines(qs("#editor")).includes("da fuori")`);
  check("REQ-98 il confronto segue il file cambiato su disco", true);
  await js(`tab("uno.txt").querySelector(".x").click()`);
  await until(`tabs() === "uno.txt (modifiche)"`);
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("mio ");
  write("uno.txt", "altro\r\n");
  await until(`notice().includes("cambiato su disco")`);
  check("REQ-99 con testo non salvato compare la barra e il testo resta", (await js(`lines(qs("#editor"))`)).startsWith("mio ") && read("uno.txt") === "altro\r\n");

  // Passando a un altro confronto il testo sospeso non si perde.
  await js(`qs('[data-view="changes"]').click()`);
  await until(`!!row("due.txt")`);
  await js(`row("due.txt").click()`);
  await until(`!!tab("due.txt (modifiche)") && lines(qs("#editor")).startsWith("a|B")`);
  check("REQ-90 il testo che non si può salvare resta nella scheda del file", await js(`!!tab("uno.txt")?.querySelector(".warn")`), await js(`tabs()`));
  await js(`tab("uno.txt").click()`);
  await until(`notice().includes("cambiato su disco")`);
  check("REQ-99 con il testo scritto", (await js(`lines(qs("#editor"))`)).startsWith("mio "));
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Ricarica dal disco").click()`);
  await until(`lines(qs("#editor")).startsWith("altro")`);

  // Chiusura del confronto con testo sospeso.
  await js(`tab("due.txt (modifiche)").click()`);
  await until(`lines(qs("#editor")).startsWith("a|B")`);
  await js(`qs("#editor .cm-content").focus()`);
  await key("End", { ctrl: true });
  await type("mio");
  write("due.txt", "fuori\n");
  await until(`notice().includes("cambiato su disco")`);
  await key("w", { ctrl: true });
  await until(`!!qs("dialog.confirm[open]")`);
  check("REQ-85 chiudendo il confronto con testo non salvato si chiede conferma", (await js(`qs("dialog.confirm .title").textContent`)).startsWith("due.txt non è stato salvato"));
  await js(`[...document.querySelectorAll("dialog.confirm button")].find((b) => b.textContent === "Annulla").click()`);
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Salva il mio testo").click()`);
  check("REQ-99 «Salva il mio testo» nel confronto", await eventually(() => read("due.txt") === "a\nB\nmio"), JSON.stringify(read("due.txt")));

  // File nuovo, file eliminato.
  await js(`row("nuovo.txt").click()`);
  await until(`!!tab("nuovo.txt (modifiche)") && lines(qs("#editor")).startsWith("nuovo")`);
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("Z");
  check("REQ-90 si scrive nel confronto di un file nuovo", (await js(`lines(qs("#editor"))`)).startsWith("Znuovo"), await js(`lines(qs("#editor")) + " | " + document.activeElement.outerHTML.slice(0, 80) + notice()`));
  await js(`row("via.txt").click()`);
  await until(`!!tab("via.txt (modifiche)") && !!qs("#editor .cm-deletedChunk")`);
  check("REQ-90 il file nuovo si modifica e si salva passando a un altro confronto", await eventually(() => read("nuovo.txt") === "Znuovo\n"), JSON.stringify(read("nuovo.txt")) + await js(`tabs() + (tab("nuovo.txt")?.title ?? "") + say()`));
  await js(`qs("#editor .cm-content").focus()`);
  await type("NO");
  check("REQ-90 il confronto di un file eliminato resta in sola lettura", !(await js(`lines(qs("#editor"))`)).includes("NO"));

  // Tornando al confronto si vede il file com'è adesso su disco.
  await js(`row("due.txt").click()`);
  await until(`!!tab("due.txt (modifiche)") && lines(qs("#editor")).startsWith("a|B|mio")`);
  await js(`tab("uno.txt").click()`);
  await until(`lines(qs("#editor")).startsWith("altro")`);
  write("due.txt", "a\ncambiato mentre era nascosto\n");
  await sleep(600);
  await js(`tab("due.txt (modifiche)").click()`);
  await until(`tab("due.txt (modifiche)").classList.contains("on") && lines(qs("#editor")).includes("mentre era nascosto")`);
  check("REQ-98 tornando al confronto il testo è quello su disco", true);

  // Durante il salvataggio si torna al confronto di prima, poi vince l'ultimo scelto e il testo scritto si salva.
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("K");
  await js(`row("nuovo.txt").click(); tab("due.txt (modifiche)").click()`);
  await until(`!!tab("nuovo.txt (modifiche)") && lines(qs("#editor")).startsWith("Znuovo")`);
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("V");
  await key("s", { ctrl: true });
  check("REQ-90 clic rapidi: ogni testo va nel suo file", await eventually(() => read("due.txt").startsWith("Ka\n") && read("nuovo.txt") === "VZnuovo\n"), JSON.stringify([read("due.txt"), read("nuovo.txt")]));

  // Lo stesso file da due progetti: un testo solo. I progetti recenti si leggono con la loro sezione aperta.
  await js(`[...document.querySelectorAll("#tree .othershead")].find((r) => r.textContent === "Progetti recenti")?.click()`);
  await until(`!!qs(".change.other")`);
  await js(`qs(".change.other").click()`);
  await until(`!!row("scorte.txt")`);
  await js(`row("scorte.txt").click()`);
  await until(`!!tab("scorte.txt (modifiche)") && lines(qs("#editor")).startsWith("scorte cambiate")`);
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("mie ");
  writeFileSync(join(other, "scorte.txt"), "da fuori\n");
  await key("s", { ctrl: true });
  await until(`notice().includes("cambiato su disco")`);
  await js(`qs(".change.other button").click()`);
  await until(`qs("#tabs .on")?.textContent.includes("Magazzino")`);
  await js(`qs('[data-view="folders"]').click()`);
  await until(`!!qs('#tree .row[data-path="scorte.txt"]')`);
  await js(`qs('#tree .row[data-path="scorte.txt"]').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`!!tab("scorte.txt")?.classList.contains("on") && lines(qs("#editor")).length > 1`);
  check("REQ-90 aperto dal suo progetto, il file ha il testo scritto nel confronto", (await js(`lines(qs("#editor"))`)).startsWith("mie scorte") && (await js(`notice()`)).includes("cambiato su disco"), await js(`lines(qs("#editor"))`));
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join(" | ")`));
});
await sleep(300);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
process.exit(failed ? 1 : 0);
