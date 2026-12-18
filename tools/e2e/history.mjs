// Prova dal vivo del pannello Git (REQ-260 - REQ-272). Solo Windows, su un repository finto con 260 commit; la
// configurazione globale di Git è un file temporaneo.
// Uso: node tools/e2e/history.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
//      FANTINO_BIG_REPO=<cartella di un repository> misura invece i tempi di REQ-298 e la memoria di REQ-299.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-cronologia-"));
const out = process.env.FANTINO_SHOTS ?? base;
const big = process.env.FANTINO_BIG_REPO;
const repo = big ?? join(base, "Officina");
const git = (...args) => execFileSync("git", ["-C", repo, ...args], { encoding: "utf8", maxBuffer: 1 << 28 });
const write = (name, text) => { mkdirSync(dirname(join(repo, name)), { recursive: true }); writeFileSync(join(repo, name), text); };
const commit = (message, when) => {
  git("add", "-A");
  Object.assign(process.env, { GIT_AUTHOR_DATE: when, GIT_COMMITTER_DATE: when });
  git("commit", "-q", "-m", message);
  delete process.env.GIT_AUTHOR_DATE; delete process.env.GIT_COMMITTER_DATE;
  return git("rev-parse", "HEAD").trim();
};
const at = {};
if (!big) {
  const global = join(base, "globale.gitconfig");
  writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
  Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
  execFileSync("git", ["init", "-q", repo]);
  // Tanti commit in un colpo solo.
  let text = "";
  for (let i = 1; i <= 250; i++) {
    const m = `Passo ${i}`, f = `riga ${i}\n`;
    text += `commit refs/heads/main\nmark :${i}\nauthor Bruno Verdi <bruno@example.invalid> ${1700000000 + i * 60} +0000\ncommitter Bruno Verdi <bruno@example.invalid> ${1700000000 + i * 60} +0000\ndata ${m.length}\n${m}\n${i > 1 ? `from :${i - 1}\n` : ""}M 100644 inline passi.txt\ndata ${f.length}\n${f}\n`;
  }
  execFileSync("git", ["-C", repo, "fast-import", "--quiet"], { input: text });
  git("reset", "-q", "--hard");
  write("Cassa/Vecchia.cs", Array.from({ length: 30 }, (_, i) => `// riga ${i + 1}`).join("\n") + "\n");
  write("logo.bin", "a\0b");
  at.added = commit("Aggiunta la cassa", "2026-01-10T10:00:00Z");
  git("tag", "v1");
  git("mv", "Cassa/Vecchia.cs", "Cassa/Cassa.cs");
  at.renamed = commit("Rinominata la cassa", "2026-01-11T10:00:00Z");
  git("switch", "-qc", "sconti");
  write("sconti.txt", "sconto\n");
  at.branch = commit("Aggiunti gli sconti", "2026-01-12T10:00:00Z");
  git("switch", "-q", "main");
  write("Cassa/Cassa.cs", Array.from({ length: 30 }, (_, i) => (i === 4 ? "// cambiata" : `// riga ${i + 1}`)).join("\n") + "\n");
  at.changed = commit("Corretta la quinta riga\n\nSecondo paragrafo del messaggio.", "2026-01-13T10:00:00Z");
  Object.assign(process.env, { GIT_AUTHOR_DATE: "2026-01-14T10:00:00Z", GIT_COMMITTER_DATE: "2026-01-14T10:00:00Z" });
  git("merge", "-q", "--no-ff", "-m", "Uniti gli sconti", "sconti");
  delete process.env.GIT_AUTHOR_DATE; delete process.env.GIT_COMMITTER_DATE;
  at.merge = git("rev-parse", "HEAD").trim();
  git("update-ref", "refs/remotes/origin/main", at.changed);
  git("switch", "-qc", "lontano", at.added);
  write("lontano.txt", "x\n");
  at.other = commit("Solo su un altro branch", "2026-01-15T10:00:00Z");
  git("switch", "-q", "main");
  write("nuovo.txt", "non in Git\n");
  write("Vuota/solo.txt", "non in Git\n");
}

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.say = () => qs("#status").textContent;
  window.open9 = () => !qs("#history").hidden;
  window.lines = () => [...document.querySelectorAll("#history-list .commit-line")].filter((l) => !l.classList.contains("waiting")).sort((a, b) => a.dataset.at - b.dataset.at);
  window.subjects = () => lines().map((l) => l.querySelector(".subject").textContent);
  window.line = (s) => lines().find((l) => l.querySelector(".subject").textContent === s);
  window.selLine = () => qs("#history-list .sel .subject")?.textContent ?? "";
  window.files = () => [...document.querySelectorAll("#history-detail .change")].map((c) => c.querySelector(".name").textContent + " " + [...c.querySelectorAll(".plus,.minus")].map((e) => e.textContent).join(" "));
  window.fileRow = (n) => [...document.querySelectorAll("#history-detail .change")].find((c) => c.querySelector(".name").textContent === n);
  window.head = () => qs("#history-detail.none") ? "" : [...document.querySelectorAll("#history-detail .head > *")].map((e) => e.textContent).join("|");
  window.row = (n) => [...document.querySelectorAll("#tree .rows > *")].find((r) => r.querySelector(".label, .name")?.textContent === n);
  window.menu = () => [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.firstChild.textContent + (b.disabled ? " (no)" : ""));
  window.pickMenu = (t) => [...document.querySelectorAll("#menu button")].find((b) => b.firstChild.textContent === t).click();
  window.context = (e) => { const b = e.getBoundingClientRect(); e.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: b.left + 40, clientY: b.top + 5 })); };
  window.tabs = () => [...document.querySelectorAll("#filetabs .ftab")].map((t) => t.querySelector(".name").textContent).join("|");
  window.errors = []; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  window.copied = ""; navigator.clipboard.writeText = (t) => { copied = t; return Promise.resolve(); };
