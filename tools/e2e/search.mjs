// Prova dal vivo l'elenco dei risultati della ricerca, che disegna solo le righe visibili, e gli ambiti della ricerca
// su progetti finti (solo Windows).
// Uso: FANTINO_EXE=target/prova/release/fantino.exe node tools/e2e/search.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-ricerca-"));
const repo = join(base, "Negozio");
mkdirSync(repo);
writeFileSync(join(repo, "elenco.txt"), Array.from({ length: 700 }, (_, i) => `articolo numero ${i + 1}`).join("\n"));
writeFileSync(join(repo, "evidenza.cs"), `    int contatore = conta(Ordini.Count);\n\t😀 la CITTÀ trovata\n${"x".repeat(500)} LONTANO\n`);
let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await launchApp({ repo, out: base, data: join(base, "dati") }, async ({ js, until, cdp, text }) => {
  // La finestra di prova può non essere in primo piano: la pagina si comporta come se lo fosse.
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`document.getElementById("btn-search").click(); { const q = document.getElementById("q"); q.value = "articolo"; q.dispatchEvent(new Event("input")); }`);
  await until(`document.getElementById("info").textContent.includes("risultati")`);
  const rows = () => js(`document.querySelectorAll(".hit").length`);
  const selected = () => text(".hit.sel code");
  const press = (key, times = 1) => js(`for (let i = 0; i < ${times}; i++) document.getElementById("q").dispatchEvent(new KeyboardEvent("keydown", { key: "${key}", bubbles: true }))`);
  check("REQ-148 700 risultati, mostrati i primi 500", (await text("#info")).startsWith("700 risultati") && (await text("#info")).endsWith("mostrati i primi 500"), await text("#info"));
  check("nella pagina solo le righe visibili", (await rows()) < 60, String(await rows()));
  check("il primo risultato è selezionato", (await selected()) === "articolo numero 1", await selected());
  await press("ArrowDown", 120);
  await sleep(200);
  check("freccia giù scorre fino al risultato scelto", (await selected()) === "articolo numero 121", await selected());
  check("la riga scelta è visibile", await js(`(() => { const r = document.querySelector(".hit.sel").getBoundingClientRect(), l = document.getElementById("hits").getBoundingClientRect(); return r.top >= l.top - 1 && r.bottom <= l.bottom + 1; })()`));
  await js(`document.getElementById("hits").scrollTop = 1e6`);
  await sleep(200);
  check("in fondo c'è il risultato 500", (await js(`[...document.querySelectorAll(".hit code")].some((c) => c.textContent === "articolo numero 500")`)) && (await rows()) < 60);
  await press("ArrowDown", 600);
  check("la selezione si ferma all'ultimo mostrato", (await selected()) === "articolo numero 500", await selected());
  const p = await js(`(() => { const r = [...document.querySelectorAll(".hit")].find((h) => h.textContent.startsWith("articolo numero 495")).getBoundingClientRect(); return { x: r.left + 60, y: r.top + 12 }; })()`);
  for (const clickCount of [1, 2]) for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, ...p, button: "left", clickCount });
  await until(`document.querySelector(".ftab.on .name")?.textContent === "elenco.txt"`);
  await sleep(200);
  check("il doppio clic apre il file alla riga giusta", (await text("#editor .cm-activeLine")) === "articolo numero 495", await text("#editor .cm-activeLine"));
  await js(`document.getElementById("btn-search").click()`);
  check("REQ-143 senza soluzione il pulsante Progetto è disattivato", await js(`document.querySelector('[data-scope="project"]').disabled && !document.querySelector('[data-scope="folder"]').disabled`));
  await js(`document.querySelector("#q").dispatchEvent(new Event("input")); document.querySelector("#search").close()`);
  await sleep(400);
  check("REQ-154 la ricerca in attesa non riparte dopo la chiusura", (await rows()) === 0 && await js(`!document.querySelector("#preview .cm-editor")`));

  // REQ-145: la parte evidenziata è quella trovata, anche con espressioni regolari, maiuscole e parola intera.
  const marks = async (q, { regex = false, word = false, caseSensitive = false } = {}) => {
    await js(`(() => {
      if (!document.getElementById("search").open) document.getElementById("btn-search").click();
      for (const [id, on] of [["regex", ${regex}], ["word", ${word}], ["case", ${caseSensitive}]]) document.getElementById(id).checked = on;
      document.getElementById("info").textContent = "";
      const q = document.getElementById("q");
      q.value = ${JSON.stringify(q)};
      q.dispatchEvent(new Event("input"));
    })()`);
    await until(`document.getElementById("info").textContent.includes("risultati")`);
    return js(`[...document.querySelectorAll(".hit")].map((h) => (h.querySelector("mark")?.textContent ?? "") + "|" + h.querySelector("code").textContent.slice(0, 12)).join()`);
  };
  let m = await marks("\\bOrd\\w+", { regex: true });
  check("REQ-145 espressione regolare: evidenziata la parte trovata", m === "Ordini|int contator", m);
  m = await marks("conta", { word: true });
  check("REQ-145 parola intera: evidenziata la parola, non l'inizio di un'altra", m === "conta|int contator", m);
  m = await marks("città");
  check("REQ-145 senza maiuscole: evidenziato il testo com'è nel file, dopo un carattere doppio", m === "CITTÀ|😀 la CITTÀ ", m);
  m = await marks("Città", { caseSensitive: true });
  check("REQ-145 con le maiuscole il testo diverso non si trova", m === "", m);
  m = await marks("LONTANO");
  check("REQ-145 riga lunga: la parte trovata resta visibile", m === "LONTANO|…xxxxxxxxxxx", m);
  m = await marks("=\\s*\\w+\\(", { regex: true });
  check("REQ-145 espressione con spazi e simboli", m === "= conta(|int contator", m);
  await js(`for (const id of ["regex", "word", "case"]) document.getElementById(id).checked = false; document.getElementById("search").close()`);
});

