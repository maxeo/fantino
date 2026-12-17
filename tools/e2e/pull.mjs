// Prova dal vivo di fetch e pull (REQ-195, REQ-201, REQ-235 - REQ-240, REQ-243, REQ-244, REQ-247, REQ-248): voci dei
// menu, Ctrl+T, schede con testo non salvato, modifiche locali, conflitti, annullamento, password. Solo Windows, su
// repository finti con remoti locali «bare» e un server HTTP finto; la configurazione globale di Git è un file temporaneo.
// Uso: node tools/e2e/pull.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-pull-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const git = (dir, ...args) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" });
const remote = join(base, "remoto.git");
const repo = join(base, "Officina");
const mate = join(base, "Collega");
const alone = join(base, "Solo");
const write = (dir, name, text) => writeFileSync(join(dir, name), text);
const read = (dir, name) => readFileSync(join(dir, name), "utf8");
const commit = (dir, name, text = name + "\n", message = `Cambiato ${name}`) => {
  write(dir, name, text);
  git(dir, "add", ".");
  git(dir, "commit", "-qm", message);
};
/** Commit del collega, già inviato al remoto. */
const theirs = (name, text) => {
  commit(mate, name, text, `Collega: ${name}`);
  git(mate, "push", "-q");
};
const lines = Array.from({ length: 200 }, (_, i) => `riga ${i + 1}`);

git(base, "init", "-q", "--bare", remote);
git(base, "clone", "-q", remote, repo);
write(repo, "lungo.txt", lines.join("\n") + "\n");
write(repo, "note.txt", "note\n");
commit(repo, "uno.txt", "uno\ndue\ntre\n");
git(repo, "push", "-q", "-u", "origin", "main");
git(base, "clone", "-q", remote, mate);
mkdirSync(alone);
git(alone, "init", "-q");
commit(alone, "solo.txt");