`;

async function measure({ js, until, key, memory }) {
  const total = Number(git("rev-list", "--count", "HEAD"));
  const limit = (name, ms, max) => check(`REQ-298 ${name}: ${Math.round(ms)} ms (limite ${max})`, ms <= max);
  const timed = async (start, done) => Number(await js(`(async () => { const t = performance.now(); ${start}; while (!(${done})) await new Promise(requestAnimationFrame); return performance.now() - t; })()`));
  await until(`!!row("Changelog")`);
  console.log("memoria all'avvio", memory().text);
  // Le attività di REQ-173: file in schede e ricerche.
  for (const f of ["Changelog", "Makefile", "README.md", "configure"]) {
    await js(`row("${f}").querySelector(".label").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`tabs().split("|").includes("${f}")`);
    await sleep(500);
  }
  for (const q of ["av_malloc", "decode_frame"]) {
    await key("f", { ctrl: true, shift: true });
    await until(`!!qs("#search[open]")`);
    await js(`(() => { const q = qs("#q"); q.value = ${JSON.stringify(q)}; q.dispatchEvent(new Event("input", { bubbles: true })); })()`);
    await until(`!!qs("#hits .hit")`);
    await sleep(1500);
    await key("Escape");
  }
  console.log("memoria dopo file e ricerche", memory().text);
  limit("prime righe", await timed(`qs("#strip-history").click()`, `lines().length > 5`), 1000);
  const list = `qs("#history-list")`;
  // Altezza di tutto l'elenco: 24 pixel a riga.
  await until(`${list}.scrollHeight === ${total} * 24`);
  limit("barra trascinata in fondo", await timed(`${list}.scrollTop = 1e9`, `lines().at(-1)?.dataset.at == ${total - 1}`), 2000);
  const gaps = await js(`(async () => { const l = ${list}; l.scrollTop = 0; let worst = 0, last = performance.now(); for (let i = 0; i < 300; i++) { l.scrollTop += 120; await new Promise(requestAnimationFrame); const n = performance.now(); worst = Math.max(worst, n - last); last = n; } return worst; })()`);
  check(`REQ-298 rotella: fotogramma più lungo ${Math.round(gaps)} ms`, gaps < 60);
  const search = (t) => timed(`qs("#history-find").value = ${JSON.stringify(t)}; qs("#history-find").dispatchEvent(new Event("input"))`, `${JSON.stringify(t.split(" "))}.includes(qs("#history-list mark")?.textContent.toLowerCase())`);
  await js(`${list}.scrollTop = 0`);
  limit("ricerca (pausa compresa)", await search("decoder"), 1250);
  limit("ricerca di parole rare (pausa compresa)", await search("vorbis overflow"), 1250);
  await sleep(2500);
  await js(`context(row("Changelog"))`);
  limit("cronologia di un file", await timed(`pickMenu("Mostra cronologia")`, `lines().length > 5 && !document.querySelector("#history-list mark")`), 2000);
  await js(`qs("#history-file button").click()`);
  await until(`${list}.scrollHeight === ${total} * 24`);
  // Barra trascinata: un fotogramma è vuoto se nessuna riga in vista ha il testo.
  const blank = await js(`(async () => { const l = ${list}; let seen = 0, empty = 0; for (let y = 0; y < l.scrollHeight; y += 20000) { l.scrollTop = y; await new Promise(requestAnimationFrame); seen++; const b = l.getBoundingClientRect(); if (!document.elementFromPoint(b.left + 60, b.top + b.height / 2)?.closest(".commit-line:not(.waiting)")) empty++; } l.scrollTop = 1e9; return Math.round((empty / seen) * 100); })()`);
  console.log(`barra trascinata: ${blank}% dei fotogrammi senza testo`);
  const peak = memory();
  await sleep(3000);
  const settled = memory();
  console.log("memoria con la cronologia scorsa", settled.text);
  check(`REQ-299 memoria appena scorsa: ${peak.text}`, peak.ok);
  check("REQ-299 memoria dopo la pausa", settled.ok, settled.text);
  await js(`qs("#strip-history").click()`);
  await sleep(3000);
  console.log("memoria a pannello chiuso", memory().text);
}

