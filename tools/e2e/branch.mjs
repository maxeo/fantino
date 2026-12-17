// Prova dal vivo dei branch (REQ-195, REQ-234, REQ-250 - REQ-259, REQ-301): menu con ricerca, cambio, branch remoti,
// nuovo branch, HEAD staccato, 2.000 branch. Solo Windows, su repository finti; la configurazione globale di Git è un
// file temporaneo.
// Uso: node tools/e2e/branch.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-branch-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const git = (dir, ...args) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" });
const remote = join(base, "remoto.git");
const repo = join(base, "Officina");
const empty = join(base, "Vuoto");
git(base, "init", "-q", empty);
const write = (name, text) => writeFileSync(join(repo, name), text);
const read = (name) => readFileSync(join(repo, name), "utf8");
const commit = (name, text) => { write(name, text); git(repo, "add", "."); git(repo, "commit", "-qm", `Cambiato ${name}`); };
const now = () => git(repo, "branch", "--show-current").trim();

git(base, "init", "-q", "--bare", remote);
git(base, "clone", "-q", remote, repo);
commit("uno.txt", "uno\n");
commit("note.txt", "note\n");
git(repo, "switch", "-qc", "lavoro/cassa");
commit("uno.txt", "uno dal lavoro\n");
commit("cassa.txt", "cassa\n");
git(repo, "switch", "-qc", "solo-remoto");
git(repo, "push", "-q", "-u", "origin", "main", "lavoro/cassa", "solo-remoto");
commit("uno.txt", "uno dal lavoro, più avanti\n");
git(repo, "push", "-q", "origin", "solo-remoto:lavoro/cassa");
git(repo, "switch", "-q", "main");
git(repo, "branch", "-qD", "solo-remoto");
git(repo, "branch", "senza-remoto");
git(repo, "push", "-q", "origin", "senza-remoto");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

