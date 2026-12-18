// Prova dal vivo dello scarto delle modifiche di un file (REQ-223 - REQ-227) e del confronto affiancato (REQ-228 -
// REQ-232). Solo Windows, su un repository finto; la configurazione globale di Git è un file temporaneo. Un file vuoto
// finisce nel Cestino vero.
// Uso: node tools/e2e/discard.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-scarto-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const repo = join(base, "Officina");
const git = (...args) => execFileSync("git", ["-C", repo, ...args], { encoding: "utf8" });
const write = (name, text) => writeFileSync(join(repo, name), text);
const read = (name) => readFileSync(join(repo, name), "utf8");
const lines = (n, f = (i) => `riga ${i}`) => Array.from({ length: n }, (_, i) => f(i + 1)).join("\n") + "\n";
// Una riga visibile su entrambi i lati deve superare la larghezza anche su uno schermo grande.
const CODE = lines(200, (i) => `        public int Valore${i} { get; set; }` + (i === 48 ? " // " + "x".repeat(500) : ""));

execFileSync("git", ["init", "-q", repo]);
write("Cassa.cs", CODE);
write("vecchio.txt", lines(12));
write("via.txt", "via\n");
write("foto.bin", Buffer.from([0, 1, 2]));
write("preparato.txt", "base\n");
git("add", ".");
git("commit", "-qm", "base");
const EDITED = CODE.split("\n").map((l, i) => (i === 49 ? "        public int Cambiato { get; set; }" : l)).filter((_, i) => i !== 99);
EDITED.splice(149, 0, "        // uno", "        // due", "        // tre");
const change = () => {
  write("Cassa.cs", EDITED.join("\n"));
  git("mv", "vecchio.txt", "nuovo nome.txt");
  write("nuovo nome.txt", lines(12) + "in fondo\n");
  unlinkSync(join(repo, "via.txt"));
  write("foto.bin", Buffer.from([0, 9, 9]));
  write("preparato.txt", "preparato\n");
  git("add", "preparato.txt");
  write("preparato.txt", "su disco\n");
  write("fantino-prova-nuovo.txt", "");
};
change();

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.say = () => qs("#status").textContent;
  window.alertText = () => qs("#alert").hidden ? "" : qs("#alert .title").textContent;
  window.rows = () => [...document.querySelectorAll("#tree .change:not(.head):not(.other):not(.othershead)")];
  window.row = (n) => rows().find((r) => r.querySelector(".name").textContent === n);
  window.dialog = () => qs("dialog.confirm[open]");
  window.texts = () => [...dialog().querySelectorAll(":scope > .text")].map((t) => t.textContent).join("|");
  window.button = (t) => [...dialog().querySelectorAll("button")].find((b) => b.textContent === t);
  window.tabs = () => [...document.querySelectorAll("#filetabs .ftab")].map((t) => t.textContent.replace("×", "").trim()).join("|");
  window.mode = (t) => qs('#diffmodes button[title="' + t + '"]');
  window.side = (s) => qs("#split .cm-merge-" + s);
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