const run = { out, recent: [], data: join(base, "dati") };
if (big) {
  await launchApp({ ...run, repo: big }, async (p) => { await p.js(HELPERS); await measure(p); });
  rmSync(base, { recursive: true, force: true, maxRetries: 5 });
  process.exit(failed ? 1 : 0);
}

await launchApp({ ...run, repo }, async ({ js, until, key, type, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await until(`!!row("passi.txt") && say().includes("pronto")`);
  await js(`row("passi.txt").querySelector(".label").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`tabs() === "passi.txt"`);
  const eq = async (name, expr, want) => { const got = await js(expr); check(name, JSON.stringify(got) === JSON.stringify(want), JSON.stringify(got)); };
  const active = `document.activeElement.id || document.activeElement.className`;

  // REQ-260.
  check("REQ-260 chiuso all'inizio", !(await js(`open9()`)));
  await js(`qs("#editor .cm-content").focus()`);
  await key("9", { alt: true });
  await until(`lines().length > 5`);
  await eq("REQ-260 Alt+9 apre con lo stato attivo nell'elenco", active, "history-list");
  await eq("REQ-260 icona evidenziata", `qs("#strip-history").title + qs("#strip-history").classList.contains("on")`, "Git (Alt+9)true");
  await eq("REQ-263 ordine dal più recente, merge compresi", `subjects().slice(0, 5)`, ["Uniti gli sconti", "Corretta la quinta riga", "Aggiunti gli sconti", "Rinominata la cassa", "Aggiunta la cassa"]);
  await eq("REQ-263 etichette", `lines().slice(0, 5).map((l) => [...l.querySelectorAll(".label")].map((e) => e.className + ":" + e.textContent).join(","))`,
    ["label local:main", "label remote:origin/main", "label local:sconti", "", "label tag:v1"]);
  check("REQ-263 autore, data e codice", await js(`lines()[1].querySelector(".author").textContent === "Anna Rossi" && /^13\\/01\\/2026 \\d\\d:00$/.test(lines()[1].querySelector(".when").textContent) && lines()[1].querySelector(".hash").textContent === "${at.changed.slice(0, 8)}"`), await js(`lines()[1].textContent`));
  await key("Escape");
  check("REQ-260 Esc torna al file senza chiudere", await js(`open9() && !!document.activeElement.closest("#editor")`));
  await key("9", { alt: true });
  await eq("REQ-260 Alt+9 con il pannello aperto ci torna", `open9() + ${active}`, "truehistory-list");
  await key("9", { alt: true });
  check("REQ-260 Alt+9 nel pannello lo chiude e torna al file", await js(`!open9() && !!document.activeElement.closest("#editor")`));

  // REQ-265, REQ-271.
  await js(`qs("#strip-history").click()`);
  await until(`lines().length > 5`);
  await js(`qs("#history-list").focus()`);
  await key("ArrowDown");
  await until(`head().includes("Uniti")`);
  check("REQ-265 merge rispetto al primo genitore", (await js(`head()`)).includes("Modifiche rispetto al primo genitore") && (await js(`files().join()`)) === "sconti.txt +1 -0", await js(`head() + files().join()`));
  await js(`document.querySelectorAll("#history-detail .parent")[0].click()`);
  await until(`selLine() === "Corretta la quinta riga" && head().includes("Secondo paragrafo")`);
  const head = await js(`head()`);
  check("REQ-265 dettaglio", head.includes(at.changed) && head.includes("Anna Rossi <anna@example.invalid>") && head.includes("Corretta la quinta riga\n\nSecondo paragrafo del messaggio.") && head.includes("1 file cambiato"), head);
  await eq("REQ-265 file cambiati", `files()`, ["Cassa.cs +1 -1"]);
  await shot("cronologia");
  await js(`[...document.querySelectorAll("#history-detail button")].find((b) => b.textContent === "Copia codice").click()`);
  await eq("REQ-265 «Copia codice»", `copied`, at.changed);
  await js(`qs("#history-find").focus()`);
  const stops = [];
  for (let i = 0; i < 3; i++) { await key("Tab"); stops.push(await js(active)); }
  await key("Tab", { shift: true });
  stops.push(await js(active));
  check("REQ-271 Tab e Maiusc+Tab", stops.join() === "history-list,files,history-find,files", stops.join());
  await key("ArrowDown");
  await key("Enter");
  await until(`tabs().includes("Cassa.cs (") && say().startsWith("Differenze")`);
  await eq("REQ-266 scheda del confronto", `tabs() + "/" + say()`, `passi.txt|Cassa.cs (${at.changed.slice(0, 8)})/Differenze nel commit ${at.changed.slice(0, 8)}`);
  await eq("REQ-266 testo del commit", `qs("#editor").textContent.includes("// cambiata") && qs("#editor").textContent.includes("// riga 5")`, true);
  await eq("REQ-271 lo stato attivo resta nei file", active, "files");
  await js(`document.querySelectorAll("#diffmodes button")[1].click()`);
  await until(`qs("#content").textContent.includes("Commit ")`);
  await shot("cronologia-affiancato");
  check("REQ-266 titoli del confronto affiancato", await js(`qs("#content").textContent.includes("Commit ${at.changed.slice(0, 8)}") && qs("#content").textContent.includes("Commit ${at.renamed.slice(0, 8)}")`), await js(`qs("#editor").textContent.slice(0, 200)`));
  await js(`document.querySelectorAll("#diffmodes button")[0].click()`);

  // Menu: REQ-266, REQ-267.
  await js(`context(line("Corretta la quinta riga"))`);
  await eq("REQ-267 menu di un commit", `menu()`, ["Copia codice", "Copia messaggio"]);
  await js(`pickMenu("Copia messaggio")`);
  await until(`copied.startsWith("Corretta")`);
  await eq("REQ-267 «Copia messaggio»", `copied`, "Corretta la quinta riga\n\nSecondo paragrafo del messaggio.");
  write("Cassa/Cassa.cs", "// su disco\n");
  await js(`context(fileRow("Cassa.cs"))`);
  await eq("REQ-266 menu di un file", `menu()`, ["Confronta con il file attuale", "Apri il file", "Mostra cronologia"]);
  await js(`pickMenu("Confronta con il file attuale")`);
  await until(`say().startsWith("Differenze rispetto al commit")`);
  check("REQ-266 confronto con il file su disco", await js(`qs("#editor").textContent.includes("// su disco") && qs("#editor").textContent.includes("// cambiata")`));
  await js(`line("Rinominata la cassa").click()`);
  await until(`head().includes("Rinominata")`);
  await eq("REQ-265 file rinominato", `fileRow("Cassa.cs").title`, "Rinominato: Cassa/Vecchia.cs → Cassa/Cassa.cs");
  await js(`line("Aggiunta la cassa").click()`);
  await until(`!!fileRow("logo.bin")`);
  await js(`fileRow("logo.bin").click()`);
  await until(`!!document.querySelector("#infopane .info-card dl")`);
  await eq("REQ-165 REQ-266 file binario aggiunto: solo la versione del commit", `[...document.querySelectorAll("#infopane .info-title")].map((e) => e.textContent).join()`, `Commit ${(await js(`document.querySelector("#infopane .info-title").textContent`)).slice(7)}`);
  await js(`context(fileRow("Vecchia.cs"))`);
  await until(`menu()[0].endsWith("(no)")`);
  await eq("REQ-266 file che non esiste più", `menu()`, ["Confronta con il file attuale (no)", "Apri il file (no)", "Mostra cronologia"]);
  await key("Escape");

  // Ambito e ricerca: REQ-262, REQ-264.
  check("REQ-262 all'inizio solo il branch corrente", !(await js(`subjects().includes("Solo su un altro branch")`)) && (await js(`qs("[data-all].on").textContent`)) === "Branch corrente");
  await js(`qs('[data-all="1"]').click()`);
  await until(`subjects()[0] === "Solo su un altro branch"`);
  check("REQ-262 tutti i branch", true);
  await js(`qs('[data-all="0"]').click()`);
  await until(`subjects()[0] === "Uniti gli sconti"`);
  await js(`qs("#history-find").focus()`);
  await type("BRUNO passo 24");
  await until(`subjects().length && document.querySelector("#history-list mark")`);
  await sleep(300);
  // «24» si può trovare anche nel codice.
  const found = git("log", "--format=%H %s").trim().split("\n").filter((l) => /passo/i.test(l) && l.includes("24")).map((l) => l.slice(41)).slice(0, 10);
  await eq("REQ-264 tutte le parole, in più campi", `subjects().slice(0, 10)`, found);
  await eq("REQ-264 parti evidenziate", `[...lines()[0].querySelectorAll("mark")].map((m) => m.textContent)`, ["Passo", "24", "Bruno"]);
  await shot("cronologia-ricerca");
  await key("ArrowDown");
  await until(`selLine() === "Passo 249"`);
  await js(`qs("#history-find").focus()`);
  await type("zzz");
  await until(`qs("#history-list").textContent === "Nessun commit trovato"`);
  await until(`head() === ""`);
  check("REQ-264 nessun risultato, dettaglio vuoto", true);
  await key("Escape");
  await until(`subjects()[0] === "Uniti gli sconti"`);
  await eq("REQ-264 Esc svuota la casella", `qs("#history-find").value + ${active}`, "history-find");
  await js(`qs("#history-list").focus()`);
  await key("End");
  await until(`selLine() === "Passo 1"`);
  check("REQ-263 fino al primo commit", true);
  await until(`files().join() === "passi.txt +1 -0"`);
  await js(`fileRow("passi.txt").click()`);
  await until(`tabs().includes("passi.txt (")`);

  // Aggiornamento: REQ-270.
  await js(`qs("#history-list").scrollTop = 1200`);
  await sleep(100);
  await js(`document.elementFromPoint(qs("#history-list").getBoundingClientRect().left + 30, qs("#history-list").getBoundingClientRect().top + 40).closest(".commit-line").click()`);
  await until(`selLine().startsWith("Passo 2")`);
  const before = await js(`({ sel: selLine(), y: qs("#history-list .sel").getBoundingClientRect().top })`);
  git("commit", "-q", "--allow-empty", "-m", "Fatto fuori");
  await until(`qs("#history-list .rows").style.height === "${(Number(git("rev-list", "--count", "HEAD"))) * 24}px"`);
  const after = await js(`({ sel: selLine(), y: qs("#history-list .sel").getBoundingClientRect().top })`);
  check("REQ-270 selezione e posizione mantenute", JSON.stringify(before) === JSON.stringify(after), JSON.stringify([before, after]));
  await js(`qs("#history-list").scrollTop = 0`);
  await until(`subjects()[0] === "Fatto fuori"`);
  await js(`line("Fatto fuori").click()`);
  await until(`head().includes("Nessun file") || head().includes("0 file")`);
  git("reset", "-q", "--soft", "HEAD~1");
  await until(`subjects()[0] === "Uniti gli sconti" && head() === ""`);
  check("REQ-270 commit sparito, dettaglio vuoto", true);

  // Cronologia di un file e di una cartella: REQ-268, REQ-269.
  await js(`context(row("nuovo.txt"))`);
  await until(`menu().some((m) => m.includes("non in Git"))`);
  check("REQ-269 file non in Git", (await js(`menu()`)).includes("Mostra cronologia (file non in Git) (no)"), await js(`menu().join()`));
  await js(`context(row("Vuota"))`);
  await until(`menu().some((m) => m.includes("cartella non in Git"))`);
  check("REQ-269 cartella non in Git", true);
  await js(`row("Cassa.cs") || row("Cassa").querySelector("i").click()`);
  await until(`!!row("Cassa.cs")`);
  await js(`context(row("Cassa.cs"))`);
  await sleep(300);
  await eq("REQ-268 voce nell'albero", `menu().at(-3) + "|" + menu().includes("Mostra cronologia")`, "Mostra cronologia|true");
  await js(`pickMenu("Mostra cronologia")`);
  await until(`subjects().length === 3`);
  await eq("REQ-268 commit del file, con il vecchio nome", `lines().map((l) => l.querySelector(".subject").textContent + (l.querySelector(".was")?.textContent ?? ""))`, ["Corretta la quinta riga", "Rinominata la cassa", "Aggiunta la cassa(come Cassa/Vecchia.cs)"]);
  await eq("REQ-262 etichetta del file", `qs("#history-file span").textContent`, "File: Cassa/Cassa.cs");
  await key("ArrowDown");
  await until(`tabs().includes("Cassa.cs (${at.changed.slice(0, 8)})")`);
  await key("ArrowDown");
  await until(`tabs().includes("Cassa.cs (${at.renamed.slice(0, 8)})")`);
  await key("ArrowDown");
  await until(`tabs().includes("Vecchia.cs (${at.added.slice(0, 8)})")`);
  await eq("REQ-268 il confronto segue il commit scelto", active, "history-list");
  await shot("cronologia-file");
  await js(`qs("#history-file button").click()`);
  await until(`subjects().length > 10 && qs("#history-file").hidden`);
  check("REQ-268 × torna alla cronologia completa", true);
  await js(`context(row("Cassa"))`);
  await js(`pickMenu("Mostra cronologia")`);
  await until(`subjects().length === 3 && qs("#history-file span").textContent === "Cartella: Cassa"`);
  check("REQ-268 cronologia di una cartella", true);
  await js(`context([...document.querySelectorAll("#filetabs .ftab")].find((t) => t.textContent.startsWith("passi.txt×")))`);
  check("REQ-268 voce nelle schede", (await js(`menu()`)).includes("Mostra cronologia"), await js(`menu().join()`));
  await js(`pickMenu("Mostra cronologia")`);
  await until(`qs("#history-file span").textContent === "File: passi.txt" && subjects().length > 5`);
  await key("0", { alt: true });
  await until(`!!row("Cassa.cs")`);
  await js(`context(row("Cassa.cs"))`);
  check("REQ-268 voce nella vista Modifiche", (await js(`menu()`)).at(-1) === "Mostra cronologia", await js(`menu().join()`));
  await key("Escape");

  // Le modifiche su disco non toccano il confronto di un commit.
  await js(`qs("#history-file button").click()`);
  await until(`subjects()[0] === "Uniti gli sconti"`);
  await js(`line("Corretta la quinta riga").click()`);
  await until(`files()[0] === "Cassa.cs +1 -1"`);
  await js(`fileRow("Cassa.cs").click()`);
  await until(`tabs().includes("(${at.changed.slice(0, 8)})") && qs("#editor").textContent.includes("// cambiata")`);
  write("Cassa/Cassa.cs", "// ancora\n");
  await sleep(1200);
  check("REQ-266 il confronto di un commit non cambia con il disco", await js(`qs("#editor").textContent.includes("// cambiata") && !qs("#editor").textContent.includes("// ancora")`));

  // Dimensioni: REQ-261, REQ-262.
  const height = () => js(`Math.round(qs("#history").getBoundingClientRect().height)`);
  const drag = async (sel, dx, dy) => {
    const p = await js(`(() => { const b = qs(${JSON.stringify(sel)}).getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 }; })()`);
    const mouse = (type, x, y, extra) => cdp("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1, ...extra });
    await mouse("mousePressed", p.x, p.y, { buttons: 1 });
    await mouse("mouseMoved", p.x + dx, p.y + dy, { buttons: 1 });
    await mouse("mouseReleased", p.x + dx, p.y + dy);
    await sleep(60);
  };
  check("REQ-261 altezza iniziale", (await height()) === 300, String(await height()));
  await drag(".edge-top", 0, 900);
  check("REQ-261 altezza minima", (await height()) === 120, String(await height()));
  await drag(".edge-top", 0, -2000);
  check("REQ-261 area dei file di almeno 150 pixel", (await js(`Math.round(qs("#top").getBoundingClientRect().height)`)) === 150, await js(`qs("#top").getBoundingClientRect().height`));
  await js(`qs(".edge-top").dispatchEvent(new MouseEvent("dblclick"))`);
  check("REQ-261 doppio clic", (await height()) === 300, String(await height()));
  const width = () => js(`Math.round(qs("#history-detail").getBoundingClientRect().width)`);
  const w = await width();
  await drag(".edge-side", -80, 0);
  check("REQ-262 bordo tra elenco e dettaglio", Math.abs((await width()) - w - 80) <= 3, `${w} ${await width()}`);

  // Menu dell'applicazione: REQ-302.
  const bar = async (name) => {
    await js(`qs("#btn-menu").click()`);
    await js(`[...document.querySelectorAll("#menubar button")].find((b) => b.textContent === ${JSON.stringify(name)}).dispatchEvent(new PointerEvent("pointerenter"))`);
    return js(`[...document.querySelectorAll("#menu button")].map((b) => b.textContent)`);
  };
  check("REQ-302 «Visualizza»", (await bar("Visualizza")).includes("GitAlt+9"));
  await key("Escape");
  check("REQ-302 «Git»", (await bar("Git")).at(-1) === "Mostra cronologiaAlt+9");
  await key("Escape");
  await eq("nessun errore nella pagina", `errors`, []);
});

// REQ-261: aperto o chiuso e altezza restano; REQ-272: repository vuoto.
const empty = join(base, "Vuoto");
execFileSync("git", ["init", "-q", empty]);
await launchApp({ ...run, repo: empty }, async ({ js, until, shot }) => {
  await js(HELPERS);
  await until(`qs("#history-list").textContent === "Nessun commit"`);
  check("REQ-261 pannello ancora aperto; REQ-272 «Nessun commit»", await js(`open9()`));
  await shot("cronologia-vuota");
});
rmSync(base, { recursive: true, force: true, maxRetries: 5 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