// Server HTTP finto: chiede utente e password, poi passa la richiesta a `git http-backend`.
const backend = join(execFileSync("git", ["--exec-path"], { encoding: "utf8" }).trim(), "git-http-backend.exe");
const right = "Basic " + Buffer.from("anna:giusta").toString("base64");
const server = createServer((req, res) => {
  if (req.headers.authorization !== right) {
    res.writeHead(401, { "WWW-Authenticate": 'Basic realm="prova"' });
    return res.end();
  }
  const url = new URL(req.url, "http://x");
  const cgi = spawn(backend, [], {
    env: {
      ...process.env, GIT_PROJECT_ROOT: base, GIT_HTTP_EXPORT_ALL: "1", PATH_INFO: decodeURIComponent(url.pathname), QUERY_STRING: url.search.slice(1),
      REQUEST_METHOD: req.method, CONTENT_TYPE: req.headers["content-type"] ?? "", CONTENT_LENGTH: req.headers["content-length"] ?? "",
      HTTP_CONTENT_ENCODING: req.headers["content-encoding"] ?? "", REMOTE_USER: "anna", REMOTE_ADDR: "127.0.0.1",
    },
  });
  req.pipe(cgi.stdin);
  const chunks = [];
  cgi.stdout.on("data", (c) => chunks.push(c));
  cgi.on("close", () => {
    const all = Buffer.concat(chunks);
    const end = all.indexOf("\r\n\r\n");
    const headers = all.subarray(0, end).toString().split("\r\n").map((l) => l.split(/:\s*/, 2));
    const status = Number(headers.find(([k]) => k.toLowerCase() === "status")?.[1]?.slice(0, 3) ?? 200);
    res.writeHead(status, Object.fromEntries(headers.filter(([k]) => k.toLowerCase() !== "status")));
    res.end(all.subarray(end + 4));
  });
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const http = `http://127.0.0.1:${server.address().port}/remoto.git`;

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

await launchApp({ repo, out, recent: [repo, alone], data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot, closes }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.say = () => qs("#status").textContent;
    window.alertText = () => qs("#alert").hidden ? "" : qs("#alert").textContent;
    window.alertItems = () => [...document.querySelectorAll("#alert .item")].map((i) => i.textContent).join("|");
    window.sync = () => qs(".tab.on .sync")?.textContent ?? "";
    window.items = () => [...document.querySelectorAll("#menu button")].map((b) => b.textContent + (b.disabled ? " [" + (b.title || "disattivata") + "]" : ""));
    window.gitMenu = () => { qs("#btn-menu").click(); [...document.querySelectorAll("#menubar button")].find((b) => b.textContent === "Git").click(); };
    window.pick = (label) => [...document.querySelectorAll("#menu button")].find((b) => b.textContent.startsWith(label)).click();
    window.view = () => qs("#editor .cm-content").cmTile.root.view;
    window.ftab = (n) => [...document.querySelectorAll(".ftab")].find((e) => e.querySelector(".name").textContent === n);
    window.openPath = async (p) => {
      for (let i = 0; i < 50; i++) {
        const r = [...document.querySelectorAll("#tree .row")].find((r) => !r.dataset.path && r.querySelector("i.closed"));
        if (!r) break;
        r.click();
        await new Promise((ok) => setTimeout(ok, 30));
      }
      [...document.querySelectorAll("#tree .row[data-path]")].find((r) => r.dataset.path === p).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    };
    window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  const menuItems = async () => {
    await js(`gitMenu()`);
    await until(`!!qs("#menu:popover-open button")`);
    const list = await js(`items()`);
    await key("Escape");
    await key("Escape");
    return list;
  };
  const fromMenu = async (label) => {
    await js(`qs("#status").textContent = ""; gitMenu()`);
    await until(`!!qs("#menu:popover-open button")`);
    await js(`pick(${JSON.stringify(label)})`);
  };
  const ctrlT = async () => {
    await js(`qs("#status").textContent = ""`);
    await key("T", { ctrl: true });
  };
  const reset = async () => {
    await js(`qs("#alert .x")?.click()`);
    await until(`qs("#gitop").hidden`);
  };
  await until(`qs(".tab.on .branch")?.textContent === "main"`);

  // REQ-234, REQ-302: «Pull» e «Fetch» nei menu.
  await js(`qs(".tab.on .branch").click()`);
  await until(`!!qs("#branches:popover-open .branch")`);
  check("REQ-234 «Pull» (Ctrl+T) e «Fetch» nel menu del branch", (await js(`[...document.querySelectorAll("#branches button:not(.branch)")].map((b) => b.textContent).join("|")`)) === "PullCtrl+T|Push...Ctrl+Shift+K|Fetch|Commit...Ctrl+K|Nuovo branch...", await js(`[...document.querySelectorAll("#branches button:not(.branch)")].map((b) => b.textContent).join("|")`));
  await shot("pull-menu-branch");
  await key("Escape");
  check("REQ-302 le stesse voci nel menu «Git»", (await menuItems()).join("|") === "PullCtrl+T|Push...Ctrl+Shift+K|Fetch|Commit...Ctrl+K|Nuovo branch...|Mostra cronologiaAlt+9");

  // REQ-235: fetch, numeri aggiornati subito, «nessuna novità».
  theirs("lungo.txt", ["riga 1 cambiata dal collega", ...lines.slice(1)].join("\n") + "\n");
  theirs("altro.txt", "altro\n");
  await fromMenu("Fetch");
  await until(`say().startsWith("Fetch completato")`);
  check("REQ-235 «Fetch completato: 2 commit da ricevere»", (await js(`say()`)) === "Fetch completato: 2 commit da ricevere", await js(`say()`));
  await until(`sync() === "↓2"`);
  check("REQ-235 i file non cambiano", read(repo, "lungo.txt").startsWith("riga 1\n"));
  await fromMenu("Fetch");
  await until(`say().startsWith("Fetch completato")`);
  check("REQ-235 «Fetch completato: nessuna novità»", (await js(`say()`)) === "Fetch completato: nessuna novità", await js(`say()`));

  // REQ-248: con più remoti uno irraggiungibile non ferma gli altri.
  git(repo, "remote", "add", "lontano", "http://127.0.0.1:1/remoto.git");
  theirs("tre.txt", "tre\n");
  await fromMenu("Fetch");
  await until(`alertText().includes("Fetch non riuscito")`);
  check("REQ-248 «Impossibile raggiungere lontano: ...»", (await js(`alertText()`)).includes("Impossibile raggiungere lontano: "), await js(`alertText()`));
  await until(`sync() === "↓3"`);
  check("REQ-248 il remoto raggiungibile è stato letto", true);
  await shot("pull-fetch-lontano");
  git(repo, "remote", "remove", "lontano");
  await reset();

  // REQ-195, REQ-196, REQ-236, REQ-238: il pull salva prima le schede, porta avanti il branch e aggiorna le schede
  // conservando cursore e scorrimento.
  await js(`openPath("lungo.txt")`);
  await until(`qs(".ftab.on .name")?.textContent === "lungo.txt" && view().state.doc.lines > 100`);
  await js(`view().dispatch({ selection: { anchor: view().state.doc.line(120).from } }); view().scrollDOM.scrollTop = 1500`);
  await sleep(200);
  const scroll = await js(`view().scrollDOM.scrollTop`);
  await js(`openPath("note.txt")`);
  await until(`qs(".ftab.on .name")?.textContent === "note.txt"`);
  await js(`view().focus(); view().dispatch({ selection: { anchor: view().state.doc.length } })`);
  await type("testo non salvato\n");
  await ctrlT();
  await until(`!qs("#gitop").hidden || say().startsWith("Pull")`);
  await until(`say().startsWith("Pull completato")`);
  check("REQ-238 «Pull completato: 3 commit ricevuti, 3 file cambiati»", (await js(`say()`)) === "Pull completato: 3 commit ricevuti, 3 file cambiati", await js(`say()`));
  check("REQ-195 il testo non salvato è stato salvato prima", read(repo, "note.txt") === "note\ntesto non salvato\n", JSON.stringify(read(repo, "note.txt")));
  check("REQ-238 il branch è andato avanti", git(repo, "rev-parse", "HEAD") === git(mate, "rev-parse", "HEAD") && read(repo, "altro.txt") === "altro\n");
  await until(`!qs(".tab.on .sync")`);
  check("REQ-233 numeri aggiornati subito", true);
  await js(`ftab("lungo.txt").click()`);
  await until(`qs(".ftab.on .name")?.textContent === "lungo.txt" && view().state.doc.line(1).text === "riga 1 cambiata dal collega"`);
  const at = await js(`view().state.doc.lineAt(view().state.selection.main.head).number`);
  const now = await js(`view().scrollDOM.scrollTop`);
  check("REQ-196 la scheda mostra il file nuovo con cursore e scorrimento conservati", at === 120 && Math.abs(now - scroll) < 3, `riga ${at}, scorrimento ${now} invece di ${scroll}`);
  await ctrlT();
  await until(`say() === "Già aggiornato"`);
  check("REQ-238 «Già aggiornato»", true);

  // REQ-239: i commit ricevuti toccano un file modificato in locale: nessun file cambia.
  theirs("uno.txt", "uno\nDUE\ntre\n");
  theirs("quattro.txt", "quattro\n");
  write(repo, "uno.txt", "uno\ndue\ntre\nmia riga\n");
  const before = git(repo, "rev-parse", "HEAD").trim();
  await ctrlT();
  await until(`alertText().includes("Pull non fatto")`);
  check("REQ-239 riquadro con il testo e l'elenco dei file", (await js(`alertText()`)).includes("I commit ricevuti cambiano file che hai modificato. Fai il commit o scarta le modifiche di questi file e riprova.") && (await js(`alertItems()`)) === "uno.txt", await js(`alertText()`));
  check("REQ-239 nessun file cambiato", git(repo, "rev-parse", "HEAD").trim() === before && read(repo, "uno.txt") === "uno\ndue\ntre\nmia riga\n" && !git(repo, "status", "--porcelain").includes("quattro"));
  await until(`sync() === "↓2"`);
  check("REQ-239 i commit ricevuti contano tra quelli da ricevere", true);
  await shot("pull-file-modificati");

  // REQ-240: conflitto: tutto resta com'era, senza file in rosso.
  git(repo, "checkout", "-q", "--", "uno.txt");
  commit(repo, "uno.txt", "uno\nMIO\ntre\n", "Mio uno.txt");
  write(repo, "note.txt", "note preparata\n");
  git(repo, "add", "note.txt");
  write(repo, "note.txt", "note su disco\n");
  const staged = git(repo, "ls-files", "--stage");
  const mine = git(repo, "rev-parse", "HEAD").trim();
  await reset();
  await ctrlT();
  await until(`alertText().includes("Pull non fatto")`);
  check("REQ-240 riquadro del conflitto con i file", (await js(`alertText()`)).includes("I commit ricevuti sono in conflitto con i tuoi. Fantino non risolve i conflitti: usa un altro programma.") && (await js(`alertItems()`)) === "uno.txt", await js(`alertText()`));
  check("REQ-240 repository, indice e file come prima", git(repo, "rev-parse", "HEAD").trim() === mine && git(repo, "ls-files", "--stage") === staged && read(repo, "uno.txt") === "uno\nMIO\ntre\n" && !git(repo, "status", "--porcelain").includes("UU"));
  await shot("pull-conflitto");
  git(repo, "reset", "-q", "--hard", before);

  // REQ-243: dalla finestra «Push» con commit da ricevere, «Pull» avvia il pull e crea il merge.
  commit(repo, "cinque.txt");
  const message = git(repo, "fmt-merge-msg", "-F", ".git/FETCH_HEAD").trim();
  await until(`sync() === "↑1 ↓2"`);
  await reset();
  await key("K", { ctrl: true, shift: true });
  await until(`!!qs("dialog.push[open]") && !qs("dialog.push .warn button").hidden`);
  await shot("pull-dalla-finestra-push");
  await js(`qs("#status").textContent = ""; qs("dialog.push .warn button").click()`);
  await until(`say().startsWith("Pull completato")`);
  check("REQ-243 «Pull» nella finestra «Push» fa il pull", !(await js(`!!qs("dialog.push[open]")`)) && (await js(`say()`)) === "Pull completato: 2 commit ricevuti, 2 file cambiati", await js(`say()`));
  check("REQ-238 commit di merge con il messaggio di Git", git(repo, "log", "-1", "--format=%P %s").trim().split(" ").length > 3 && git(repo, "log", "-1", "--format=%s").trim() === message);
  await until(`sync() === "↑2"`);

  // REQ-244: il push rifiutato offre «Pull».
  theirs("sei.txt", "sei\n");
  await key("K", { ctrl: true, shift: true });
  await until(`!!qs("dialog.push[open]")`);
  await js(`qs("dialog.push .primary").click()`);
  await until(`!!qs("#alert .primary")`);
  await shot("pull-push-rifiutato");
  git(repo, "checkout", "-q", "--detach");
  await until(`qs("#alert .primary")?.disabled && qs("#alert .primary").title === "Non sei su un branch"`);
  check("REQ-237 «Pull» disattivato nel riquadro con HEAD staccato", true);
  git(repo, "checkout", "-q", "main");
  await until(`!qs("#alert .primary").disabled`);
  await js(`qs("#status").textContent = ""; qs("#alert .primary").click()`);
  await until(`say().startsWith("Pull completato")`);
  check("REQ-244 «Pull» nel riquadro fa il pull e il riquadro si chiude", (await js(`say()`)) === "Pull completato: 1 commit ricevuto, 1 file cambiato" && await js(`qs("#alert").hidden`), await js(`say()`));

  // REQ-247: «Annulla» durante il download; intanto le altre operazioni Git sono disattivate.
  theirs("sette.txt", "sette\n");
  git(repo, "config", "remote.origin.uploadpack", "sleep 60; git-upload-pack");
  await ctrlT();
  await until(`!qs("#gitop").hidden`);
  check("REQ-192 «Pull in corso...» con «Annulla» attivo", (await js(`qs("#gitop .text").textContent`)).startsWith("Pull in corso...") && await js(`!qs("#gitop button").hidden && !qs("#gitop button").disabled`));
  check("REQ-192 «Fetch» disattivato durante il pull", (await menuItems()).includes("Fetch [È in corso un'operazione Git]"));
  await shot("pull-in-corso");
  const t = Date.now();
  await js(`qs("#gitop button").click()`);
  await until(`say() === "Pull annullato"`);
  check("REQ-247 «Pull annullato» subito, niente cambiato", Date.now() - t < 5000 && !existsSync(join(repo, "sette.txt")) && git(repo, "status", "--porcelain") === "", `${Date.now() - t} ms`);
  git(repo, "config", "--unset", "remote.origin.uploadpack");

  // REQ-202 - REQ-204: password chiesta dal server per il pull.
  git(repo, "remote", "set-url", "origin", http);
  await ctrlT();
  await until(`!!qs("#prompts .prompt")`);
  await key("Escape");
  await until(`say() === "Pull annullato"`);
  check("REQ-204 Esc nella domanda: «Pull annullato»", true);
  await ctrlT();
  await until(`!!qs("#prompts .prompt")`);
  await type("anna");
  await key("Enter");
  await until(`qs("#prompts .question")?.textContent.startsWith("Password for")`);
  await type("giusta");
  await key("Enter");
  await until(`say().startsWith("Pull completato")`);
  check("REQ-202 pull con la password", read(repo, "sette.txt") === "sette\n");
  git(repo, "remote", "set-url", "origin", remote);

  // REQ-237, Ctrl+T: branch senza branch remoto, branch remoto eliminato, HEAD staccato.
  git(repo, "checkout", "-q", "-b", "nuova");
  await until(`qs(".tab.on .branch")?.textContent === "nuova"`);
  check("REQ-237 senza branch remoto", (await menuItems())[0] === "PullCtrl+T [Il branch nuova non ha un branch remoto: fai prima un push]");
  await ctrlT();
  await until(`!!say()`);
  check("REQ-237 Ctrl+T lo dice nella barra di stato", (await js(`say()`)) === "Il branch nuova non ha un branch remoto: fai prima un push", await js(`say()`));
  // Destinazione omonima con commit da ricevere, ma senza collegamento per il pull.
  const other = git(repo, "commit-tree", "HEAD^{tree}", "-m", "Altro").trim();
  git(repo, "update-ref", "refs/remotes/origin/nuova", other);
  await key("K", { ctrl: true, shift: true });
  await until(`!!qs("dialog.push[open]")`);
  check("REQ-237 «Pull» disattivato nella finestra senza collegamento", await js(`qs("dialog.push .warn button").disabled && qs("dialog.push .warn button").title === "Il branch nuova non ha un branch remoto: fai prima un push"`));
  await key("Escape");
  git(repo, "update-ref", "-d", "refs/remotes/origin/nuova");
  git(repo, "push", "-q", "-u", "origin", "nuova");
  git(mate, "push", "-q", "origin", "--delete", "nuova");
  await fromMenu("Fetch");
  await until(`say().startsWith("Fetch completato")`);
  await reset();
  await ctrlT();
  await until(`alertText().includes("Pull non riuscito")`);
  check("branch remoto collegato eliminato sul remoto", (await js(`alertText()`)).includes("Il branch remoto origin/nuova non esiste più"), await js(`alertText()`));
  git(repo, "checkout", "-q", "--detach");
  await until(`!!qs(".tab.on .branch.detached")`);
  check("REQ-237 HEAD staccato", (await menuItems())[0] === "PullCtrl+T [Non sei su un branch]");
  git(repo, "checkout", "-q", "main");

  // REQ-237: senza remoti.
  await js(`qs("#btn-project").click()`);
  await until(`!!qs("#projects .project")`);
  await js(`[...document.querySelectorAll("#projects .project")].find((b) => b.textContent.includes("Solo")).click()`);
  await until(`qs(".tab.on .name")?.textContent === "Solo" && qs(".tab.on .branch")?.textContent === "main"`);
  const aloneMenu = await menuItems();
  check("REQ-237 senza remoti «Pull» e «Fetch» disattivati", aloneMenu[0] === "PullCtrl+T [Il repository non ha remoti]" && aloneMenu[2] === "Fetch [Il repository non ha remoti]", aloneMenu.join("|"));
  await ctrlT();
  await until(`!!say()`);
  check("REQ-237 Ctrl+T senza remoti", (await js(`say()`)) === "Il repository non ha remoti");
  await js(`[...document.querySelectorAll(".tab")].find((t) => t.querySelector(".name").textContent === "Officina").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Officina" && qs(".tab.on .branch")?.textContent === "main"`);

  // REQ-192: il download in secondo piano non blocca un altro progetto.
  git(repo, "config", "remote.origin.uploadpack", "sleep 60; git-upload-pack");
  git(alone, "remote", "add", "origin", remote);
  git(alone, "config", "remote.origin.uploadpack", "sleep 60; git-upload-pack");
  await ctrlT();
  await until(`!qs("#gitop").hidden`);
  await js(`document.querySelector(".tab:not(.on)").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Solo" && qs(".tab.on .branch")?.textContent === "main"`);
  check("REQ-192 il pull continua nell'altra scheda", await js(`qs("#gitop").hidden && !!qs(".tab:not(.on) .spin")`));
  await fromMenu("Fetch");
  await until(`document.querySelectorAll(".tab .spin").length === 2`);
  await js(`qs("#gitop button").click()`);
  await until(`say() === "Fetch annullato"`);
  await js(`document.querySelector(".tab:not(.on)").click()`);
  await until(`qs(".tab.on .name")?.textContent === "Officina" && qs(".tab.on .branch")?.textContent === "main"`);
  check("REQ-192 annullare il fetch lascia attivo il pull", await js(`!qs("#gitop").hidden && qs("#gitop .text").textContent.startsWith("Pull")`));
  await js(`qs("#gitop button").click()`);
  await until(`say() === "Pull annullato"`);
  git(repo, "config", "--unset", "remote.origin.uploadpack");

  // REQ-196: testo digitato durante il pull, file eliminato e file rinominato con la scheda aperta.
  await js(`openPath("altro.txt")`);
  await until(`!!ftab("altro.txt")`);
  await js(`ftab("note.txt").click()`);
  await until(`qs(".ftab.on .name")?.textContent === "note.txt"`);
  git(mate, "rm", "-q", "altro.txt");
  git(mate, "mv", "lungo.txt", "rinominato.txt");
  theirs("note.txt", "dal collega\n");
  await ctrlT();
  await until(`qs("#gitop button").disabled`);
  await js(`view().dispatch({changes: {from: 0, insert: "mio testo "}})`);
  await until(`qs("#notice").textContent.includes("cambiato su disco") && qs("#gitop").hidden`);
  await until(`say().startsWith("Pull completato")`);
  await until(`!ftab("lungo.txt") && !ftab("altro.txt")`);
  check("REQ-196 restano sia il testo digitato sia la versione ricevuta", await js(`view().state.doc.toString().startsWith("mio testo ")`) && read(repo, "note.txt") === "dal collega\n");
  await js(`[...document.querySelectorAll("#notice button")].find((b) => b.textContent === "Ricarica dal disco").click()`);
  await until(`view().state.doc.toString() === "dal collega\\n"`);

  // Aspetto a 700x400 del riquadro con l'elenco dei file.
  theirs("uno.txt", "uno\nDUE DUE\ntre\n");
  write(repo, "uno.txt", "locale\n");
  await cdp("Emulation.setDeviceMetricsOverride", { width: 700, height: 400, deviceScaleFactor: 0, mobile: false });
  await reset();
  await ctrlT();
  await until(`alertText().includes("Pull non fatto")`);
  await shot("pull-700x400");
  check("a 700x400 il riquadro sta nella finestra", await js(`(() => { const r = qs("#alert").getBoundingClientRect(); return r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; })()`));
  await cdp("Emulation.clearDeviceMetricsOverride");
  git(repo, "checkout", "-q", "--", "uno.txt");
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));

  // REQ-247, REQ-201: mentre il pull aggiorna i file «Annulla» è disattivato e la chiusura aspetta la fine.
  write(join(repo, ".git", "hooks"), "post-merge", "#!/bin/sh\nsleep 4\n");
  await reset();
  await ctrlT();
  await until(`!!qs("#gitop button")?.disabled`);
  check("REQ-247 «Annulla» disattivato con il motivo", (await js(`qs("#gitop button").title`)) === "Il pull sta aggiornando i file: non si può più annullare");
  await shot("pull-aggiorna-file");
  await js(`qs("#win-close").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  check("REQ-201 «Attendi la fine del pull»", (await js(`qs("dialog.confirm .title").textContent`)) === "Attendi la fine del pull", await js(`qs("dialog.confirm .title").textContent`));
  const closing = closes(15000);
  check("REQ-201 la finestra si chiude da sola alla fine", await closing);
  check("REQ-201 il pull è finito", read(repo, "uno.txt") === "uno\nDUE DUE\ntre\n");
});

server.close();
for (let i = 0; i < 20; i++) {
  try { rmSync(base, { recursive: true, force: true }); break; } catch { await sleep(500); }
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