const data = join(base, "dati");
await launchApp({ repo, out, recent: [repo], data }, async ({ js, until, key, type, cdp, shot, ram }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`rows().length === 6`);
  const menu = async (name) => {
    await js(`(() => { const r = row(${JSON.stringify(name)}); const b = r.getBoundingClientRect(); r.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: b.left + 60, clientY: b.top + 5 })); })()`);
    await until(`!!qs("#menu:popover-open button")`);
  };
  /** L'operazione di prima deve essere finita del tutto, altrimenti la voce è disattivata. */
  const open = async (name) => {
    for (let i = 0; i < 40; i++) {
      await menu(name);
      if (await js(`!qs("#menu button").disabled`)) return;
      await key("Escape");
      await sleep(50);
    }
    throw new Error(await js(`qs("#menu button").title`));
  };
  const ask = async (name) => {
    await js(`qs("#alert .x")?.click(); qs("#status").textContent = ""`);
    await open(name);
    await js(`qs("#menu button").click()`);
    await until(`!!dialog()`);
    return js(`({ title: dialog().querySelector(".title").textContent, text: texts(), focus: document.activeElement.textContent })`);
  };
  const answer = async (text) => {
    await js(`button(${JSON.stringify(text)}).click()`);
    await until(`!dialog()`);
  };
  const discard = async (name) => {
    await answer("Scarta");
    await until(`!row(${JSON.stringify(name)}) && qs("#gitop").hidden && say().includes(${JSON.stringify(name)}) && /scartate|Cestino/.test(say())`);
  };

  // Confronto: REQ-228, REQ-232.
  await js(`row("Cassa.cs").click()`);
  await until(`!!qs("#editor .cm-deletedChunk")`);
  check("REQ-228 due pulsanti, all'inizio «Unificato»", await js(`!qs("#diffmodes").hidden && mode("Unificato").classList.contains("on") && !mode("Affiancato").classList.contains("on")`));
  // REQ-90: il confronto già mostrato non si ricarica.
  await sleep(300);
  await js(`window.redraws = 0; window.watch = new MutationObserver((l) => (redraws += l.length)); watch.observe(qs("#content"), { childList: true, subtree: true }); qs("#status").textContent = ""; row("Cassa.cs").click()`);
  await until(`say().startsWith("Differenze")`);
  await sleep(200);
  check("REQ-90 un altro clic sullo stesso file non ricarica il confronto unificato", (await js(`redraws`)) === 0, `${await js(`redraws`)} cambiamenti`);
  await js(`watch.disconnect()`);
  await js(`mode("Affiancato").click()`);
  await until(`!!side("a") && !!side("b")`);
  await until(`!!side("b").querySelector(".cm-changedLine")`);
  check("REQ-229 intestazioni", await js(`[...document.querySelectorAll("#split .heads span")].map((s) => s.textContent).join("|")`) === "Ultimo commit|Su disco");
  check("REQ-229 righe tolte a sinistra, aggiunte a destra", await js(`side("a").textContent.includes("Valore50 ") && !side("a").textContent.includes("Cambiato") && side("b").textContent.includes("Cambiato")`));
  const color = (s) => js(`getComputedStyle(side("${s}").querySelector(".cm-changedLine")).backgroundColor`);
  check("REQ-229 rosso a sinistra e verde a destra", /^rgba\(160, 84, 88, 0\.25/.test(await color("a")) && /^rgba\(78, 153, 98, 0\.2/.test(await color("b")), `${await color("a")} ${await color("b")}`);
  // La selezione sta sotto il testo: si vede solo se i fondi delle righe cambiate sono trasparenti.
  for (const mode of ["Affiancato", "Unificato"]) {
    await js(`mode("${mode}").click()`);
    const pane = mode === "Affiancato" ? `side("b")` : `qs("#editor")`;
    await until(`!!${pane}?.querySelector(".cm-changedLine")`);
    await js(`${pane}.querySelector(".cm-content").focus()`);
    await key("a", { ctrl: true });
    await until(`!!${pane}.querySelector(".cm-selectionBackground")`);
    check(`REQ-90 nel confronto (${mode}) si vede il testo selezionato`, await js(`[...${pane}.querySelectorAll(".cm-changedLine, .cm-changedText")].every((e) => /^rgba\\(.*, 0(\\.\\d+)?\\)$/.test(getComputedStyle(e).backgroundColor))`));
    await shot(`selezione-${mode}`);
  }
  await js(`mode("Affiancato").click()`);
  await until(`!!side("b")?.querySelector(".cm-changedLine")`);
  check("REQ-229 parti invariate ripiegate", await js(`["a","b"].every((s) => /\\d+ righe invariate/.test(side(s).querySelector(".cm-collapsedLines").textContent))`));
  const height = () => js(`(() => { const at = (s, t) => [...side(s).querySelectorAll(".cm-line")].find((l) => l.textContent.includes(t))?.getBoundingClientRect().top; return ["Valore53 ", "Valore98 ", "Valore103 ", "Valore155 "].map((t) => Math.abs(at("a", t) - at("b", t))); })()`);
  const heights = await height();
  check("REQ-229 righe corrispondenti alla stessa altezza", heights.every((d) => d < 1), JSON.stringify(heights));
  check("REQ-229 colori del linguaggio sui due lati", await js(`["a","b"].every((s) => [...side(s).querySelectorAll(".cm-line span")].some((x) => getComputedStyle(x).color === "rgb(204, 120, 50)"))`));
  const edge = await js(`(() => { const h = qs("#split .heads").children[1].getBoundingClientRect().left, e = side("b").getBoundingClientRect().left; return Math.abs(h - e); })()`);
  check("le intestazioni sono sopra i loro testi", edge <= 2, String(edge));
  await js(`qs("#split .hbar").scrollLeft = 25`);
  await sleep(100);
  check("la barra in basso sposta i due lati", await js(`["a","b"].every((s) => side(s).querySelector(".cm-scroller").scrollLeft === 25)`));
  await js(`side("a").querySelector(".cm-scroller").scrollLeft = 12`);
  await sleep(100);
  check("spostando un lato in orizzontale si sposta l'altro", await js(`side("b").querySelector(".cm-scroller").scrollLeft === 12`));
  await shot("scarto-affiancato");
  const before = await js(`side("b").querySelectorAll(".cm-collapsedLines").length`);
  // REQ-90: il confronto già mostrato non si ricarica.
  await sleep(300);
  await js(`window.redraws = 0; window.watch = new MutationObserver((l) => (redraws += l.length)); watch.observe(qs("#content"), { childList: true, subtree: true }); qs("#status").textContent = ""; row("Cassa.cs").click()`);
  await until(`say().startsWith("Differenze")`);
  await sleep(200);
  check("REQ-90 un altro clic sullo stesso file non ricarica il confronto affiancato", (await js(`redraws`)) === 0, `${await js(`redraws`)} cambiamenti`);
  await js(`watch.disconnect()`);
  await js(`side("a").querySelector(".cm-collapsedLines").click()`);
  await sleep(150);
  check("REQ-229 le parti ripiegate si riaprono insieme", await js(`side("b").querySelectorAll(".cm-collapsedLines").length === ${before - 1} && side("a").querySelectorAll(".cm-collapsedLines").length === ${before - 1}`));
  await js(`[1,2,3,4].forEach(() => side("a").querySelector(".cm-collapsedLines")?.click())`);
  await js(`qs("#split .cm-mergeView").scrollTop = 1500`);
  await sleep(200);
  const tops = await js(`["a","b"].map((s) => side(s).getBoundingClientRect().top)`);
  check("REQ-230 i due lati scorrono insieme", tops[0] === tops[1] && tops[0] < 0, JSON.stringify(tops));
  check("REQ-230 il testo di prima è in sola lettura, quello su disco no", await js(`(() => { const of = (s) => side(s).querySelector(".cm-content"); of("a").focus(); return of("a").getAttribute("aria-readonly") === "true" && !of("b").hasAttribute("aria-readonly"); })()`));
  await type("xyz");
  check("REQ-230 scrivere nel testo di prima non lo cambia", !(await js(`side("a").textContent + side("b").textContent`)).includes("xyz") && read("Cassa.cs") === EDITED.join("\n"));
  await js(`side("b").querySelector(".cm-content").focus()`);
  await key("f", { ctrl: true });
  await until(`!!side("b").querySelector(".cm-panels")`);
  check("ricerca nel lato usato", true);
  const alignment = () => js(`(() => {
    const rows = (s) => [...side(s).querySelectorAll(".cm-line")];
    const left = rows("a").find(l => l.textContent.includes("Valore") && rows("b").some(r => r.textContent === l.textContent));
    const right = rows("b").find(r => r.textContent === left?.textContent);
    return left && right ? Math.abs(left.getBoundingClientRect().top - right.getBoundingClientRect().top) : -1;
  })()`);
  await sleep(150);
  const delta = await alignment();
  check("la ricerca non disallinea le righe", delta >= 0 && delta < 1, String(delta));
  await js(`side("b").querySelector(".cm-panels input").focus()`);
  await key("Escape");
  await js(`side("a").querySelector(".cm-content").focus()`);
  await key("f", { ctrl: true });
  await until(`!!side("a").querySelector(".cm-panels input")`);
  check("ricerca anche a sinistra", await js(`side("a").contains(document.activeElement)`));
  await key("Escape");
  console.log("Confronto affiancato - " + ram());
  for (const [sideName, expected] of [["a", CODE], ["b", EDITED.join("\n")]]) {
    await js(`side("${sideName}").querySelector(".cm-content").focus()`);
    await key("a", { ctrl: true });
    await sleep(100);
    const copied = await js(`(() => {
      const data = new DataTransfer();
      document.activeElement.dispatchEvent(new ClipboardEvent("copy", { bubbles: true, cancelable: true, clipboardData: data }));
      return data.getData("text/plain");
    })()`);
    check("REQ-230 copia lato " + sideName, copied.replace(/\r\n/g, "\n") === expected, String(copied.length));
    await key("Home", { ctrl: true });
  }
  // REQ-168: il confronto segue il disco senza tornare in cima.
  await js(`qs("#split .cm-mergeView").scrollTop = 700`);
  write("Cassa.cs", EDITED.join("\n").replace("// uno", "// uno e mezzo"));
  await sleep(1500);
  check("REQ-168 le parti riaperte restano aperte", await js(`!qs("#split .cm-collapsedLines")`));
  await js(`qs("#split .cm-mergeView").scrollTop = 2400`);
  await until(`side("b").textContent.includes("// uno e mezzo")`);
  await js(`qs("#split .cm-mergeView").scrollTop = 700`);
  check("REQ-168 il confronto aperto si aggiorna e resta dov'era", await js(`Math.abs(qs("#split .cm-mergeView").scrollTop - 700) < 60`), String(await js(`qs("#split .cm-mergeView").scrollTop`)));
  write("Cassa.cs", EDITED.join("\n"));

  // REQ-231: nuovo, eliminato, rinominato.
  await js(`row("via.txt").click()`);
  await until(`side("b")?.textContent.includes("File eliminato")`);
  check("REQ-231 file eliminato", await js(`side("a").textContent.includes("via")`));
  await shot("scarto-eliminato");
  await js(`row("nuovo nome.txt").click()`);
  await until(`qs("#split .heads span")?.textContent.includes("vecchio.txt")`);
  check("REQ-231 il vecchio nome sta a sinistra", await js(`qs("#split .heads span").textContent === "Ultimo commit - vecchio.txt"`));
  await js(`row("fantino-prova-nuovo.txt").click()`);
  await until(`side("a")?.textContent.includes("File nuovo")`);
  check("REQ-231 file nuovo", true);

  // REQ-223, REQ-224: menu e conferma.
  await menu("Cassa.cs");
  check("REQ-223 voce nel menu", await js(`qs("#menu button").textContent`) === "Scarta modifiche...Ctrl+Alt+Z");
  await key("Escape");
  let q = await ask("Cassa.cs");
  check("REQ-224 file modificato", q.title === "Scartare le modifiche a Cassa.cs?" && q.text === "Il file torna com'era nell'ultimo commit: si perdono 4 righe aggiunte e 2 tolte.", JSON.stringify(q));
  check("REQ-224 stato attivo su «Annulla»", q.focus === "Annulla", q.focus);
  await shot("scarto-conferma");
  await answer("Annulla");
  check("REQ-224 «Annulla» non tocca niente", read("Cassa.cs") === EDITED.join("\n"));

  // REQ-226: cambiato mentre la conferma è aperta.
  await ask("Cassa.cs");
  write("Cassa.cs", "scritto da un agente\n");
  await answer("Scarta");
  await until(`!!alertText()`);
  check("REQ-226 file cambiato intanto", await js(`alertText()`) === "Cassa.cs è cambiato su disco: controlla le modifiche e riprova" && read("Cassa.cs") === "scritto da un agente\n", await js(`alertText()`));
  write("Cassa.cs", EDITED.join("\n"));
  await until(`row("Cassa.cs").textContent.includes("+4")`);

  await ask("Cassa.cs");
  git("add", "Cassa.cs");
  await answer("Scarta");
  await until(`!!alertText()`);
  check("REQ-199 indice cambiato durante la conferma", (await js(`alertText()`)).includes("versione preparata") && git("show", ":Cassa.cs") === EDITED.join("\n"));
  git("reset", "-q", "HEAD", "--", "Cassa.cs");

  // REQ-225: scheda del file aperta.
  await js(`qs('[data-view="folders"]').click()`);
  await until(`[...document.querySelectorAll("#tree .row")].some((r) => r.textContent.includes("Cassa.cs"))`);
  await js(`[...document.querySelectorAll("#tree .row")].find((r) => r.textContent.includes("Cassa.cs")).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`tabs().includes("Cassa.cs") && !!qs("#editor .cm-line") && qs("#diffmodes").hidden`);
  check("i pulsanti spariscono nella scheda del file", true);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`!!row("Cassa.cs")`);
  // REQ-227: un altro programma tiene aperto il file.
  const held = execFileSync("powershell", ["-NoProfile", "-Command", `$p = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile','-Command',"[IO.File]::Open('${join(repo, "Cassa.cs")}','Open','Read','Read') | Out-Null; Start-Sleep 60"; $p.Id`], { encoding: "utf8" }).trim();
  await sleep(1500);
  await ask("Cassa.cs");
  await answer("Scarta");
  await until(`!!alertText()`);
  check("REQ-227 file usato da un altro programma", await js(`alertText()`) === "Impossibile scartare le modifiche a Cassa.cs: file bloccato da un altro programma" && read("Cassa.cs") === EDITED.join("\n"), await js(`alertText()`));
  execFileSync("taskkill", ["/F", "/PID", held], { stdio: "ignore" });
  await sleep(300);
  // Testo scritto e non ancora salvato: prima si salva, e la conferma conta anche quelle righe.
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("// scritto adesso\n");
  q = await ask("Cassa.cs");
  check("il testo della scheda si salva prima della conferma", q.text === "Il file torna com'era nell'ultimo commit: si perdono 5 righe aggiunte e 2 tolte.", q.text);
  await discard("Cassa.cs");
  check("REQ-225 file modificato", read("Cassa.cs") === CODE && (await js(`say()`)) === "Modifiche a Cassa.cs scartate", await js(`say()`));
  check("REQ-225 la scheda mostra il testo ripristinato", await js(`tabs().includes("Cassa.cs") && qs("#notice").hidden && !qs("#editor").textContent.includes("scritto adesso")`));

  // L'utente continua a scrivere mentre Git applica il filtro.
  write("Cassa.cs", "// prima\n" + CODE);
  await until(`!!row("Cassa.cs") && qs("#editor").textContent.includes("// prima")`);
  git("config", "filter.lento.smudge", "sleep 1; cat");
  write(".git/info/attributes", "Cassa.cs filter=lento\n");
  await ask("Cassa.cs");
  await answer("Scarta");
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("// durante\n");
  await until(`!row("Cassa.cs") && qs("#gitop").hidden && !qs("#notice").hidden`);
  check("REQ-196 il testo digitato durante lo scarto resta nella scheda", read("Cassa.cs") === CODE && await js(`qs("#editor").textContent.includes("// durante")`));
  await js(`[...qs("#notice").querySelectorAll("button")].find(b => b.textContent.includes("Ricarica")).click()`);
  await until(`qs("#notice").hidden`);
  unlinkSync(join(repo, ".git/info/attributes"));

  // Gli altri casi.
  q = await ask("nuovo nome.txt");
  check("REQ-224 file rinominato", q.text === "Il file torna a chiamarsi vecchio.txt: si perde 1 riga aggiunta.", q.text);
  await discard("nuovo nome.txt");
  check("REQ-225 file rinominato", read("vecchio.txt") === lines(12) && !existsSync(join(repo, "nuovo nome.txt")));
  q = await ask("foto.bin");
  check("REQ-224 file binario", q.text === "Il file torna com'era nell'ultimo commit: la versione attuale si perde.", q.text);
  await discard("foto.bin");
  q = await ask("preparato.txt");
  check("REQ-224 versione preparata", q.text === "Il file torna com'era nell'ultimo commit: si perdono 1 riga aggiunta e 1 tolta.|Si perde anche la versione preparata da un altro programma.", q.text);
  await discard("preparato.txt");
  await js(`row("via.txt").click(); qs("#tree").focus()`);
  await key("z", { ctrl: true, alt: true });
  await until(`!!dialog()`);
  check("REQ-223 Ctrl+Alt+Z sulla riga attiva", await js(`texts()`) === "Il file viene ripristinato com'era nell'ultimo commit.", await js(`texts()`));
  await js(`qs("#status").textContent = ""`);
  await discard("via.txt");
  check("REQ-225 file eliminato", read("via.txt") === "via\n");
  await js(`row("fantino-prova-nuovo.txt").click()`);
  await until(`tabs().includes("fantino-prova-nuovo.txt")`);
  q = await ask("fantino-prova-nuovo.txt");
  check("REQ-224 file nuovo", q.text === "Il file non è nell'ultimo commit: viene spostato nel Cestino.", q.text);
  await discard("fantino-prova-nuovo.txt");
  check("REQ-225 file nuovo nel Cestino, scheda chiusa", !existsSync(join(repo, "fantino-prova-nuovo.txt")) && (await js(`say() + tabs()`)).startsWith("fantino-prova-nuovo.txt spostato nel Cestino") && !(await js(`tabs()`)).includes("prova-nuovo"), await js(`say() + " / " + tabs()`));
  check("repository pulito", git("status", "--porcelain") === "", git("status", "--porcelain"));

  // Righe molto lunghe senza a capo finale e file vuoti.
  write("lungo.txt", "a".repeat(30000) + "prima");
  git("add", "lungo.txt");
  git("commit", "-qm", "riga lunga");
  write("lungo.txt", "b".repeat(30000) + "dopo");
  // Tra la creazione e il commit l'elenco può aver già mostrato il file come nuovo.
  await until(`row("lungo.txt")?.title.startsWith("Modificato:")`);
  await js(`row("lungo.txt").click()`);
  await until(`["a","b"].every(s => side(s)?.querySelector(".cm-changedLine") && side(s).querySelector(".cm-scroller").scrollWidth > 100000) && qs("#split .hbar").scrollWidth > 100000`);
  const scrolls = () => js(`[qs("#split .hbar"), ...["a","b"].map(s => side(s).querySelector(".cm-scroller"))].map(d => d.scrollLeft)`);
  for (const left of [10000, 80000, 25000]) {
    await js(`qs("#split .hbar").scrollLeft = ${left}`);
    await sleep(250);
    const pos = await scrolls();
    check("REQ-230 riga lunga senza a capo finale a " + left, pos.every(x => Math.abs(x - left) <= 1), JSON.stringify(pos));
  }
  write("lungo.txt", "");
  await until(`!side("b").querySelector(".cm-content").textContent && !!side("a").querySelector(".cm-changedLine")`);
  check("REQ-229 file svuotato, ancora presente", !await js(`side("b").textContent.includes("File eliminato")`));

  const large = lines(30000, i => "riga " + i + " con un testo abbastanza lungo");
  write("grande.txt", large);
  await until(`!!row("grande.txt")`);
  await js(`row("grande.txt").click()`);
  await until(`!!side("a")?.textContent.includes("File nuovo") && side("b")?.textContent.includes("riga 1 ")`);
  await js(`qs("#split .cm-mergeView").scrollTop = 10000000`);
  await until(`side("b").textContent.includes("riga 30000 ")`);
  check("REQ-230 confronto fino in fondo a 30000 righe", true);
  console.log("Confronto 30000 righe - " + ram());

  // REQ-198.
  write("via.txt", "x\n");
  writeFileSync(join(repo, ".git", "MERGE_HEAD"), git("rev-parse", "HEAD"));
  await until(`!!row("via.txt") && !qs("#gitbar").hidden`);
  await menu("via.txt");
  check("REQ-198 voce disattivata con un merge in corso", await js(`qs("#menu button").disabled && qs("#menu button").title.includes("merge")`));
  await key("Escape");
  unlinkSync(join(repo, ".git", "MERGE_HEAD"));
  check("nessun errore nella pagina", !(await js(`errors.length`)), await js(`errors.join(" | ")`));
});

// REQ-232: la modalità resta riaprendo Fantino.
const other = join(base, "Magazzino");
execFileSync("git", ["init", "-q", other]);
writeFileSync(join(other, "via.txt"), "altro progetto");
await launchApp({ repo, out, recent: [repo, other], data }, async ({ js, until, key }) => {
  await js(HELPERS);
  await js(`qs('[data-view="changes"]').click()`);
  await until(`!!row("via.txt")`);
  await js(`row("via.txt").click()`);
  await until(`!!side("a")`);
  check("REQ-232 la modalità resta riaprendo Fantino", await js(`mode("Affiancato").classList.contains("on")`));
  await js(`mode("Unificato").click()`);
  await until(`!side("a") && !!qs("#editor .cm-deletedChunk")`);
  check("si torna a «Unificato»", true);

  // Stesso nome nei due progetti, cambio durante il ripristino.
  write(".git/info/attributes", "via.txt filter=lento\n");
  await js(`qs("#tree").focus()`);
  await key("z", { ctrl: true, alt: true });
  await until(`!!dialog()`);
  await js(`button("Scarta").click()`);
  await until(`!qs("#gitop").hidden`);
  await js(`qs("#btn-project").click()`);
  await until(`[...document.querySelectorAll("#projects .project")].some(b => b.textContent.includes("Magazzino"))`);
  await js(`[...document.querySelectorAll("#projects .project")].find(b => b.textContent.includes("Magazzino")).click()`);
  await until(`qs(".tab.on .name")?.textContent === "Magazzino"`);
  await until(`say() === "Officina - Modifiche a via.txt scartate"`);
  check("REQ-193 scarto in secondo piano nel progetto giusto", read("via.txt") === "via\n" && readFileSync(join(other, "via.txt"), "utf8") === "altro progetto");
});
rmSync(base, { recursive: true, force: true, maxRetries: 5 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
