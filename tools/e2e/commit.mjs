// Prova dal vivo del commit dalla vista Modifiche (REQ-195 - REQ-222, REQ-297, REQ-300). Solo Windows, su repository
// finti in una cartella temporanea, con una configurazione globale di Git propria: quella dell'utente non conta.
// Uso: node tools/e2e/commit.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-commit-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
const identity = "[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n";
const config = (who) => writeFileSync(global, `[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n\tquotepath = false\n${who}`);
config(identity);
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const repo = join(base, "Officina");
const other = join(base, "Nuovo");
const data = join(base, "dati");
const git = (dir, ...args) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" });
const write = (dir, rel, text) => { mkdirSync(join(dir, rel, ".."), { recursive: true }); writeFileSync(join(dir, rel), text); };

mkdirSync(repo);
git(repo, "init", "-q");
for (const f of ["a.txt", "b.txt", "c.txt", "d.txt", "via.txt", "src/Ordini.cs"]) write(repo, f, `${f}\n`);
git(repo, "add", ".");
git(repo, "commit", "-qm", "base");
mkdirSync(other);
git(other, "init", "-q");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

async function helpers(js, cdp) {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.rowOf = (p) => [...document.querySelectorAll("#tree .change")].find((r) => r.title.endsWith(": " + p) || r.title.endsWith("→ " + p));
    window.checkOf = (p) => rowOf(p)?.querySelector(".check");
    window.head = () => qs("#tree .change.head .check");
    window.count = () => qs("#commit-count").textContent;
    window.say = () => qs("#status").textContent;
    window.alertText = () => qs("#alert").hidden ? "" : qs("#alert").textContent;
    window.tab = (n) => [...document.querySelectorAll(".tab")].find((t) => t.querySelector(".name").textContent === n);
    window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
    // Ritardo massimo del thread dell'interfaccia: misura se qualcosa la blocca.
    window.lag = () => { let max = 0, last = performance.now(); const t = setInterval(() => { const now = performance.now(); max = Math.max(max, now - last - 16); last = now; }, 16); return () => { clearInterval(t); return Math.round(max); }; };
  `);
}

// La barra di stato si svuota prima di ogni commit: così l'attesa dell'esito non trova quello precedente.
const commitWith = async (js, type, message) => {
  await js(`qs("#status").textContent = ""; qs("#commit-message").focus(); qs("#commit-message").select()`);
  await type(message);
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
};

await launchApp({ repo, out, recent: [repo, other], data }, async ({ js, until, key, type, cdp, shot, closes }) => {
  await helpers(js, cdp);
  const altZero = () => js(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "0", code: "Digit0", altKey: true }))`);
  const space = async () => { for (const t of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type: t, key: " ", code: "Space", windowsVirtualKeyCode: 32 }); };

  // Preparazione: modificati, nuovo, eliminato, rinominato, versione preparata da un altro programma.
  write(repo, "a.txt", "a cambiato\n");
  write(repo, "b.txt", "b preparato\n");
  git(repo, "add", "b.txt");
  write(repo, "b.txt", "b su disco\n");
  write(repo, "nuovo con spazi è [1].txt", "nuovo\n");
  rmSync(join(repo, "via.txt"));
  git(repo, "mv", "src/Ordini.cs", "src/Clienti.cs");
  await altZero();
  await until(`!!rowOf("a.txt") && !!rowOf("b.txt") && !!rowOf("src/Clienti.cs") && !qs("#commit").hidden`);
  check("REQ-211 Alt+0 apre la vista Modifiche con lo stato attivo nell'elenco", await js(`qs("[data-view=changes]").classList.contains("on") && document.activeElement === qs("#tree")`));
  check("REQ-206 casella per ogni file e «Seleziona tutti» nella riga del progetto", await js(`qs("#tree .change.head").textContent === "Officina" && [...document.querySelectorAll("#tree .change:not(.head):not(.othershead)")].every((r) => r.querySelector(".check"))`));
  check("REQ-207 tutti i file sono già selezionati, anche i nuovi", await js(`head().classList.contains("on") && checkOf("nuovo con spazi è [1].txt").classList.contains("on")`));
  check("REQ-209 area del commit", (await js(`qs("#commit-branch").textContent`)) === "Commit su main" && (await js(`count()`)) === "5 di 5 file", await js(`count()`));
  check("REQ-215 segno della versione preparata", await js(`!!rowOf("b.txt").querySelector(".prepared") && rowOf("b.txt").querySelector(".prepared").title.startsWith("Un altro programma ha preparato")`));
  check("REQ-210 Commit disattivato senza messaggio", await js(`qs("#commit-run").disabled && qs("#commit-run").title === "Scrivi il messaggio del commit"`));
  await altZero();
  check("REQ-211 Alt+0 dall'elenco chiude la colonna", await js(`qs("main").classList.contains("closed")`));
  await key("k", { ctrl: true });
  await until(`document.activeElement === qs("#commit-message")`);
  check("REQ-211 Ctrl+K apre la colonna con il cursore nel messaggio", await js(`!qs("main").classList.contains("closed")`));

  // Scelta dei file: clic, Spazio, Seleziona tutti, filtro.
  await js(`checkOf("d.txt") || 0`);
  await js(`checkOf("a.txt").click()`);
  check("REQ-208 un clic sulla casella toglie il file senza aprire il confronto", (await js(`count()`)) === "4 di 5 file" && !(await js(`!!qs(".ftab")`)) && (await js(`head().classList.contains("mixed")`)));
  await space();
  check("REQ-208 Spazio cambia la casella della riga attiva", (await js(`count()`)) === "5 di 5 file", await js(`count()`));
  await js(`head().click()`);
  check("REQ-208 «Seleziona tutti» toglie tutti", (await js(`count()`)) === "0 di 5 file" && await js(`qs("#commit-run").title === "Seleziona almeno un file"`));
  await js(`head().click()`);
  await js(`qs("#btn-filter").click()`);
  await type("nuovo");
  await until(`!rowOf("a.txt")`);
  await js(`head().click()`);
  check("REQ-208 con il filtro «Seleziona tutti» agisce solo sui file visibili", (await js(`count()`)) === "4 di 5 file, 4 nascosti dal filtro", await js(`count()`));
  await js(`qs("#filter-close").click()`);
  await until(`!!rowOf("a.txt")`);
  await js(`checkOf("nuovo con spazi è [1].txt").click(); checkOf("b.txt").click()`);
  check("REQ-209 conteggio dopo la scelta", (await js(`count()`)) === "4 di 5 file", await js(`count()`));
  await shot("commit-area");

  // REQ-212: il messaggio resta cambiando progetto.
  await js(`qs("#commit-message").focus()`);
  await type("Prima stesura");
  await js(`qs("#btn-project").click()`);
  await until(`!!qs("#projects .project")`);
  await js(`[...document.querySelectorAll("#projects .project")].find((b) => b.textContent.includes("Nuovo")).click()`);
  await until(`qs(".tab.on .name")?.textContent === "Nuovo"`);
  // La vista della colonna è di ogni progetto: qui si apre quella delle modifiche.
  await js(`qs("[data-view=changes]").click()`);
  await until(`qs("[data-view=changes]").classList.contains("on") && !qs("#commit").hidden && qs("#commit-branch").textContent !== "Commit"`);
  check("REQ-212 l'altro progetto ha il suo messaggio", (await js(`qs("#commit-message").value`)) === "");
  check("REQ-222 area pronta in un repository senza commit", await js(`qs("#commit-branch").textContent === "Commit su main" && count() === "0 di 0 file"`), await js(`qs("#commit-branch").textContent + " " + count()`));
  await js(`tab("Officina").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Officina" && !!rowOf("a.txt")`);
  check("REQ-212 tornando, il messaggio c'è ancora", (await js(`qs("#commit-message").value`)) === "Prima stesura");
  check("REQ-207 la scelta resta cambiando progetto", (await js(`count()`)) === "4 di 5 file", await js(`count()`));

  // Commit: Ctrl+Invio, file scelti come su disco, la versione preparata non scelta resta.
  await js(`qs("#commit-message").focus()`);
  await key("Enter", { ctrl: true });
  await until(`/^Commit [0-9a-f]+: 4 file/.test(say())`);
  check("REQ-216 esito nella barra di stato", true, await js(`say()`));
  await until(`!rowOf("a.txt")`);
  check("REQ-212 dopo il commit la casella si svuota", (await js(`qs("#commit-message").value`)) === "");
  const names = git(repo, "show", "--name-status", "-M", "--format=%s", "HEAD").trim().split("\n").filter(Boolean);
  check("REQ-213 il commit contiene esattamente i file scelti", names[0] === "Prima stesura" && names.slice(1).sort().join("|") === "D\tvia.txt|M\ta.txt|R100\tsrc/Ordini.cs\tsrc/Clienti.cs|A\tnuovo con spazi è [1].txt".split("|").sort().join("|"), names.join("|"));
  check("REQ-213 la versione preparata non scelta resta", git(repo, "show", ":b.txt") === "b preparato\n" && readFileSync(join(repo, "b.txt"), "utf8") === "b su disco\n");
  check("REQ-207 il file tolto resta non selezionato", await js(`checkOf("b.txt")?.classList.contains("off")`));

  // REQ-215: conferma per la versione preparata, «Annulla» e poi «Committa la versione su disco».
  await js(`checkOf("b.txt").click()`);
  await commitWith(js, type, "Con la versione su disco");
  await until(`!!qs("dialog.confirm[open]")`);
  const dialog = await js(`qs("dialog.confirm[open]").textContent`);
  check("REQ-215 conferma con elenco e testo", dialog.includes("Alcuni file hanno una versione preparata da un altro programma") && dialog.includes("b.txt") && dialog.includes("andrà persa") && dialog.includes("Committa la versione su disco"), dialog);
  await key("Escape");
  await until(`!qs("dialog.confirm[open]") && !qs("#commit-run").disabled`);
  check("REQ-215 «Annulla» non fa il commit", git(repo, "log", "-1", "--format=%s").trim() === "Prima stesura");
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  await js(`qs("dialog.confirm .primary").click()`);
  await until(`/^Commit [0-9a-f]+: 1 file/.test(say())`);
  check("REQ-215 committata la versione su disco", git(repo, "show", "HEAD:b.txt") === "b su disco\n" && git(repo, "status", "--porcelain") === "");

  // REQ-217, REQ-219: un hook rifiuta; messaggio e scelta restano, «Dettagli» ha il testo dell'hook.
  const hooks = join(repo, ".git", "hooks");
  writeFileSync(join(hooks, "pre-commit"), "#!/bin/sh\necho 'controllo: manca la licenza' >&2\nexit 1\n", { mode: 0o755 });
  write(repo, "c.txt", "c cambiato\n");
  write(repo, "d.txt", "d cambiato\n");
  await until(`!!rowOf("c.txt") && !!rowOf("d.txt")`);
  await js(`checkOf("d.txt").click()`);
  const index = readFileSync(join(repo, ".git", "index"));
  await commitWith(js, type, "Rifiutato");
  await until(`alertText().includes("Commit non riuscito")`);
  check("REQ-217 riquadro di avviso del rifiuto", (await js(`alertText()`)).includes("Un controllo del repository lo ha rifiutato"), await js(`alertText()`));
  check("REQ-219 indice, messaggio e scelta come prima", Buffer.compare(index, readFileSync(join(repo, ".git", "index"))) === 0 && (await js(`qs("#commit-message").value`)) === "Rifiutato" && (await js(`count()`)) === "1 di 2 file");
  await js(`qs("#alert .more").click()`);
  await until(`!!qs("dialog.details[open]")`);
  check("REQ-193 «Dettagli» con il testo completo, selezionabile", await js(`qs("dialog.details textarea").value.includes("manca la licenza") && qs("dialog.details textarea").readOnly`));
  await shot("commit-avviso");
  await key("Escape");
  await js(`qs("#alert .x").click()`);
  check("REQ-193 il riquadro si chiude con ×", await js(`qs("#alert").hidden`));

  // REQ-214: l'hook cambia il file durante il commit.
  writeFileSync(join(hooks, "pre-commit"), "#!/bin/sh\necho aggiunta >> c.txt\n", { mode: 0o755 });
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
  await until(`say().includes("durante il commit")`);
  check("REQ-214 file cambiato durante il commit", (await js(`say()`)).includes("c.txt è cambiato durante il commit: controlla la cronologia"), await js(`say()`));
  rmSync(join(hooks, "pre-commit"));
  await until(`!!rowOf("c.txt")`);

  // REQ-214: file cambiato dopo l'ultimo aggiornamento dell'elenco.
  await js(`qs("#commit-message").focus()`);
  await type("Cambiato sotto");
  write(repo, "c.txt", "cambiato da un agente, più lungo di prima\n");
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
  await until(`alertText().includes("Commit non riuscito") || /^Commit /.test(say())`);
  check("REQ-214 file cambiato su disco: il commit non si fa", (await js(`alertText()`)).includes("I file selezionati sono cambiati su disco") && (await js(`alertText()`)).includes("c.txt"), await js(`alertText() || say()`));

  // REQ-218: nome ed email mancanti.
  // Senza `useConfigOnly` Git può ricavare l'email dal nome del PC, per esempio in un dominio aziendale.
  config("[user]\n\tuseConfigOnly = true\n");
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
  await until(`!!qs("dialog.identity[open]")`);
  const id = await js(`qs("dialog.identity").textContent`);
  check("REQ-218 finestra «Nome ed email per i commit»", id.includes("Git non sa con quale nome firmare i commit") && id.includes("Scrivi il nome") && id.includes("Scrivi l'email") && await js(`qs("dialog.identity .primary").disabled`), id);
  await type("Anna Rossi");
  await key("Escape");
  await until(`!qs("dialog.identity[open]") && !qs("#commit-run").disabled`);
  check("REQ-218 «Annulla» lascia il messaggio", (await js(`qs("#commit-message").value`)) === "Cambiato sotto");
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
  await until(`!!qs("dialog.identity[open]")`);
  await type("Anna Rossi");
  await js(`qs("dialog.identity input:last-of-type") && document.querySelectorAll("dialog.identity input")[1].focus()`);
  await type("anna");
  check("REQ-218 email senza @", await js(`qs("dialog.identity").textContent.includes("Email non valida") && qs("dialog.identity .primary").disabled`));
  await type("@example.invalid");
  await js(`qs("dialog.identity .primary").click()`);
  await until(`/^Commit [0-9a-f]+/.test(say())`);
  check("REQ-218 salvati per tutti i repository e commit fatto", readFileSync(global, "utf8").includes("anna@example.invalid") && git(repo, "log", "-1", "--format=%an").trim() === "Anna Rossi");

  // REQ-220: HEAD staccato.
  git(repo, "checkout", "-q", "--detach");
  await until(`qs("#commit-branch").textContent === "Commit senza branch"`);
  check("REQ-220 «Commit senza branch» in giallo con il suggerimento", await js(`qs("#commit-branch").classList.contains("detached") && qs("#commit-branch").title.startsWith("Non sei su un branch")`));
  git(repo, "checkout", "-q", "main");
  await until(`qs("#commit-branch").textContent === "Commit su main"`);
  check("REQ-220 il branch cambiato si dice nella barra di stato", (await js(`say()`)) === "Il branch è cambiato: ora sei su main", await js(`say()`));

  // REQ-198, REQ-221: operazione di un altro programma, file in conflitto.
  git(repo, "checkout", "-q", "-b", "laterale");
  write(repo, "a.txt", "laterale\n");
  git(repo, "commit", "-qam", "laterale");
  git(repo, "checkout", "-q", "main");
  write(repo, "a.txt", "principale\n");
  git(repo, "commit", "-qam", "principale");
  try { git(repo, "merge", "-q", "laterale"); } catch {}
  await until(`!qs("#gitbar").hidden && !!rowOf("a.txt")`);
  check("REQ-198 barra dell'operazione altrui", (await js(`qs("#gitbar").textContent`)) === "Nel repository è in corso un merge iniziato da un altro programma: completalo o annullalo con quel programma");
  check("REQ-198 Commit disattivato con lo stesso suggerimento", await js(`qs("#commit-run").disabled && qs("#commit-run").title.startsWith("Nel repository è in corso un merge")`));
  check("REQ-221 file in conflitto non selezionabile", await js(`checkOf("a.txt").classList.contains("dis") && checkOf("a.txt").title === "File in conflitto"`), await js(`rowOf("a.txt").title + " | " + checkOf("a.txt").className`));
  await shot("commit-conflitto");
  git(repo, "merge", "--abort");
  await until(`qs("#gitbar").hidden`);
  check("REQ-198 la barra sparisce da sola", true);

  // REQ-197: lock di un altro programma, che resta.
  write(repo, "d.txt", "d ancora\n");
  await until(`!!rowOf("d.txt")`);
  writeFileSync(join(repo, ".git", "index.lock"), "");
  await commitWith(js, type, "Con il lock");
  await until(`alertText().includes("Commit non riuscito")`);
  check("REQ-197 lock di un altro programma", (await js(`alertText()`)).includes("Un altro programma sta usando il repository Git: riprova tra qualche secondo") && existsSync(join(repo, ".git", "index.lock")));
  rmSync(join(repo, ".git", "index.lock"));

  // REQ-297, REQ-192, REQ-216: hook lento; l'interfaccia resta utilizzabile, si cambia progetto.
  writeFileSync(join(hooks, "pre-commit"), "#!/bin/sh\nsleep 6\n", { mode: 0o755 });
  await js(`window.stop = lag()`);
  check("REQ-192 doppio clic bloccato già durante il salvataggio", await js(`(() => { qs("#commit-run").click(); return qs("#commit-run").disabled; })()`));
  await js(`qs("#status").textContent = ""; qs("#commit-run").click()`);
  await until(`!qs("#gitop").hidden`);
  check("REQ-192 «Commit in corso...» nella barra di stato, senza «Annulla»", (await js(`qs("#gitop").textContent`)).startsWith("Commit in corso...") && await js(`qs("#gitop button").hidden`));
  check("REQ-216 area del commit disattivata", await js(`qs("#commit-message").disabled && qs("#commit-run").disabled`));
  await js(`tab("Nuovo").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Nuovo"`);
  check("REQ-192 la scheda del progetto mostra l'attività", await js(`!!tab("Officina").querySelector(".spin") && qs("#gitop").hidden`));
  await until(`/^Officina - Commit [0-9a-f]+/.test(say())`);
  check("REQ-193 il commit in secondo piano indica il progetto", true);
  check("REQ-297 l'interfaccia non si blocca durante l'hook", (await js(`stop()`)) < 250, String(await js(`stop()`)));
  rmSync(join(hooks, "pre-commit"));

  // REQ-222: primo commit nel progetto senza commit.
  await js(`tab("Nuovo").click()`);
  write(other, "primo.txt", "primo\n");
  await until(`qs(".tab.on .name")?.textContent === "Nuovo" && !!rowOf("primo.txt")`);
  await commitWith(js, type, "Primo commit");
  await until(`/^Commit [0-9a-f]+: 1 file/.test(say())`);
  check("REQ-222 primo commit", git(other, "log", "--format=%s").trim() === "Primo commit");

  // Aspetto a 700x400 e con la colonna stretta.
  await js(`tab("Officina").click()`);
  write(repo, "d.txt", "d per la schermata\n");
  await until(`qs(".tab.on .name")?.textContent === "Officina" && !!rowOf("d.txt")`);
  await cdp("Emulation.setDeviceMetricsOverride", { width: 700, height: 400, deviceScaleFactor: 0, mobile: false });
  await sleep(300);
  await shot("commit-700x400");
  check("REQ-209 a 700x400 l'area del commit è tutta visibile", await js(`qs("#commit-run").getBoundingClientRect().bottom <= qs("footer").getBoundingClientRect().top`));
  await js(`qs("main").style.setProperty("--column", "210px")`);
  await sleep(200);
  await shot("commit-stretta");
  await cdp("Emulation.clearDeviceMetricsOverride");
  await js(`qs("main").style.setProperty("--column", "390px")`);
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));

  // REQ-201: chiudendo durante un commit si attende la fine, poi la finestra si chiude da sola.
  writeFileSync(join(hooks, "pre-commit"), "#!/bin/sh\nsleep 3\n", { mode: 0o755 });
  await commitWith(js, type, "Prima della chiusura");
  await until(`!qs("#gitop").hidden`);
  await js(`qs("#win-close").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  check("REQ-201 «Attendi la fine del commit» con il solo «Annulla»", (await js(`qs("dialog.confirm .title").textContent`)) === "Attendi la fine del commit" && (await js(`qs("dialog.confirm .buttons").textContent`)) === "Annulla");
  const closing = closes(20000);
  check("REQ-201 la finestra si chiude da sola alla fine del commit", await closing);
  check("REQ-201 il commit è stato fatto", git(repo, "log", "-1", "--format=%s").trim() === "Prima della chiusura");
});

// REQ-300: 5.000 file nuovi creati da un agente.
const many = join(base, "Molti");
mkdirSync(many);
git(many, "init", "-q");
write(many, "leggimi.txt", "x\n");
git(many, "add", ".");
git(many, "commit", "-qm", "base");
for (let i = 0; i < 5000; i++) write(many, `generati/c${i % 100}/file ${i}.cs`, `class C${i} {}\n`);
await launchApp({ repo: many, out, recent: [many], data: join(base, "dati-molti") }, async ({ js, until, cdp, type, ram }) => {
  await helpers(js, cdp);
  await js(`window.dispatchEvent(new KeyboardEvent("keydown", { key: "0", code: "Digit0", altKey: true }))`);
  const read = Date.now();
  for (let i = 0; i < 240 && (await js(`qs("#commit-count")?.textContent`)) !== "5000 di 5000 file"; i++) await sleep(250);
  check("REQ-300 elenco delle 5000 modifiche letto", (await js(`count()`)) === "5000 di 5000 file", await js(`count()`));
  console.log(`elenco letto in ${Date.now() - read} ms`);
  const scroll = await js(`(async () => { const t = performance.now(); for (let i = 1; i <= 40; i++) { qs("#tree").scrollTop = i * 2600; await new Promise(requestAnimationFrame); } return Math.round((performance.now() - t) / 40); })()`);
  check("REQ-300 l'elenco scorre senza scatti", scroll < 40, `${scroll} ms per passo`);
  console.log(`scorrimento: ${scroll} ms per passo`);
  await js(`qs("#tree").scrollTop = 0`);
  await until(`!!head()`);
  const toggle = await js(`(() => { const t = performance.now(); head().click(); return Math.round(performance.now() - t); })()`);
  check("REQ-300 «Seleziona tutti» entro 0,5 secondi", toggle < 500 && (await js(`count()`)) === "0 di 5000 file", `${toggle} ms`);
  console.log(`«Seleziona tutti»: ${toggle} ms`);
  await js(`head().click()`);
  await js(`qs("#commit-message").focus()`);
  await type("Cinquemila file");
  await js(`window.stop = lag(); qs("#commit-run").click()`);
  const t = Date.now();
  for (let i = 0; i < 600 && !(await js(`/^Commit [0-9a-f]+: 5000 file/.test(say()) || !!alertText()`)); i++) await sleep(250);
  const done = Math.round((Date.now() - t) / 1000);
  const worst = await js(`stop()`);
  console.log(`commit di 5000 file: ${done} s, ritardo massimo dell'interfaccia ${worst} ms`);
  check("REQ-300 commit di 5000 file senza bloccare l'interfaccia", (await js(`say()`)).includes("5000 file") && worst < 300, await js(`say() || alertText()`));
  await until(`qs("#commit-count") && qs("#tree").textContent.includes("Nessuna modifica")`);
  await sleep(1500);
  console.log("memoria dopo il commit di 5000 file:", ram());
});

for (let i = 0; i < 20; i++) {
  try { rmSync(base, { recursive: true, force: true }); break; } catch { await sleep(500); }
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
