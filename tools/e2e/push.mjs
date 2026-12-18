// Prova dal vivo di numeri sulla scheda, menu del branch e del menu «Git», push e richieste di password (REQ-202 -
// REQ-204, REQ-233, REQ-234, REQ-241 - REQ-248, REQ-302). Solo Windows, su repository finti con remoti locali «bare» e
// un server HTTP finto che chiede la password; la configurazione globale di Git è un file temporaneo.
// Uso: node tools/e2e/push.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-push-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
// Nessun gestore delle credenziali: le domande arrivano a Fantino.
writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const git = (dir, ...args) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" });
const remote = join(base, "remoto.git");
const repo = join(base, "Officina");
const mate = join(base, "Collega");
const alone = join(base, "Solo");
const commit = (dir, name, text = name) => {
  writeFileSync(join(dir, name), text + "\n");
  git(dir, "add", ".");
  git(dir, "commit", "-qm", `Aggiunto ${name}`);
};

git(base, "init", "-q", "--bare", remote);
git(base, "clone", "-q", remote, repo);
commit(repo, "uno.txt");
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
    window.tab = (n) => [...document.querySelectorAll(".tab")].find((t) => t.querySelector(".name").textContent === n);
    window.items = () => [...document.querySelectorAll("#menu button")].map((b) => b.textContent + (b.disabled ? " [" + (b.title || "disattivata") + "]" : ""));
    window.gitMenu = () => { qs("#btn-menu").click(); [...document.querySelectorAll("#menubar button")].find((b) => b.textContent === "Git").click(); };
    window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
  `);
  const pushKey = async () => {
    await js(`qs("#status").textContent = ""`);
    await key("K", { ctrl: true, shift: true });
  };
  const pushNow = async () => {
    await until(`!!qs("dialog.push[open]")`);
    await js(`qs("dialog.push .primary").click()`);
  };
  const reset = async () => {
    await js(`qs("#alert .x")?.click()`);
    await until(`qs("#gitop").hidden`);
  };

  // REQ-233: numeri sulla scheda.
  commit(repo, "due.txt");
  commit(repo, "tre.txt");
  await until(`tab("Officina").querySelector(".sync")?.textContent === "↑2"`);
  check("REQ-233 «↑2» con il suggerimento", (await js(`tab("Officina").querySelector(".sync").title`)) === "2 commit da inviare a origin/main");

  // REQ-234, REQ-302: menu del branch e menu «Git» con le sole azioni di questo blocco.
  await js(`tab("Officina").querySelector(".branch").click()`);
  await until(`!!qs("#branches:popover-open .branch")`);
  check("REQ-234 menu del branch sotto il nome", (await js(`[...document.querySelectorAll("#branches button:not(.branch)")].map((b) => b.textContent).join("|")`)) === "PullCtrl+T|Push...Ctrl+Shift+K|Fetch|Commit...Ctrl+K|Nuovo branch...", await js(`[...document.querySelectorAll("#branches button:not(.branch)")].map((b) => b.textContent).join("|")`));
  await shot("push-menu-branch");
  await key("Escape");
  await until(`!qs("#menu:popover-open")`);
  await js(`gitMenu()`);
  await until(`!!qs("#menu:popover-open button")`);
  check("REQ-302 menu «Git» dopo «Visualizza»", (await js(`[...document.querySelectorAll("#menubar button")].map((b) => b.textContent).join()`)) === "File,Modifica,Cerca,Visualizza,Vai,Git,Esegui,Progetti recenti,Aiuto" && (await js(`items().join("|")`)) === "PullCtrl+T|Push...Ctrl+Shift+K|Fetch|Commit...Ctrl+K|Nuovo branch...|Mostra cronologiaAlt+9");
  await key("Escape");
  await key("Escape");

  // REQ-241, REQ-245: finestra «Push» e invio.
  await pushKey();
  await until(`!!qs("dialog.push[open]")`);
  const rows = await js(`[...document.querySelectorAll("dialog.push .commit-row")].map((r) => r.querySelector(".subject").textContent).join("|")`);
  check("REQ-241 destinazione, commit da inviare e «Push» attivo", (await js(`qs("dialog.push .dest").textContent`)) === "main → origin/main" && rows === "Aggiunto tre.txt|Aggiunto due.txt" && await js(`document.activeElement === qs("dialog.push .primary") && qs("dialog.push .commit-row .hash").textContent.length >= 7 && qs("dialog.push .commit-row .author").textContent === "Anna Rossi"`), rows);
  await shot("push-finestra");
  await js(`qs("dialog.push .primary").click()`);
  await until(`say().startsWith("Push completato")`);
  check("REQ-245 esito e «↑» sparito", (await js(`say()`)) === "Push completato: 2 commit su origin/main" && git(remote, "log", "-1", "--format=%s", "main").trim() === "Aggiunto tre.txt");
  await until(`!tab("Officina").querySelector(".sync")`);
  await pushKey();
  await until(`!!say()`);
  check("REQ-243 niente da inviare", (await js(`say()`)) === "Niente da inviare: main è allineato a origin/main" && !(await js(`!!qs("dialog.push[open]")`)), await js(`say()`));

  // REQ-242: branch nuovo, che dopo il push ha il suo branch remoto.
  git(repo, "checkout", "-q", "-b", "nuova-funzione");
  commit(repo, "quattro.txt");
  await until(`tab("Officina").querySelector(".branch")?.textContent === "nuova-funzione"`);
  await pushKey();
  await until(`!!qs("dialog.push[open]")`);
  check("REQ-242 destinazione nuova", (await js(`qs("dialog.push .dest").textContent`)) === "nuova-funzione → origin/nuova-funzione (nuovo)", await js(`qs("dialog.push .dest").textContent`));
  await js(`qs("dialog.push .primary").click()`);
  await until(`say().startsWith("Push completato")`);
  check("REQ-242 il branch remoto diventa quello collegato", git(repo, "rev-parse", "--abbrev-ref", "@{u}").trim() === "origin/nuova-funzione");
  git(repo, "checkout", "-q", "main");

  // REQ-243, REQ-244: il remoto ha commit che il branch non ha.
  git(mate, "pull", "-q");
  commit(mate, "collega.txt");
  git(mate, "push", "-q");
  commit(repo, "cinque.txt");
  git(repo, "fetch", "-q");
  await until(`tab("Officina").querySelector(".sync")?.textContent === "↑1 ↓1"`);
  check("REQ-233 numeri in entrambi i versi", (await js(`tab("Officina").querySelector(".sync").title`)) === "1 commit da inviare a origin/main, 1 da ricevere");
  await pushKey();
  await until(`!!qs("dialog.push[open]")`);
  check("REQ-243 avviso nella finestra con «Pull»", (await js(`qs("dialog.push .warn .text").textContent`)) === "Il branch remoto ha 1 commit che non hai: il push sarà rifiutato. Fai prima un pull." && await js(`!qs("dialog.push .warn button").hidden`));
  await shot("push-indietro");
  await js(`qs("dialog.push .primary").click()`);
  await until(`alertText().includes("Push rifiutato")`);
  check("REQ-244 rifiutato perché il remoto ha commit nuovi, con «Pull»", (await js(`alertText()`)).includes("Il branch remoto ha commit che non hai. Fai prima un pull.") && (await js(`qs("#alert .primary")?.textContent`)) === "Pull", await js(`alertText()`));
  await shot("push-rifiutato");

  // REQ-244: rifiutato da un controllo del server.
  git(repo, "pull", "-q", "--no-rebase", "--no-edit");
  writeFileSync(join(remote, "hooks", "pre-receive"), "#!/bin/sh\necho 'main è protetto: serve una revisione' >&2\nexit 1\n");
  await reset();
  await pushKey();
  await pushNow();
  await until(`alertText().includes("Push rifiutato da origin")`);
  check("REQ-244 rifiutato dal server, motivo e «Dettagli»", (await js(`alertText()`)).includes("pre-receive hook declined") && await js(`!!qs("#alert .more")`), await js(`alertText()`));
  await js(`qs("#alert .more").click()`);
  await until(`!!qs("dialog.details[open]")`);
  check("REQ-244 il messaggio del server è nei dettagli", (await js(`qs("dialog.details textarea").value`)).includes("main è protetto"));
  await key("Escape");
  rmSync(join(remote, "hooks", "pre-receive"));

  // REQ-247: «Annulla» durante il push, con un controllo locale che non finisce.
  writeFileSync(join(repo, ".git", "hooks", "pre-push"), "#!/bin/sh\nsleep 60\n");
  await reset();
  await pushKey();
  await pushNow();
  await until(`!qs("#gitop").hidden`);
  check("REQ-192 «Push in corso...» con «Annulla»", (await js(`qs("#gitop .text").textContent`)).startsWith("Push in corso...") && await js(`!qs("#gitop button").hidden`));
  check("REQ-192 Commit disattivato durante il push", await js(`gitMenu(), items().includes("Commit...Ctrl+K [È in corso un'operazione Git]")`), await js(`items().join("|")`));
  await key("Escape");
  await key("Escape");
  const t = Date.now();
  await js(`qs("#gitop button").click()`);
  await until(`say() === "Push annullato"`);
  check("REQ-247 annullato subito, con il suggerimento del fetch", Date.now() - t < 5000 && (await js(`alertText()`)).includes("Controlla con un fetch se il remoto ha ricevuto i commit"), `${Date.now() - t} ms`);
  rmSync(join(repo, ".git", "hooks", "pre-push"));

  // REQ-248: remoto irraggiungibile.
  git(repo, "remote", "add", "lontano", "http://127.0.0.1:1/remoto.git");
  git(repo, "checkout", "-q", "-b", "isola");
  git(repo, "config", "branch.isola.remote", "lontano");
  git(repo, "config", "branch.isola.merge", "refs/heads/isola");
  await until(`tab("Officina").querySelector(".branch")?.textContent === "isola"`);
  await reset();
  await pushKey();
  await pushNow();
  await until(`alertText().includes("Push non riuscito")`);
  check("REQ-248 «Impossibile raggiungere lontano: ...»", (await js(`alertText()`)).includes("Impossibile raggiungere lontano: "), await js(`alertText()`));

  // REQ-202 - REQ-204: password chiesta dal server, annullata, sbagliata e giusta.
  git(repo, "remote", "add", "protetto", http);
  git(repo, "checkout", "-q", "-b", "chiuso");
  git(repo, "config", "branch.chiuso.remote", "protetto");
  git(repo, "config", "branch.chiuso.merge", "refs/heads/chiuso");
  commit(repo, "sei.txt");
  await until(`tab("Officina").querySelector(".branch")?.textContent === "chiuso"`);
  const ask = async () => {
    await reset();
    await pushKey();
    await pushNow();
    await until(`!!qs("#prompts .prompt")`);
  };
  await ask();
  check("REQ-202 domanda con progetto e testo di Git", (await js(`qs("#prompts .project").textContent`)) === "Officina" && (await js(`qs("#prompts .question").textContent`)).startsWith("Username for 'http://127.0.0.1:") && (await js(`qs("#prompts input").type`)) === "text");
  check("REQ-203 lo stato attivo è nella casella", await js(`document.activeElement === qs("#prompts input")`));
  await key("Escape");
  await until(`say() === "Push annullato"`);
  check("REQ-204 Esc vale «Annulla»: push annullato", await js(`!qs("#prompts .prompt")`));
  await ask();
  await type("anna");
  await key("Enter");
  await until(`qs("#prompts .question")?.textContent.startsWith("Password for")`);
  check("REQ-202 la password non si vede", (await js(`qs("#prompts input").type`)) === "password" && (await js(`qs("#prompts input").value`)) === "");
  await shot("push-password");
  await key("Enter");
  await until(`alertText().includes("Accesso negato")`);
  check("REQ-204 una risposta vuota viene inviata, senza annullare", await js(`say() !== "Push annullato"`));
  await ask();
  await type("anna");
  await key("Enter");
  await until(`qs("#prompts .question")?.textContent.startsWith("Password for")`);
  await type("sbagliata");
  await key("Enter");
  await until(`alertText().includes("Push non riuscito")`);
  check("REQ-204 password sbagliata: accesso negato", (await js(`alertText()`)).includes("Accesso negato da protetto: controlla le credenziali configurate in Git"), await js(`alertText()`));
  await ask();
  await type("anna");
  await key("Enter");
  await until(`qs("#prompts .question")?.textContent.startsWith("Password for")`);
  // REQ-203: si torna a lavorare e si risponde dopo.
  await js(`qs("#tree").focus()`);
  await sleep(300);
  await js(`qs("#prompts input").focus()`);
  await type("giusta");
  await js(`qs("#prompts .primary").click()`);
  await until(`say().startsWith("Push completato")`);
  check("REQ-204 password giusta: push fatto", git(remote, "log", "-1", "--format=%s", "chiuso").trim() === "Aggiunto sei.txt");

  // REQ-242, REQ-246: senza remoti e con HEAD staccato «Push...» è disattivato con il motivo.
  await js(`qs("#btn-project").click()`);
  await until(`!!qs("#projects .project")`);
  await js(`[...document.querySelectorAll("#projects .project")].find((b) => b.textContent.includes("Solo")).click()`);
  await until(`qs(".tab.on .name")?.textContent === "Solo"`);
  await until(`qs(".tab.on .branch")?.textContent === "main"`);
  await js(`gitMenu()`);
  await until(`!!qs("#menu:popover-open button")`);
  check("REQ-242 senza remoti", (await js(`items()[1]`)) === "Push...Ctrl+Shift+K [Il repository non ha remoti]", await js(`items()[1]`));
  await key("Escape");
  await key("Escape");
  await pushKey();
  await until(`!!say()`);
  check("REQ-242 Ctrl+Shift+K lo dice nella barra di stato", (await js(`say()`)) === "Il repository non ha remoti");
  git(alone, "checkout", "-q", "--detach");
  await until(`!!qs(".tab.on .branch.detached")`);
  await js(`gitMenu()`);
  await until(`!!qs("#menu:popover-open button")`);
  check("REQ-246 HEAD staccato", (await js(`items()[1]`)) === "Push...Ctrl+Shift+K [Non sei su un branch]", await js(`items()[1]`));
  await key("Escape");
  await key("Escape");

  // Aspetto a 700x400: finestra «Push» e domanda della password.
  await js(`tab("Officina").click()`);
  git(repo, "checkout", "-q", "main");
  commit(repo, "sette.txt");
  await until(`qs(".tab.on .name")?.textContent === "Officina" && qs(".tab.on .sync")?.textContent === "↑3"`);
  await cdp("Emulation.setDeviceMetricsOverride", { width: 700, height: 400, deviceScaleFactor: 0, mobile: false });
  await sleep(300);
  await pushKey();
  await until(`!!qs("dialog.push[open]")`);
  await shot("push-700x400");
  check("a 700x400 la finestra «Push» sta nella finestra", await js(`(() => { const r = qs("dialog.push").getBoundingClientRect(); return r.bottom <= innerHeight && r.right <= innerWidth && qs("dialog.push .primary").getBoundingClientRect().bottom <= innerHeight; })()`));
  await key("Escape");
  await cdp("Emulation.clearDeviceMetricsOverride");
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));

  // REQ-201: chiudendo durante il push si sceglie «Interrompi e chiudi».
  writeFileSync(join(repo, ".git", "hooks", "pre-push"), "#!/bin/sh\nsleep 60\n");
  await pushKey();
  await pushNow();
  await until(`!qs("#gitop").hidden`);
  await js(`qs("#win-close").click()`);
  await until(`!!qs("dialog.confirm[open]")`);
  check("REQ-201 «È in corso il push nel progetto Officina»", (await js(`qs("dialog.confirm .title").textContent`)) === "È in corso il push nel progetto Officina" && (await js(`qs("dialog.confirm .primary").textContent`)) === "Interrompi e chiudi");
  const closing = closes(15000);
  await js(`qs("dialog.confirm .primary").click()`);
  check("REQ-201 il push si interrompe e la finestra si chiude", await closing);
  check("REQ-244 il push interrotto non ha cambiato il remoto", git(remote, "log", "-1", "--format=%s", "main").trim() !== "Aggiunto sette.txt");
});

server.close();

// Solo il riferimento nella cartella comune cambia, senza scritture nel worktree aperto.
const work = join(base, "Secondario");
git(repo, "worktree", "add", "-q", "-b", "secondario", work, "origin/main");
git(work, "branch", "--set-upstream-to=origin/main");
await launchApp({ repo: work, out, recent: [work], data: join(base, "dati-worktree") }, async ({ until }) => {
  await until('document.querySelector(".tab.on .branch")?.textContent === "secondario"');
  git(repo, "update-ref", "refs/remotes/origin/main", "refs/heads/main");
  await until('document.querySelector(".tab.on .sync")?.textContent === "↓3"');
  check("REQ-233 il worktree segue i riferimenti condivisi", true);
});
for (let i = 0; i < 20; i++) {
  try { rmSync(base, { recursive: true, force: true }); break; } catch { await sleep(500); }
}
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
