// Prova dal vivo il blame su un progetto finto creato in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/blame.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exe, launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-blame-"));
const repo = join(base, "Officina");
const plain = join(base, "Bozze");
const FILE = "src/Perché ordini.cs";
const crlf = (lines) => lines.join("\r\n") + "\r\n";
const lines = Array.from({ length: 30 }, (_, i) => `    // riga ${i + 1}`);
/** Commit con autore e data scelti, come fatto da un'altra persona. */
function commit(who, date, message, ...more) {
  const env = { ...process.env, GIT_AUTHOR_DATE: date, GIT_COMMITTER_DATE: date };
  execFileSync("git", ["-C", repo, "-c", `user.name=${who}`, "-c", "user.email=prova@example.invalid", "commit", "-q", "-m", message, ...more], { env });
}
const git = (...a) => execFileSync("git", ["-C", repo, ...a]);
const write = (p, t) => {
  mkdirSync(join(repo, p, ".."), { recursive: true });
  writeFileSync(join(repo, p), t);
};

mkdirSync(repo);
git("init", "-q");
git("config", "core.autocrlf", "false");
write(FILE, crlf(["class Ordini", "{", ...lines, "}"]));
write("src/Vecchio.cs", "class Vecchio\n{\n}\n");
write("note.txt", "appunti\n");
write("grande.cs", Array.from({ length: 5000 }, (_, i) => `// riga ${i + 1}`).join("\n") + "\n");
write(".gitignore", "*.log\n");
git("add", "-A");
commit("Anna Rossi", "2023-01-10T09:30:00", "Prima stesura\n\nDettagli del primo commit.");
lines[1] = "    int totale;";
lines[2] = "    int conta;";
write(FILE, crlf(["class Ordini", "{", ...lines, "}"]));
git("add", "-A");
commit("Bruno Verdi", "2024-06-01T15:00:00", "Rinominato il contatore");
write(FILE, crlf(["class Ordini", "{", ...lines, "    int finale;", "}"]));
git("add", "-A");
commit("Carla Neri", "2025-11-20T11:45:00", "Aggiunti i totali");
git("mv", "src/Vecchio.cs", "src/Rinominato.cs");
write("nuovo.cs", "class Nuovo {}\n");
write("debug.log", "traccia\n");
mkdirSync(plain);
writeFileSync(join(plain, "testo.txt"), "senza git\n");

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await launchApp({ repo, out: process.env.FANTINO_SHOTS ?? base, data: join(base, "dati"), recent: [repo, plain] }, async ({ js, until, key, type, cdp, shot, text, click, ram }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.t = {
      async expand() {
        for (let i = 0; i < 20; i++) {
          const r = [...document.querySelectorAll("#tree .row")].find((r) => !r.dataset.path && r.querySelector("i.closed"));
          if (!r) return;
          r.click();
          await new Promise((ok) => setTimeout(ok, 30));
        }
      },
      async open(p) {
        const row = () => document.querySelector("#tree .row[data-path='" + p + "']");
        for (let i = 0; i < 100 && !row(); i++) {
          await t.expand();
          await new Promise((ok) => setTimeout(ok, 30));
        }
        row().dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      },
      /** Annotazione accanto alla riga \`n\` visibile dell'editor, o "" se non c'è. */
      ann(n) {
        const line = document.querySelectorAll("#editor .cm-line")[n - 1];
        const y = line.getBoundingClientRect().top;
        const g = [...document.querySelectorAll("#editor .cm-blame .cm-gutterElement")].find((e) => e.style.visibility !== "hidden" && e.textContent && Math.abs(e.getBoundingClientRect().top - y) < 2);
        return g ? g.textContent : "";
      },
      cls(n) {
        const line = document.querySelectorAll("#editor .cm-line")[n - 1];
        const y = line.getBoundingClientRect().top;
        return [...document.querySelectorAll("#editor .cm-blame .cm-gutterElement")].find((e) => e.textContent && Math.abs(e.getBoundingClientRect().top - y) < 2)?.className ?? "";
      },
      /** Evento del mouse sul margine del blame all'altezza della riga \`n\`. */
      blameEvent(type, n) {
        const line = document.querySelectorAll("#editor .cm-line")[n - 1].getBoundingClientRect();
        const g = document.querySelector("#editor .cm-blame").getBoundingClientRect();
        const target = document.elementFromPoint(g.left + 20, line.top + line.height / 2);
        target.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, clientX: g.left + 20, clientY: line.top + line.height / 2 }));
      },
      /** Menu del clic destro sui numeri di riga. */
      menu() {
        const n = document.querySelectorAll("#editor .cm-lineNumbers .cm-gutterElement")[2];
        const r = n.getBoundingClientRect();
        n.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));
        return [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.textContent + (b.disabled ? "-" : "+")).join("|");
      },
      pick(label) {
        [...document.querySelectorAll("#menu:popover-open button")].find((b) => b.textContent.startsWith(label)).click();
      },
    };`);
  const active = (name) => `document.querySelector(".ftab.on .name")?.textContent === ${JSON.stringify(name)}`;
  const menu = () => js(`t.menu()`);
  const visible = () => js(`!!document.querySelector("#editor .cm-blame")`);

  await js(`t.open(${JSON.stringify(FILE)})`);
  await until(active("Perché ordini.cs"));
  await until(`document.querySelectorAll("#editor .cm-lineNumbers .cm-gutterElement").length > 3`);
  await sleep(300);
  // REQ-13
  check("REQ-13 clic destro sui numeri di riga: «Mostra blame»", (await menu()) === "Mostra blame+", await menu());
  await js(`t.pick("Mostra blame")`);
  await until(`!!document.querySelector("#editor .cm-blame") && /\\d/.test(t.ann(1))`);
  // REQ-130
  check("REQ-130 colonna a sinistra dei numeri di riga", await js(`document.querySelector("#editor .cm-blame").getBoundingClientRect().right <= document.querySelector("#editor .cm-lineNumbers").getBoundingClientRect().left + 1`));
  check("REQ-130 data e autore della prima riga", (await js(`t.ann(1)`)) === "10/01/2023 Anna Rossi", await js(`t.ann(1)`));
  check("REQ-130 riga cambiata in un commit successivo", (await js(`t.ann(4)`)) === "01/06/2024 Bruno Verdi", await js(`t.ann(4)`));
  check("REQ-130 file con CRLF e nome con spazi e accenti: tutte le righe annotate", (await js(`t.ann(33)`)) === "20/11/2025 Carla Neri", await js(`t.ann(33)`));
  const classes = await js(`[t.cls(1), t.cls(4), t.cls(33)].map((c) => /cm-blame-age\\d/.exec(c)?.[0]).join("|")`);
  check("REQ-130 sfondo più intenso per i commit recenti, con gradazioni intermedie", classes === "cm-blame-age0|cm-blame-age2|cm-blame-age4", classes);
  const colors = await js(`[1, 4, 33].map((n) => { const line = document.querySelectorAll("#editor .cm-line")[n - 1].getBoundingClientRect(); const g = [...document.querySelectorAll("#editor .cm-blame .cm-gutterElement")].find((e) => e.textContent && Math.abs(e.getBoundingClientRect().top - line.top) < 2); return getComputedStyle(g).backgroundColor; }).join("|")`);
  check("REQ-130 i tre commit hanno sfondi diversi", new Set(colors.split("|")).size === 3, colors);
  await shot("blame");

  // REQ-131
  await js(`t.blameEvent("mousemove", 1)`);
  await sleep(50);
  const tip = await js(`document.getElementById("blametip")?.hidden ? "" : document.getElementById("blametip").innerText`);
  check("REQ-131 riquadro con codice, autore, data e ora e messaggio completo", /^[0-9a-f]{8} {2}Anna Rossi\n10\/01\/2023 09:30\nPrima stesura\n\nDettagli del primo commit\.$/.test(tip), JSON.stringify(tip));
  await shot("blame-riquadro");
  await js(`t.blameEvent("mouseleave", 1)`);
  check("il riquadro sparisce lasciando la colonna", await js(`document.getElementById("blametip").hidden`));

  // REQ-132
  await js(`t.blameEvent("click", 4)`);
  await until(`!!document.querySelector("dialog.commit[open] .change")`);
  check("REQ-132 elenco dei file cambiati nel commit", (await js(`[...document.querySelectorAll("dialog.commit .change .name")].map((e) => e.textContent).join("|")`)) === "Perché ordini.cs", await js(`[...document.querySelectorAll("dialog.commit .change .name")].map((e) => e.textContent).join("|")`));
  check("REQ-132 stesso aspetto della vista Modifiche", await js(`(() => { const r = document.querySelector("dialog.commit .change"); return r.classList.contains("modified") && r.querySelector(".plus")?.textContent === "+2" && r.querySelector(".minus")?.textContent === "-2"; })()`));
  await js(`document.querySelector("dialog.commit .change").click()`);
  await until(`!!document.querySelector("dialog.commit .diff .cm-deletedChunk")`);
  check("REQ-132 confronto con la versione precedente al commit", await js(`document.querySelector("dialog.commit .diff").textContent.includes("int totale;") && !!document.querySelector("dialog.commit .diff .cm-changedLine")`));
  await shot("blame-commit");
  await key("Escape");
  await until(`!document.querySelector("dialog.commit")`);
  // Primo commit: nessun genitore, tutti i file nuovi.
  await js(`t.blameEvent("click", 1)`);
  await until(`document.querySelectorAll("dialog.commit[open] .change").length === 5`);
  check("REQ-132 primo commit: tutti i file risultano nuovi", await js(`[...document.querySelectorAll("dialog.commit .change")].every((r) => r.classList.contains("added"))`));
  await key("Escape");
  await until(`!document.querySelector("dialog.commit")`);

  // REQ-133: le annotazioni seguono le righe mentre si scrive
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("x");
  await until(`t.ann(1) === ""`);
  await key("z", { ctrl: true });
  await until(`t.ann(1).startsWith("10/01/2023 ")`);
  check("REQ-133 annullando torna l'autore della riga", true);
  // In due passi, come a mano: prima il testo all'inizio della riga, poi l'a capo.
  await type("// nuova riga");
  await key("Enter");
  await sleep(50);
  check("REQ-133 la riga scritta ha l'annotazione vuota", (await js(`t.ann(1)`)) === "", await js(`t.ann(1)`));
  check("REQ-133 le altre restano attaccate alle loro righe", (await js(`t.ann(2)`)) === "10/01/2023 Anna Rossi" && (await js(`t.ann(5)`)) === "01/06/2024 Bruno Verdi", `${await js(`t.ann(2)`)} / ${await js(`t.ann(5)`)}`);
  await js(`t.blameEvent("mousemove", 1)`);
  check("REQ-133 suggerimento «Modifica non ancora committata»", (await js(`document.getElementById("blametip").innerText`)) === "Modifica non ancora committata");
  await js(`t.blameEvent("mouseleave", 1)`);
  // Dopo il salvataggio automatico la colonna si aggiorna da sola e la riga resta non committata.
  await sleep(3500);
  check("REQ-136 dopo il salvataggio la riga nuova resta non committata", (await js(`t.ann(1)`)) === "" && (await js(`t.ann(2)`)) === "10/01/2023 Anna Rossi");

  // REQ-136: blame per scheda
  await js(`t.open("note.txt")`);
  await until(active("note.txt"));
  check("REQ-136 le altre schede non mostrano la colonna", !(await visible()));
  await js(`[...document.querySelectorAll(".ftab")].find((e) => e.textContent.includes("Perché ordini.cs")).click()`);
  await until(active("Perché ordini.cs"));
  await until(`t.ann(2) === "10/01/2023 Anna Rossi"`).catch(() => {});
  check("REQ-136 tornando sulla scheda la colonna c'è ancora", (await visible()) && (await js(`t.ann(2)`)) === "10/01/2023 Anna Rossi", await js(`t.ann(2)`));
  check("REQ-13 il menu ora dice «Nascondi blame»", (await menu()) === "Nascondi blame+", await menu());
  await key("Escape");
  // Commit fatto fuori da Fantino: la colonna si aggiorna.
  git("add", "--", FILE);
  commit("Dario Blu", "2026-02-03T08:00:00", "Commit fatto altrove");
  await until(`t.ann(1) === "03/02/2026 Dario Blu"`);
  check("REQ-136 dopo un commit la colonna si aggiorna da sola", true);
  // Cambio di progetto e ritorno: la colonna c'è ancora.
  await js(`t.blameEvent("click", 1)`);
  await until(`!!document.querySelector("dialog.commit[open] .change")`);
  const data = join(base, "dati");
  execFileSync(exe(), [plain], { timeout: 5000, windowsHide: true,
    env: { FANTINO_UPDATES_URL: "http://127.0.0.1:9/", ...process.env, FANTINO_DATA: data, WEBVIEW2_USER_DATA_FOLDER: join(data, "webview") } });
  await until(`document.querySelector(".tab.on .name")?.textContent === "Bozze"`);
  check("REQ-39 la finestra del commit si chiude al cambio di progetto", await js(`!document.querySelector("dialog.commit[open]")`));
  check("REQ-136 nell'altro progetto la colonna non c'è", !(await visible()));
  await js(`document.getElementById("btn-project").click()`);
  await sleep(300);
  await js(`[...document.querySelectorAll("#projects button")].find((b) => b.textContent.includes("Officina")).click()`);
  await until(`document.querySelector(".tab.on .name")?.textContent === "Officina"`);
  await until(active("Perché ordini.cs"));
  await until(`t.ann(1) === "03/02/2026 Dario Blu"`).catch(() => {});
  check("REQ-136 cambiando progetto e tornando la colonna c'è ancora", (await visible()) && (await js(`t.ann(1)`)) === "03/02/2026 Dario Blu", await js(`t.ann(1)`));
  // Cambio di branch: stesso contenuto, altro autore; il file su disco non cambia.
  const env = { ...process.env, GIT_AUTHOR_NAME: "Fabio Viola", GIT_AUTHOR_EMAIL: "prova@example.invalid", GIT_AUTHOR_DATE: "2026-03-04T09:00:00", GIT_COMMITTER_NAME: "Fabio Viola", GIT_COMMITTER_EMAIL: "prova@example.invalid", GIT_COMMITTER_DATE: "2026-03-04T09:00:00" };
  const other = execFileSync("git", ["-C", repo, "commit-tree", "HEAD^{tree}", "-p", "HEAD~1", "-m", "Stessa modifica su un altro branch"], { env, encoding: "utf8" }).trim();
  git("branch", "rifatta", other);
  git("switch", "-q", "rifatta");
  await until(`t.ann(1) === "04/03/2026 Fabio Viola"`).catch(() => {});
  check("REQ-136 dopo un cambio di branch la colonna si aggiorna da sola", (await js(`t.ann(1)`)) === "04/03/2026 Fabio Viola", await js(`t.ann(1)`));
  // Chiudendo la scheda il blame si dimentica.
  await key("F4", { ctrl: true });
  await until(`!document.querySelector(".ftab.on .name") || document.querySelector(".ftab.on .name").textContent !== "Perché ordini.cs"`);
  await js(`t.open(${JSON.stringify(FILE)})`);
  await until(active("Perché ordini.cs"));
  await sleep(200);
  check("REQ-136 chiusa e riaperta la scheda, il blame non c'è più", !(await visible()));

  // Un errore in ritardo non deve togliere il blame della scheda lasciata.
  await js(`(() => {
    const original = window.fetch;
    window.fetch = (url, init) => {
      if (!String(url).endsWith("/blame_file")) return original(url, init);
      window.fetch = original;
      return new Promise(resolve => { window.failLate = () => resolve(new Response('"risposta tardiva"', {
        headers: { "Tauri-Response": "error", "Content-Type": "application/json" }
      })); });
    };
    t.menu(); t.pick("Mostra blame");
  })()`);
  await until(`!!window.failLate`);
  await js(`t.open("note.txt")`);
  await until(active("note.txt"));
  await js(`window.failLate()`);
  await sleep(150);
  check("REQ-136 errore tardivo ignorato", !(await text("#status")).includes("risposta tardiva"));
  await js(`t.open(${JSON.stringify(FILE)})`);
  await until(`t.ann(1).startsWith("04/03/2026 ")`);
  check("REQ-136 tornando si ripete il blame interrotto", true);

  // REQ-134
  const disabled = async (path, name) => {
    await js(`t.open(${JSON.stringify(path)})`);
    await until(active(name));
    await sleep(500);
    return menu();
  };
  check("REQ-134 file nuovo", (await disabled("nuovo.cs", "nuovo.cs")) === "Mostra blame (file non in Git)-", await menu());
  await key("Escape");
  await js(`document.getElementById("btn-all").click()`);
  await until(`!!document.querySelector("#tree .row[data-path='debug.log']")`);
  check("REQ-134 file ignorato", (await disabled("debug.log", "debug.log")) === "Mostra blame (file non in Git)-", await menu());
  await key("Escape");
  await js(`document.getElementById("btn-all").click()`);
  check("file rinominato e non ancora committato: il blame segue il vecchio nome", (await disabled("src/Rinominato.cs", "Rinominato.cs")) === "Mostra blame+", await menu());
  await js(`t.pick("Mostra blame")`);
  await until(`t.ann(1) === "10/01/2023 Anna Rossi"`);
  check("file rinominato: righe annotate", true);

  // REQ-135: file lungo, «Caricamento...», si scrive intanto; solo le righe visibili sono disegnate.
  await js(`t.open("grande.cs")`);
  await until(active("grande.cs"));
  await sleep(300);
  await js(`window.__loading = false; new MutationObserver(() => { if (document.querySelector("#editor .cm-blame-wait")?.textContent === "Caricamento...") window.__loading = true; }).observe(document.getElementById("editor"), { childList: true, subtree: true })`);
  await menu();
  await js(`t.pick("Mostra blame")`);
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await type("x");
  check("REQ-135 durante la preparazione il file si modifica", (await js(`document.querySelector("#editor .cm-line").textContent`)).startsWith("x"));
  await until(`t.ann(2) === "10/01/2023 Anna Rossi"`);
  check("REQ-135 la colonna ha mostrato «Caricamento...»", await js(`window.__loading`));
  check("solo le righe visibili hanno l'annotazione nella pagina", (await js(`document.querySelectorAll("#editor .cm-blame .cm-gutterElement").length`)) < 200, String(await js(`document.querySelectorAll("#editor .cm-blame .cm-gutterElement").length`)));
  await key("z", { ctrl: true });
  // Blame che non riesce: la colonna sparisce e la barra di stato dice il motivo.
  await js(`(() => {
    const original = window.fetch;
    window.fetch = (url, init) => String(url).endsWith("/blame_file")
      ? Promise.resolve(new Response('"git si è fermato"', { headers: { "Tauri-Response": "error", "Content-Type": "application/json" } }))
      : original(url, init);
  })()`);
  commit("Elena Gialli", "2026-03-01T10:00:00", "Commit vuoto", "--allow-empty");
  await until(`!document.querySelector("#editor .cm-blame")`).catch(() => {});
  check("REQ-135 se il blame non riesce la colonna sparisce", !(await visible()));
  check("REQ-135 la barra di stato dice il motivo", (await text("#status")) === "Blame non riuscito: git si è fermato", await text("#status"));

  // REQ-136: nel confronto non c'è il blame.
  await js(`document.querySelector("[data-view=changes]").click()`);
  await until(`!!document.querySelector(".change")`);
  await js(`[...document.querySelectorAll(".change")].find((r) => r.textContent.includes("nuovo.cs")).click()`);
  await until(`document.querySelector(".ftab.on .name")?.textContent.includes("(modifiche)") && !!document.querySelector("#editor .cm-merge-b")`);
  check("REQ-136 nel confronto il clic destro sui numeri di riga non offre il blame", (await menu()) === "", await menu());
  console.log("     memoria:", await ram());
});

// REQ-134: progetto non sotto Git.
await launchApp({ repo: plain, out: base, data: join(base, "dati2") }, async ({ js, until, cdp }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`document.querySelector("#tree .row[data-path='testo.txt']").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`document.querySelector(".ftab.on .name")?.textContent === "testo.txt"`);
  await sleep(500);
  const items = await js(`(() => { const n = document.querySelectorAll("#editor .cm-lineNumbers .cm-gutterElement")[1]; const r = n.getBoundingClientRect(); n.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 })); return [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.textContent + (b.disabled ? "-" : "+")).join("|"); })()`);
  check("REQ-134 progetto non sotto Git", items === "Mostra blame (progetto non sotto Git)-", items);
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