await launchApp({ repo, out, recent: [repo, empty], data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.say = () => qs("#status").textContent;
    window.tab = () => qs(".tab.on .branch")?.textContent;
    window.alertText = () => qs("#alert").hidden ? "" : qs("#alert").textContent;
    window.names = () => [...document.querySelectorAll("#branches .branch, #branches .section")].map((b) => b.classList.contains("section") ? "[" + b.textContent + "]" : b.dataset.name).join("|");
    window.row = (n, last) => [...document.querySelectorAll("#branches .branch")].filter((b) => b.dataset.name === n).at(last ? -1 : 0);
    window.dialog = () => qs("dialog.confirm[open]");
    window.button = (t) => [...dialog().querySelectorAll("button")].find((b) => b.textContent === t);
    window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  const open = async () => {
    await until(`qs("#gitop").hidden && !qs("#branches:popover-open") && !!qs(".tab.on .branch")`);
    await js(`qs("#alert .x")?.click(); qs("#status").textContent = ""; qs(".tab.on .branch").click()`);
    await until(`!!qs("#branches:popover-open .branch")`);
  };
  const go = async (name, last = false) => {
    await open();
    await js(`row(${JSON.stringify(name)}, ${last}).click()`);
    // La chiusura di una scheda può scrivere nella barra prima dell'esito del cambio.
    await until(`(say().startsWith("Passato a ") || say().startsWith("Creato ") || !!alertText() || !!dialog()) && qs("#gitop").hidden`);
  };
  await until(`tab() === "main"`);

  // REQ-234, REQ-251: azioni ed elenco.
  await open();
  const actions = await js(`[...qs("#branches").querySelectorAll("button:not(.branch)")].map((b) => b.textContent).join("|")`);
  check("REQ-234 azioni del menu", actions === "PullCtrl+T|Push...Ctrl+Shift+K|Fetch|Commit...Ctrl+K|Nuovo branch...", actions);
  check("REQ-251 «Cerca branch» è attiva", await js(`document.activeElement === qs("#branches .find") && qs("#branches .find").placeholder === "Cerca branch"`));
  const list = await js(`names()`);
  check("REQ-251 locali e remoti in ordine", list === "[Locali]|main|lavoro/cassa|senza-remoto|[Remoti]|origin/lavoro/cassa|origin/main|origin/senza-remoto|origin/solo-remoto", list);
  check("REQ-251 il corrente ha la spunta", await js(`row("main").classList.contains("current") && row("main").querySelector(".tick").textContent === "✓"`));
  await until(`!!row("lavoro/cassa").querySelector(".sync")`);
  check("REQ-251 numeri accanto al branch", (await js(`row("lavoro/cassa").querySelector(".sync").textContent`)) === "↓1");
  await key("Enter");
  check("REQ-259 Invio senza selezione lascia aperto il menu", await js('!!qs("#branches:popover-open")'));
  await shot("branch-menu");

  // REQ-252: ricerca.
  await type("CASSA lav");
  check("REQ-252 restano i branch con tutte le parole", (await js(`names()`)) === "[Locali]|lavoro/cassa|[Remoti]|origin/lavoro/cassa", await js(`names()`));
  check("REQ-252 parti trovate evidenziate, azioni nascoste", await js(`[...row("lavoro/cassa").querySelectorAll("mark")].map((m) => m.textContent).join() === "lav,cassa" && !qs("#branches button:not(.branch)").checkVisibility()`));
  await shot("branch-ricerca");
  await type("zzz");
  check("REQ-252 «Nessun branch trovato»", (await js(`qs("#branches .empty").textContent`)) === "Nessun branch trovato");
  await key("Escape");
  check("REQ-234 Esc chiude il menu", await js(`!qs("#branches:popover-open")`));

  // REQ-259: tratteniamo la risposta con i numeri mentre si seleziona un remoto omonimo di un locale.
  git(repo, "branch", "origin/main");
  await js(`
    window.release = null;
    const callbacks = window.__TAURI_INTERNALS__.callbacks;
    callbacks.set = function(id, fn) {
      return Map.prototype.set.call(this, id, result => {
        if (!result?.locals?.some(l => l.behind)) return fn(result);
        delete callbacks.set;
        window.release = () => fn(result);
      });
    };
  `);
  await open();
  await until("!!window.release");
  await type("origin/main");
  await key("ArrowDown");
  await js('window.prima = qs("#branches .sel"); window.release()');
  await until("!window.prima.isConnected");
  check("REQ-259 i numeri non spostano la scelta dal remoto al locale", await js('row("origin/main", true).classList.contains("sel")'));
  await key("Escape");
  git(repo, "branch", "-qD", "origin/main");

  write(".git/HEAD.lock", "occupato");
  await go("lavoro/cassa");
  check("REQ-197 il blocco di HEAD resta al suo posto", now() === "main" && read(".git/HEAD.lock") === "occupato" && (await js("alertText()")).includes("Un altro programma sta usando il repository Git"));
  rmSync(join(repo, ".git", "HEAD.lock"));

  // REQ-252, REQ-253: frecce e Invio; le modifiche non toccate restano.
  write("note.txt", "note mie\n");
  await open();
  await type("cassa");
  await key("ArrowDown");
  await key("ArrowUp");
  await key("Enter");
  await until(`say().startsWith("Passato a")`);
  check("REQ-253 messaggio", (await js(`say()`)) === "Passato a lavoro/cassa, le modifiche non committate sono rimaste", await js(`say()`));
  await until(`tab() === "lavoro/cassa"`);
  check("REQ-253 file del branch e modifiche mie", now() === "lavoro/cassa" && read("uno.txt") === "uno dal lavoro\n" && read("note.txt") === "note mie\n");
  await until(`!![...document.querySelectorAll("#tree .row")].find((r) => r.dataset.path === "cassa.txt")`);
  check("REQ-253 l'albero mostra i file del branch", true);

  // REQ-254, REQ-195: file che il cambio sovrascriverebbe, scritto ma non ancora salvato.
  await js(`[...document.querySelectorAll("#tree .row")].find((r) => r.dataset.path === "uno.txt").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`qs("#editor .cm-content")?.textContent.includes("uno dal lavoro")`);
  await js(`qs("#editor .cm-content").focus()`);
  await type("MIO ");
  await go("main");
  const text = await js(`alertText()`);
  check("REQ-254 il cambio non si fa", text.includes("Cambio di branch non fatto") && text.includes("main ha versioni diverse di file che hai modificato") && text.includes("uno.txt") && !text.includes("note.txt"), text);
  check("REQ-195 il testo è salvato e non si perde", now() === "lavoro/cassa" && read("uno.txt").includes("MIO "), read("uno.txt"));
  await shot("branch-file-modificati");
  git(repo, "checkout", "-q", "--", "uno.txt", "note.txt");
  await until(`!qs("#editor .cm-content").textContent.includes("MIO")`);

  // La scheda del file che manca nel branch precedente si chiude.
  await js('[...document.querySelectorAll("#tree .row")].find(r => r.dataset.path === "cassa.txt").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))');
  await until('qs(".ftab.on .name")?.textContent === "cassa.txt"');
  await go("main");
  await until('![...document.querySelectorAll(".ftab .name")].some(t => t.textContent === "cassa.txt")');
  await until('qs("#editor .cm-content")?.textContent === "uno"');
  check("REQ-196 il file sparito si chiude e il testo rimasto si aggiorna", await js('qs("#editor .cm-content").textContent === "uno"'));

  // REQ-255: remoto con locale collegato, senza locale, con locale non collegato.
  await go("origin/lavoro/cassa");
  check("REQ-255 locale collegato, con commit da ricevere", (await js(`say()`)) === "Passato a lavoro/cassa. lavoro/cassa ha 1 commit da ricevere: fai un pull", await js(`say()`));
  await go("origin/solo-remoto");
  check("REQ-255 branch creato dal remoto", (await js(`say()`)) === "Creato solo-remoto da origin/solo-remoto", await js(`say()`));
  check("REQ-255 il branch è collegato", git(repo, "rev-parse", "--abbrev-ref", "@{upstream}").trim() === "origin/solo-remoto");
  await go("origin/senza-remoto");
  check("REQ-255 locale non collegato", (await js(`alertText()`)).includes("Esiste già un branch locale senza-remoto non collegato a origin/senza-remoto") && now() === "solo-remoto", await js(`alertText()`));
  await go("main");

  // REQ-256, REQ-257: nuovo branch.
  const create = async () => {
    await open();
    await js(`[...qs("#branches").querySelectorAll("button")].find((b) => b.textContent === "Nuovo branch...").click()`);
    await until(`!!dialog()`);
  };
  await js('qs("#editor .cm-content").focus()');
  await type("DA SALVARE ");
  await create();
  check("REQ-256 finestra «Nuovo branch»", await js(`dialog().querySelector(".title").textContent === "Nuovo branch" && dialog().textContent.includes("Parte da main") && dialog().querySelector("[type=checkbox]").checked && button("Crea").disabled`));
  const error = async (name) => {
    await js(`(() => { const i = dialog().querySelector("input"); i.value = ""; i.focus(); })()`);
    if (name) await type(name);
    return js(`dialog().querySelector(".error").textContent + "|" + button("Crea").disabled`);
  };
  for (const bad of ["con spazi", "a..b", "-x", "a.", "a.lock", "a~b", "a\\b"]) check(`REQ-257 «${bad}» non è valido`, (await error(bad)).startsWith("Nome non valido"));
  await shot("branch-nuovo-errore");
  check("REQ-257 nome già usato con altre maiuscole", (await error("MAIN")) === "Esiste già il branch main|true", await error("MAIN"));
  for (const name of ["@", "a\u00a0b", "a./b"]) {
    git(repo, "check-ref-format", "--branch", name);
    check(`REQ-257 Git accetta «${name}»`, (await error(name)) === "|false");
  }
  check("REQ-257 nome valido", (await error("nuova/funzione")) === "|false");
  await key("Enter");
  await until(`tab() === "nuova/funzione" && say().startsWith("Creato")`);
  check("REQ-256 creato e attivo", now() === "nuova/funzione" && (await js(`say()`)).startsWith("Creato nuova/funzione da main"), await js(`say()`));
  check("REQ-195 prima di passare al nuovo branch si salva", read("uno.txt").includes("DA SALVARE "));
  git(repo, "checkout", "-q", "--", "uno.txt");
  await until('!qs("#editor .cm-content").textContent.includes("DA SALVARE ")');
  await create();
  await js(`dialog().querySelector("[type=checkbox]").click()`);
  await error("in-attesa");
  await js(`button("Crea").click()`);
  await until(`say().startsWith("Creato in-attesa")`);
  check("REQ-256 creato senza passarci", now() === "nuova/funzione" && git(repo, "branch", "--list", "in-attesa").includes("in-attesa"));

  // REQ-250, REQ-258: HEAD staccato da un altro programma, con un commit che non è su nessun branch.
  git(repo, "switch", "-q", "--detach");
  commit("uno.txt", "uno staccato\n");
  const short = git(repo, "rev-parse", "HEAD").slice(0, 7);
  await until(`tab() === ${JSON.stringify(short)}`);
  check("REQ-250 codice breve con il suggerimento", (await js(`qs(".tab.on .branch").title`)) === `Non sei su un branch: commit ${short}`);
  await go("main");
  check("REQ-258 conferma con i commit", await js(`dialog()?.querySelector(".title").textContent === "Alcuni commit non sono su nessun branch" && dialog().textContent.includes("Cambiato uno.txt") && dialog().textContent.includes("Passando a main non saranno più visibili in Fantino. Per tenerli crea prima un branch.")`));
  check("REQ-258 stato attivo su «Annulla»", await js(`document.activeElement === button("Annulla")`));
  await shot("branch-staccato");
  await key("Escape");
  check("REQ-258 «Annulla» non cambia nulla", now() === "" && read("uno.txt") === "uno staccato\n");
  await go("main");
  await js(`button("Crea un branch...").click()`);
  await until(`dialog()?.querySelector(".title").textContent === "Nuovo branch"`);
  check("REQ-258 «Nuovo branch» parte dal commit", await js(`dialog().textContent.includes("Parte da ${short}")`));
  await type("salvato");
  await key("Enter");
  await until(`tab() === "salvato" && say().startsWith("Creato")`);
  git(repo, "switch", "-q", "--detach");
  commit("uno.txt", "uno perso\n");
  await until(`qs(".tab.on .branch.detached") && tab() !== ${JSON.stringify(short)}`);
  await go("main");
  await js(`button("Cambia comunque").click()`);
  await until(`tab() === "main" && say().startsWith("Passato")`);
  check("REQ-258 «Cambia comunque»", now() === "main" && read("uno.txt") === "uno\n");

  // Aspetto a 700x400.
  await cdp("Emulation.setDeviceMetricsOverride", { width: 700, height: 400, deviceScaleFactor: 0, mobile: false });
  await open();
  check("a 700x400 il menu sta nella finestra", await js(`(() => { const r = qs("#branches").getBoundingClientRect(); return r.right <= innerWidth && r.bottom <= innerHeight; })()`));
  await shot("branch-700x400");
  await key("Escape");
  await cdp("Emulation.clearDeviceMetricsOverride");

  // REQ-259, REQ-301: 2.000 branch creati da un altro programma.
  const id = git(repo, "rev-parse", "HEAD").trim();
  execFileSync("git", ["-C", repo, "update-ref", "--stdin"], { input: Array.from({ length: 2000 }, (_, i) => `create refs/heads/gruppo/ramo-${String(i).padStart(4, "0")} ${id}\n`).join("") });
  git(repo, "pack-refs", "--all");
  await sleep(1500);
  const times = await js(`(async () => {
    const t = performance.now();
    qs(".tab.on .branch").click();
    const shown = performance.now() - t;
    while (!qs('#branches .branch')) await new Promise(requestAnimationFrame);
    qs("#branches").getBoundingClientRect();
    const full = performance.now() - t;
    let worst = 0;
    for (const v of ["r", "ra", "ram", "ramo", "ramo-1", "ramo-19", "ramo-199"]) {
      const s = performance.now();
      qs("#branches .find").value = v;
      qs("#branches .find").dispatchEvent(new Event("input"));
      qs("#branches").getBoundingClientRect();
      worst = Math.max(worst, performance.now() - s);
    }
    return { shown, full, worst, left: document.querySelectorAll("#branches .branch").length };
  })()`);
  console.log(`2.000 branch: menu in ${Math.round(times.shown)} ms, elenco in ${Math.round(times.full)} ms, ricerca al più ${Math.round(times.worst)} ms`);
  check("REQ-301 menu con 2.000 branch entro 0,5 secondi", times.full < 500, `${times.full} ms`);
  check("REQ-301 la ricerca segue la digitazione", times.worst < 100 && times.left === 10, JSON.stringify(times));
  await key("Escape");
  // Cambio di progetto mentre si stanno leggendo i branch.
  await js('qs(".tab.on .branch").click(); qs("#btn-project").click()');
  await until('!!qs("#projects .project")');
  await js('[...document.querySelectorAll("#projects .project")].find((b) => b.textContent.includes("Vuoto")).click()');
  await until('qs(".tab.on .name")?.textContent === "Vuoto" && tab() === "main"');
  await js('qs(".tab.on .branch").click()');
  await until('!!qs("#branches:popover-open") && !qs("#branches .empty")');
  check("REQ-259 nessun branch del progetto precedente", await js('names() === ""'));
  check("REQ-234 senza commit la creazione è disattivata col motivo", await js('!![...qs("#branches").querySelectorAll("button:disabled")].find(b => b.textContent === "Nuovo branch..." && b.title.includes("non ha ancora commit"))'));
  await key("Escape");
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));
  check("nessun file temporaneo lasciato", !existsSync(join(repo, ".git", "index.lock")));
});

for (let i = 0; i < 20; i++) {
  try { rmSync(base, { recursive: true, force: true }); break; } catch { await sleep(500); }
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