// Ambiti, file fuori indice, nessun risultato e testo non salvato, su una soluzione finta.
const sln = join(base, "Mercato");
const files = {
  "Mercato.slnx": `<Solution><Project Path="App/App.csproj" /><Folder Name="/prove/"><Project Path="Test/Test.csproj" /></Folder></Solution>`,
  ".gitignore": "*.log\n",
  "App/App.csproj": "<Project />",
  "App/Pagine/Ordini.razor": "<h1>trova ordine</h1>\n",
  "App/Servizi/Ordini.cs": "class Ordini\n{\n    // trova ordine\n}\n",
  "App/bin/Debug/App.xml": "<x>trova ordine</x>\n",
  "App/obj/Vecchio.cs": "// trova ordine\n",
  "App/oggi.log": "trova ordine\n",
  "App/.nascosta/Segreto.cs": "// trova ordine\n",
  "Test/Test.csproj": "<Project />",
  "Test/OrdiniTest.cs": "// trova ordine\n",
  "docs/Note.md": "trova ordine\n",
  "../Fuori/Esterno.cs": "// trova ordine\n",
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(sln, p, ".."), { recursive: true });
  writeFileSync(join(sln, p), t);
}
writeFileSync(join(sln, "App/dati.bin"), Buffer.from("trova ordine\0\x01\x02"));
execFileSync("git", ["init", "-q"], { cwd: sln });
execFileSync("cmd", ["/C", "mklink", "/J", join(sln, "App", "collegamento"), join(base, "Fuori")]);
await launchApp({ repo: sln, out: process.env.FANTINO_SHOTS ?? base, data: join(base, "dati2") }, async ({ js, until, cdp, text, shot, key, type }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.scope = (s) => qs('[data-scope="' + s + '"]');
    window.paths = () => [...new Set([...document.querySelectorAll(".hit span")].map((s) => s.title))].sort().join();
    window.find = (t) => { const q = qs("#q"); qs("#info").textContent = ""; q.value = t; q.dispatchEvent(new Event("input")); };
    window.rerun = () => { qs("#info").textContent = ""; };
  `);
  const done = () => until(`qs("#info").textContent.includes("risultati") || qs("#info").textContent.includes("errore")`);
  await js(`qs("#btn-search").click(); find("trova ordine")`);
  await done();
  check("REQ-142 seconda riga con Soluzione, Progetto, Cartella e la casella a destra", (await js(`[...document.querySelectorAll(".scope button")].map((b) => b.textContent).join() + "|" + qs(".scope label").textContent`)) === "Soluzione,Progetto,Cartella|Includi file fuori indice"
    && (await js(`qs(".scope").getBoundingClientRect().top > qs("#q").getBoundingClientRect().bottom && qs(".scope label").getBoundingClientRect().right > qs("#scope-path").getBoundingClientRect().right`)));
  check("REQ-143 all'apertura l'ambito è Soluzione; senza elemento scelto Progetto e Cartella sono disattivati", await js(`scope("solution").classList.contains("on") && scope("project").disabled && scope("folder").disabled`));
  await until(`paths() === "App/Pagine/Ordini.razor,App/Servizi/Ordini.cs,Test/OrdiniTest.cs,docs/Note.md"`).catch(() => {});
  check("REQ-143 REQ-144 Soluzione cerca in tutto il progetto, senza i file fuori indice", (await js(`paths()`)) === "App/Pagine/Ordini.razor,App/Servizi/Ordini.cs,Test/OrdiniTest.cs,docs/Note.md", await js(`paths()`));
  check("REQ-144 la casella è spenta all'inizio", !(await js(`qs("#offindex").checked`)));
  await js(`rerun(); qs("#offindex").click()`);
  await done();
  await sleep(300);
  await shot("ricerca-fuori-indice");
  const all = await js(`paths()`);
  check("REQ-144 con la casella entrano bin, obj, ignorati e nascosti", ["App/bin/Debug/App.xml", "App/obj/Vecchio.cs", "App/oggi.log", "App/.nascosta/Segreto.cs"].every((p) => all.includes(p)), all);
  check("REQ-144 REQ-152 binari esclusi e nessun collegamento seguito fuori dal progetto", !all.includes("dati.bin") && !all.includes("Esterno.cs"), all);
  await js(`rerun(); qs("#offindex").click()`);
  await done();

  // REQ-149: nessun risultato, elenco e anteprima vuoti.
  check("c'è l'anteprima del primo risultato", await js(`!!qs("#preview .cm-editor")`));
  await js(`find("questo testo non c'è")`);
  await done();
  check("REQ-149 0 risultati, elenco e anteprima vuoti", (await text("#info")).startsWith("0 risultati in ") && (await js(`document.querySelectorAll(".hit").length + qs("#preview").children.length`)) === 0, await text("#info"));
  await key("Escape");

  // Elemento scelto nell'albero: Progetto e Cartella.
  await js(`qs("#btn-expand").click()`);
  await until(`!!qs('#tree .row[data-path="App/Pagine/Ordini.razor"]')`);
  await js(`qs('#tree .row[data-path="App/Pagine/Ordini.razor"]').click(); qs("#btn-search").click(); find("trova ordine")`);
  await done();
  check("REQ-143 riaperta, l'ambito torna Soluzione", await js(`scope("solution").classList.contains("on") && !scope("project").disabled && !scope("folder").disabled`));
  check("REQ-143 accanto ai pulsanti il percorso della cartella", (await text("#scope-path")) === "Mercato/App/Pagine", await text("#scope-path"));
  await js(`rerun(); scope("project").click()`);
  await done();
  await until(`paths() === "App/Pagine/Ordini.razor,App/Servizi/Ordini.cs"`).catch(() => {});
  check("REQ-143 Progetto cerca nel progetto .NET dell'elemento scelto", (await js(`paths()`)) === "App/Pagine/Ordini.razor,App/Servizi/Ordini.cs", await js(`paths()`));
  await js(`rerun(); scope("folder").click()`);
  await done();
  await until(`paths() === "App/Pagine/Ordini.razor"`).catch(() => {});
  await shot("ricerca-cartella");
  check("REQ-143 Cartella cerca nella cartella dell'elemento scelto", (await js(`paths()`)) === "App/Pagine/Ordini.razor" && (await js(`scope("folder").classList.contains("on")`)), await js(`paths()`));

  // REQ-147: Invio apre il file alla riga trovata e l'albero si apre sul file.
  await js(`rerun(); scope("solution").click(); find("// trova ordine")`);
  await done();
  await until(`[...document.querySelectorAll(".hit span")].some((s) => s.title === "App/Servizi/Ordini.cs")`);
  await js(`[...document.querySelectorAll(".hit")].find((h) => h.querySelector("span").title === "App/Servizi/Ordini.cs").click()`);
  await sleep(150);
  await key("Enter");
  await until(`qs(".ftab.on .name")?.textContent === "Ordini.cs"`);
  await sleep(300);
  check("REQ-147 Invio chiude la ricerca e apre il file alla riga trovata", !(await js(`qs("#search").open`)) && (await text("#editor .cm-activeLine")).trim() === "// trova ordine", await text("#editor .cm-activeLine"));
  check("REQ-147 l'albero si apre sul file", (await js(`qs("#tree .row.sel")?.dataset.path`)) === "App/Servizi/Ordini.cs");

  // REQ-153: il testo non salvato non compare nei risultati (salvataggio sospeso perché il file è cambiato su disco).
  await js(`qs("#editor .cm-content").focus()`);
  await key("Home", { ctrl: true });
  await type("// testo non salvato\n");
  writeFileSync(join(sln, "App/Servizi/Ordini.cs"), "class Ordini\n{\n    // trova ordine, cambiato su disco\n}\n");
  await until(`qs("#notice")?.textContent.includes("cambiato su disco")`);
  await js(`qs("#btn-search").click(); find("testo non salvato")`);
  await done();
  check("REQ-153 il testo non salvato non compare", (await text("#info")).startsWith("0 risultati"), await text("#info"));
  await js(`find("cambiato su disco")`);
  await done();
  check("REQ-153 si cerca il contenuto su disco", (await text("#info")).startsWith("1 risultati"), await text("#info"));
  await key("Escape");

  await js(`qs('#tree .row[data-path="App/Pagine/Ordini.razor"]').click()`);
  rmSync(join(sln, "App/Pagine/Ordini.razor"));
  await until(`!qs('#tree .row[data-path="App/Pagine/Ordini.razor"]')`);
  await sleep(100);
  await js(`qs("#btn-search").click()`);
  check("REQ-143 selezione eliminata, resta la scheda attiva", (await text("#scope-path")) === "Mercato/App/Servizi");
  await key("Escape");
  await js(`qs('[data-view="changes"]').click()`);
  await until(`!!qs('.change[title$="Test/OrdiniTest.cs"]')`);
  await js(`qs('.change[title$="Test/OrdiniTest.cs"]').click(); qs("#btn-search").click()`);
  check("REQ-143 file della vista Modifiche", (await text("#scope-path")) === "Mercato/Test");
  const click = async (x, y) => { for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 }); };
  const r = await js(`(() => { const r = qs("#search").getBoundingClientRect(); return { x: r.left + 40, y: r.bottom - 20, left: r.left }; })()`);
  await click(r.x, r.y);
  check("REQ-137 un clic dentro la ricerca non la chiude", await js(`qs("#search").open`));
  await click(r.left / 2, r.y);
  check("REQ-137 un clic fuori chiude la ricerca", !(await js(`qs("#search").open`)));
  await js(`qs("#btn-search").click(); qs("#case").click(); qs("#case").click()`);
  check("REQ-137 un clic da tastiera su una casella non la chiude", await js(`qs("#search").open`));
  await js(`qs("#btn-search").click()`);
  await js(`qs("#search-close").click()`);
  check("REQ-137 la × chiude la ricerca", !(await js(`qs("#search").open`)));
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
