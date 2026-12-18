// Prova dal vivo di creazione, rinomina, spostamento ed eliminazione dall'albero (REQ-273 - REQ-296). Solo Windows, su
// un repository finto; la configurazione globale di Git è un file temporaneo. Due file di prova finiscono nel Cestino
// vero.
// Uso: node tools/e2e/tree.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-albero-"));
const out = process.env.FANTINO_SHOTS ?? base;
const global = join(base, "globale.gitconfig");
writeFileSync(global, "[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n");
Object.assign(process.env, { GIT_CONFIG_GLOBAL: global, GIT_CONFIG_NOSYSTEM: "1" });
const repo = join(base, "Officina");
const git = (...args) => execFileSync("git", ["-C", repo, ...args], { encoding: "utf8" });
const write = (name, text) => { mkdirSync(dirname(join(repo, name)), { recursive: true }); writeFileSync(join(repo, name), text); };
const read = (name) => readFileSync(join(repo, name), "utf8");
const has = (name) => existsSync(join(repo, name)) && readdirSync(dirname(join(repo, name))).includes(name.split("/").pop());

const GUID = "{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}";
write("Officina.sln", ["", "Microsoft Visual Studio Solution File, Format Version 12.00",
  ...["App", "Vecchio"].flatMap((p, i) => [`Project("${GUID}") = "${p}", "${p}\\${p}.csproj", "{0000000${i}-0000-0000-0000-000000000000}"`, "EndProject"]), "Global", "EndGlobal", ""].join("\r\n"));
write("App/App.csproj", '<Project Sdk="Microsoft.NET.Sdk">\n  <ItemGroup>\n    <None Update="dati.json" CopyToOutputDirectory="Always" />\n  </ItemGroup>\n</Project>\n');
for (const f of ["Ordini.razor", "Ordini.razor.cs", "Ordini.razor.css"]) write(`App/${f}`, `// ${f}\n`);
write("App/Servizi/Cassa.cs", Array.from({ length: 120 }, (_, i) => `// riga ${i + 1}`).join("\n") + "\n");
write("App/Servizi/Banco/Banco.cs", "// banco\n");
write("App/dati.json", "{}\n");
write("App/note.txt", "note\n");
write("Vecchio/Vecchio.csproj", ['<Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003">', "  <ItemGroup>", '    <Compile Include="Scheda.cs" />',
  '    <Compile Include="Scheda.Designer.cs">', "      <DependentUpon>Scheda.cs</DependentUpon>", "    </Compile>", "  </ItemGroup>", "  <ItemGroup>",
  '    <EmbeddedResource Include="Scheda.resx">', "      <DependentUpon>Scheda.cs</DependentUpon>", "    </EmbeddedResource>", "  </ItemGroup>", "</Project>", ""].join("\r\n"));
for (const f of ["Scheda.cs", "Scheda.Designer.cs", "Scheda.resx"]) write(`Vecchio/${f}`, `<!-- ${f} -->\n`);
write(".gitignore", "*.tmp\n");
execFileSync("git", ["init", "-q", repo]);
git("add", ".");
git("commit", "-qm", "base");

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const HELPERS = `
  window.qs = (s) => document.querySelector(s);
  window.say = () => qs("#status").textContent;
  window.alertText = () => qs("#alert").hidden ? "" : [...document.querySelectorAll("#alert .title, #alert .text, #alert .item")].map((e) => e.textContent).join("|");
  window.row = (n) => [...document.querySelectorAll("#tree .rows > .row")].find((r) => r.querySelector(".label").textContent === n);
  window.shape = (n) => { const i = row(n).querySelector(".ic"); return i.dataset.shape + " " + i.className.split(" ").pop(); };
  window.sel = () => qs("#tree .row.sel .label")?.textContent ?? "";
  window.names = () => [...document.querySelectorAll("#tree .row .label")].map((e) => e.textContent).join("|");
  window.dialog = () => qs("dialog.entry[open]");
  window.part = (s) => [...dialog().querySelectorAll(s)].map((t) => t.textContent).join("|");
  window.field = () => dialog().querySelector("label:not(.go) input");
  window.ok = () => dialog().querySelector(".primary");
  window.button = (t) => [...document.querySelectorAll("dialog[open] button")].find((b) => b.textContent === t);
  window.menu = () => [...document.querySelectorAll("#menu:popover-open button")].map((b) => b.firstChild.textContent + (b.lastChild.textContent ? " " + b.lastChild.textContent : ""));
  window.tabs = () => [...document.querySelectorAll("#filetabs .ftab")].map((t) => t.textContent.replace("×", "").trim()).join("|");
  window.file = () => [...document.querySelectorAll("#file span")].map((s) => s.textContent).join("/");
  window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
`;

await launchApp({ repo: join(repo, "Officina.sln"), out, recent: [], data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await until(`!!row("App")`);
  const toggle = (n) => js(`row(${JSON.stringify(n)}).querySelector("i").click()`);
  const context = async (n) => {
    await js(`(() => { const r = row(${JSON.stringify(n)}); const b = r.getBoundingClientRect(); r.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: b.left + 60, clientY: b.top + 5 })); })()`);
    await until(`menu().length > 0`);
  };
  const choose = async (n, label) => {
    await context(n);
    await js(`[...document.querySelectorAll("#menu button")].find((b) => b.firstChild.textContent === ${JSON.stringify(label)}).click()`);
    await until(`!!dialog()`);
  };
  /** Riga attiva con il mouse, stato attivo nell'albero. */
  const pick = (n) => js(`(() => { row(${JSON.stringify(n)}).querySelector(".label").click(); qs("#tree").focus(); })()`);
  const fill = async (text) => {
    await js(`(() => { field().value = ""; field().focus(); })()`);
    if (text) await type(text);
    else await js(`field().dispatchEvent(new Event("input", { bubbles: true }))`);
    await sleep(60);
  };
  const state = () => js(`({ error: part(".error"), off: ok().disabled })`);
  const error = async (text) => { await fill(text); return state(); };
  const confirm = async () => {
    await key("Enter");
    await until(`!dialog()`);
  };
  const cancel = async () => { await key("Escape"); await until(`!dialog()`); };
  const changes = () => git("status", "--porcelain").trimEnd().split("\n").sort().join("|");

  // Menu: REQ-273.
  await context("App");
  check("REQ-273 menu di un progetto .NET", (await js(`menu().slice(0, 3).join("|")`)) === "Nuovo file...|Nuova cartella...|Apri file di progetto", await js(`menu().join("|")`));
  await key("Escape");
  await toggle("App");
  await until(`!!row("Ordini.razor")`);
  await toggle("Vecchio");
  await until(`!!row("Scheda.cs")`);
  check("REQ-188 icone di componente e form, con il colore del linguaggio", (await js(`shape("Ordini.razor") + "|" + shape("Scheda.cs")`)) === "component purple|form green", await js(`shape("Ordini.razor") + "|" + shape("Scheda.cs")`));
  await shot("albero-icone");
  await toggle("Vecchio");
  await until(`!row("Scheda.cs")`);
  await toggle("Servizi");
  await until(`!!row("Banco")`);
  await toggle("Banco");
  await until(`!!row("Banco.cs")`);
  await toggle("App");
  await until(`!row("Servizi")`);
  await toggle("App");
  await until(`!!row("Servizi")`);
  await sleep(200);
  check("REQ-44 chiudendo una cartella si chiude anche ciò che contiene", !(await js(`!!row("Cassa.cs") || !!row("Banco")`)));
  await context("note.txt");
  check("REQ-273 menu di un file", (await js(`menu().join("|")`)) === "Rinomina... Maiusc+F6|Sposta... F6|Elimina Canc|Mostra cronologia|Copia percorso|Mostra nella cartella", await js(`menu().join("|")`));
  await shot("albero-menu");
  await key("Escape");
  await js(`(() => { row("Officina").querySelector(".label").click(); })()`);
  await until(`!row("App")`);
  await js(`(() => { row("Officina").querySelector(".label").click(); qs("#tree").focus(); })()`);
  await until(`!!row("App")`);
  check("REQ-44 riaprendo la radice i progetti che conteneva sono chiusi", !(await js(`!!row("note.txt")`)));
  await toggle("App");
  await until(`!!row("note.txt")`);
  for (const [k, m] of [["F6", {}], ["F6", { shift: true }], ["Delete", {}]]) await key(k, m);
  await sleep(150);
  check("REQ-273 sulla radice le scorciatoie non hanno effetto", !(await js(`!!dialog()`)));

  // Nuovo file: REQ-274 - REQ-278, REQ-291.
  for (const name of ["note.txt", "Officina"]) {
    await pick(name);
    await key("Insert", { alt: true });
    await sleep(150);
    check(`REQ-273 Alt+Ins su ${name} non ha effetto`, !(await js(`!!qs("#menu:popover-open")`)));
  }
  // Un clic chiude e riapre: qui servono aperti.
  await pick("Officina");
  await until(`!!row("App")`);
  for (let i = 0; i < 2; i++) { await pick("App"); await sleep(150); }
  await key("Insert", { alt: true });
  await until(`menu().length === 2`);
  check("REQ-273 Alt+Ins apre il menu con la tastiera", (await js(`menu().join("|") + "/" + document.activeElement.textContent`)) === "Nuovo file...|Nuova cartella.../Nuovo file...");
  await key("ArrowDown");
  await key("ArrowUp");
  await js(`document.activeElement.click()`);
  await until(`!!dialog()`);
  check("REQ-275 finestra «Nuovo file»", (await js(`part(".title") + "|" + part(":scope > .text") + "|" + (document.activeElement === field())`)) === "Nuovo file|in Officina/App|true", await js(`part(".title") + "|" + part(":scope > .text")`));
  const wrong = [["", "Scrivi un nome"], ["..", "Scrivi un nome"], ["a:b", 'Il nome non può contenere < > : " | ? * \\'], ["a.", "Il nome non può finire con uno spazio o un punto"],
    ["COM¹.txt", "COM¹.txt è un nome riservato di Windows"], [".git/config", "La cartella .git è riservata a Git"], ["nul.txt", "nul.txt è un nome riservato di Windows"], ["NOTE.txt", "Esiste già note.txt in questa cartella"], ["servizi/cassa.cs", "Esiste già Cassa.cs in questa cartella"], ["note.txt/a.cs", "Esiste già note.txt in questa cartella"]];
  for (const [text, want] of wrong) {
    const s = await error(text);
    check(`REQ-278 nome «${text}»`, s.error === want && s.off, JSON.stringify(s));
  }
  await shot("albero-nuovo-file");
  // REQ-289: un altro programma crea il file un istante prima.
  await fill("Varco/esterno.cs");
  const outside = join(base, "esterna");
  mkdirSync(outside);
  symlinkSync(outside, join(repo, "App/Varco"), "junction");
  await key("Enter");
  await until('part(".error") !== ""');
  check("REQ-289 una giunzione comparsa intanto non porta fuori dal progetto", !existsSync(join(outside, "esterno.cs")));
  unlinkSync(join(repo, "App/Varco"));
  await fill("Agente.cs");
  check("REQ-275 nome valido", !(await state()).off);
  write("App/Agente.cs", "agente\n");
  await key("Enter");
  await until(`part(".error") !== ""`);
  check("REQ-289 non sostituisce un file comparso intanto", (await js(`part(".error")`)) === "Esiste già Agente.cs" && read("App/Agente.cs") === "agente\n", await js(`part(".error")`));
  rmSync(join(repo, "App/Agente.cs"));
  await fill("servizi/Nuovi/Ordini.cs");
  await confirm();
  await until(`tabs().includes("Ordini.cs") && sel() === "Ordini.cs"`);
  check("REQ-275 cartelle intermedie, con il nome su disco", has("App/Servizi/Nuovi/Ordini.cs") && read("App/Servizi/Nuovi/Ordini.cs") === "");
  await until(`row("Ordini.cs").classList.contains("added")`);
  check("REQ-276 il file è verde, scelto nell'albero e con il cursore nel testo", await js(`!!document.activeElement.closest(".cm-editor") && file() === "Officina/App/Servizi/Nuovi/Ordini.cs"`));
  await type("uno\n");
  await key("s", { ctrl: true });
  await until(`say() === "Salvato"`);
  check("REQ-276 a capo di Windows senza BOM", read("App/Servizi/Nuovi/Ordini.cs") === "uno\r\n", JSON.stringify(read("App/Servizi/Nuovi/Ordini.cs")));
  await choose("App", "Nuovo file...");
  await fill("prova.tmp");
  await confirm();
  await until(`say().includes("fuori indice")`);
  check("REQ-276 file ignorato da Git", (await js(`say()`)) === "prova.tmp è fuori indice" && await js(`tabs().includes("prova.tmp") && !row("prova.tmp")`));

  // Nuova cartella: REQ-277.
  await choose("Servizi", "Nuova cartella...");
  await fill("Vuota");
  await confirm();
  await until(`sel() === "Vuota"`);
  check("REQ-277 cartella vuota scelta nell'albero", has("App/Servizi/Vuota") && !(await js(`row("Vuota").classList.contains("off")`)));

  // Rinomina con i file collegati: REQ-279, REQ-280, REQ-286, REQ-287.
  await js(`(() => { const r = row("Cassa.cs"); r.dispatchEvent(new MouseEvent("dblclick", { bubbles: true })); })()`);
  await until(`tabs().includes("Cassa.cs") && file().endsWith("Cassa.cs") && !!document.activeElement.closest(".cm-editor")`);
  await key("End", { ctrl: true });
  await type("// aggiunta");
  const scroll = await js(`qs(".cm-scroller").scrollTop`);
  await pick("Cassa.cs");
  await key("F6", { shift: true });
  await until(`!!dialog()`);
  check("REQ-279 nome selezionato senza estensione", await js(`field().value === "Cassa.cs" && field().selectionStart === 0 && field().selectionEnd === 5 && ok().disabled && part(".error") === ""`));
  check("REQ-287 avviso sul contenuto", (await js(`part(".notes .text")`)) === "Il contenuto dei file non cambia: nomi di classi e riferimenti restano come sono.");
  const slash = await error("x/Cassa.cs");
  check("REQ-279 niente cartelle", slash.error === "Per cambiare cartella usa Sposta" && slash.off);
  write("App/Servizi/Preparato.cs", "solo in Git");
  git("add", "App/Servizi/Preparato.cs");
  unlinkSync(join(repo, "App/Servizi/Preparato.cs"));
  await fill("Preparato.cs");
  await key("Enter");
  await until('part(".error").includes("indice di Git")');
  check("REQ-281 destinazione presente solo nell’indice", git("show", ":App/Servizi/Preparato.cs") === "solo in Git" && has("App/Servizi/Cassa.cs"));
  git("reset", "-q", "--", "App/Servizi/Preparato.cs");
  await fill("cassa.cs");
  await confirm();
  await until(`sel() === "cassa.cs" && file().endsWith("/cassa.cs")`);
  await until(`row("cassa.cs").classList.contains("renamed") || row("cassa.cs").classList.contains("modified")`);
  check("REQ-280 cambia solo la maiuscola", has("App/Servizi/cassa.cs") && !has("App/Servizi/Cassa.cs"));
  check("REQ-281 un'unica riga rinominata", changes().includes("R") && changes().includes("App/Servizi/Cassa.cs -> App/Servizi/cassa.cs"), changes());
  check("REQ-288 la scheda segue il file", await js(`tabs().includes("cassa.cs") && !tabs().includes("Cassa.cs") && qs("#notice").hidden && qs("#editor").textContent.includes("// aggiunta")`));
  check("REQ-288 resta il punto del testo", Math.abs(await js(`qs(".cm-scroller").scrollTop`) - scroll) < 40, `${scroll} -> ${await js(`qs(".cm-scroller").scrollTop`)}`);
  await js(`qs(".cm-content").focus()`);
  await key("z", { ctrl: true });
  await until(`!qs("#editor").textContent.includes("// aggiunta")`);
  await key("z", { ctrl: true, shift: true });
  await until(`qs("#editor").textContent.includes("// aggiunta")`);
  check("REQ-288 restano annulla e ripeti", true);

  await choose("Ordini.razor", "Rinomina...");
  await fill("Clienti.razor");
  check("REQ-286 file collegati con il nuovo nome", (await js(`part(".list .item")`)) === "Ordini.razor.cs → Clienti.razor.cs|Ordini.razor.css → Clienti.razor.css", await js(`part(".list .item")`));
  await shot("albero-rinomina");
  write("App/Clienti.razor.css", "occupato");
  await cancel();
  await choose("Ordini.razor", "Rinomina...");
  const busy = await error("Clienti.razor");
  check("REQ-286 l'errore nomina il file collegato", busy.error === "Esiste già Clienti.razor.css in questa cartella" && busy.off, JSON.stringify(busy));
  await js(`dialog().querySelector(".go input").click()`);
  await until(`!ok().disabled`);
  check("REQ-286 senza i collegati si può", (await js(`part(".error")`)) === "");
  rmSync(join(repo, "App/Clienti.razor.css"));
  await cancel();
  await choose("Ordini.razor", "Rinomina...");
  await fill("Clienti.razor");
  await confirm();
  await until(`sel() === "Clienti.razor"`);
  check("REQ-286 rinominati insieme", ["", ".cs", ".css"].every((x) => has(`App/Clienti.razor${x}`) && !has(`App/Ordini.razor${x}`)));

  // Sposta: REQ-282.
  await pick("cassa.cs");
  await key("F6");
  await until(`!!dialog() && part(".error") !== ""`);
  check("REQ-282 finestra «Sposta»", (await js(`part(".title") + "|" + field().value + "|" + part(".error") + "|" + ok().disabled`)) === "Sposta cassa.cs|App/Servizi|È già in questa cartella|true", await js(`part(".title") + "|" + field().value + "|" + part(".error")`));
  for (const [text, want] of [["../fuori", "La cartella deve essere dentro il progetto"], ["C:/Temp", "La cartella deve essere dentro il progetto"]]) {
    const s = await error(text);
    check(`REQ-282 cartella «${text}»`, s.error === want && s.off, JSON.stringify(s));
  }
  await fill("Archivio");
  check("REQ-282 cartella da creare", (await js(`part(".error.hint") + ok().disabled`)) === "La cartella verrà creatafalse");
  await fill("banc");
  check("REQ-282 cartelle suggerite", (await js(`part(".suggest .item")`)) === "App/Servizi/Banco", await js(`part(".suggest .item")`));
  await shot("albero-sposta");
  await key("ArrowDown");
  await key("Enter");
  await until(`field().value === "App/Servizi/Banco" && !ok().disabled`);
  await confirm();
  await until(`sel() === "cassa.cs" && file() === "Officina/App/Servizi/Banco/cassa.cs"`);
  check("REQ-281 spostato e ancora un'unica riga", changes().includes("App/Servizi/Cassa.cs -> App/Servizi/Banco/cassa.cs"), changes());
  await choose("Servizi", "Sposta...");
  const self = await error("App/Servizi/Banco");
  check("REQ-282 non dentro sé stessa", self.error === "Una cartella non si può spostare dentro sé stessa" && self.off, JSON.stringify(self));
  await cancel();

  // Cartella con file aperti: REQ-288, REQ-291.
  await choose("Servizi", "Rinomina...");
  check("REQ-279 nome della cartella tutto selezionato", await js(`field().selectionEnd === "Servizi".length`));
  await fill("Vendite");
  await confirm();
  await until(`sel() === "Vendite" && file() === "Officina/App/Vendite/Banco/cassa.cs"`);
  check("REQ-291 le cartelle restano aperte", await js(`!!row("cassa.cs") && !!row("Banco.cs") && !!row("Vuota")`), await js(`names()`));
  check("REQ-288 tutte le schede seguono", await js(`["Ordini.cs", "cassa.cs"].every((n) => tabs().includes(n)) && qs("#notice").hidden`), await js(`tabs()`));
  await js(`[...document.querySelectorAll("#filetabs .ftab")].find((t) => t.textContent.includes("Ordini.cs")).click()`);
  await until(`file() === "Officina/App/Vendite/Nuovi/Ordini.cs" && !!document.activeElement.closest(".cm-editor")`);
  await key("End", { ctrl: true });
  await type("due");
  await key("s", { ctrl: true });
  await until(`say() === "Salvato"`);
  check("REQ-288 si salva nel nuovo percorso", read("App/Vendite/Nuovi/Ordini.cs") === "uno\r\ndue");

  // REQ-294: progetto in stile SDK.
  await choose("dati.json", "Rinomina...");
  await fill("listino.json");
  await confirm();
  await until(`say().includes("cita ancora")`);
  check("REQ-294 messaggio", (await js(`say()`)) === "Il file di progetto App.csproj cita ancora App/dati.json", await js(`say()`));
  await js(`qs("#status").click()`);
  await until(`file() === "Officina/App/App.csproj"`);
  check("REQ-294 il clic apre il file di progetto a quella riga", await js(`qs(".cm-activeLine")?.textContent.includes("dati.json") ?? false`), await js(`qs(".cm-activeLine")?.textContent ?? ""`));

  // REQ-292: progetto che elenca i suoi file.
  await toggle("Vecchio");
  await until(`!!row("Scheda.cs")`);
  await choose("Scheda.cs", "Rinomina...");
  await fill("Modulo.cs");
  await confirm();
  await until(`sel() === "Modulo.cs"`);
  const old = read("Vecchio/Vecchio.csproj");
  check("REQ-292 percorsi aggiornati nel file di progetto", !old.includes("Scheda") && old.includes('<Compile Include="Modulo.Designer.cs">\r\n      <DependentUpon>Modulo.cs</DependentUpon>'), old);
  await js(`qs("#btn-all").click()`);
  await until(`!!row("Vecchio.csproj")`);
  check("REQ-281 file rinominati nel progetto", ["cs", "Designer.cs", "resx"].every((x) => changes().includes(`Vecchio/Scheda.${x} -> Vecchio/Modulo.${x}`)), changes());

  write("Vecchio/Escluso.cs", "");
  write("Vecchio/Vecchio.csproj", old.replace("</ItemGroup>", '<Compile Include="*.cs" Exclude="Escluso.cs" /></ItemGroup>'));
  await until('!!row("Escluso.cs")');
  await choose("Escluso.cs", "Rinomina...");
  await fill("Escluso2.cs");
  await confirm();
  await until('sel() === "Escluso2.cs"');
  check("REQ-292 esclusione aggiornata senza perdere il gruppo", read("Vecchio/Vecchio.csproj").includes('<Compile Include="*.cs" Exclude="Escluso2.cs" />'));
  write("Vecchio/Vecchio.csproj", old);

  // REQ-293: il file di progetto ha testo che non si può salvare.
  await js(`row("Vecchio.csproj").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`file() === "Officina/Vecchio/Vecchio.csproj" && !!document.activeElement.closest(".cm-editor")`);
  await type(" ");
  write("Vecchio/Vecchio.csproj", old + "\r\n");
  await until(`!qs("#notice").hidden`);
  await choose("Vecchio", "Nuovo file...");
  await fill("Isolato.cs");
  await confirm();
  await until(`alertText() !== "" && tabs().includes("Isolato.cs")`);
  check("REQ-293 avviso", (await js(`alertText()`)) === "Il file di progetto Vecchio.csproj non è stato aggiornato: ha testo non salvato nella sua scheda|Isolato.cs non farà parte della compilazione finché non lo aggiungi al progetto.", await js(`alertText()`));
  await js(`qs("#alert .x").click()`);

  // Vista Cartelle e REQ-295.
  await js(`qs('[data-view="folders"]').click()`);
  await until(`!!row("Officina.sln")`);
  await context("Officina");
  check("REQ-273 menu della radice", (await js(`menu().slice(0, 3).join("|")`)) === "Nuovo file...|Nuova cartella...|Copia percorso", await js(`menu().join("|")`));
  await key("Escape");
  await choose("Vecchio", "Rinomina...");
  check("REQ-295 avviso sulla soluzione", (await js(`part(".notes .text")`)) === "La soluzione non viene aggiornata: il progetto .NET potrebbe sparire dalla vista Soluzione.", await js(`part(".notes .text")`));
  await cancel();

  // Elimina: REQ-283, REQ-284, REQ-291. Nomi riconoscibili, perché finiscono nel Cestino vero.
  await js(`qs('[data-view="solution"]').click()`);
  await until(`!!row("App")`);
  write("App/fantino-prova/uno.txt", "");
  write("App/fantino-prova/due.txt", "");
  await until(`!!row("fantino-prova")`);
  await toggle("fantino-prova");
  await until(`!!row("uno.txt")`);
  await js(`row("uno.txt").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`tabs().includes("uno.txt")`);
  await pick("uno.txt");
  await key("Delete");
  await until(`!!dialog()`);
  check("REQ-283 conferma per un file", (await js(`part(".title") + "|" + part(".buttons button")`)) === "Spostare uno.txt nel Cestino?|Sposta nel Cestino|Annulla", await js(`part(".title")`));
  await js(`ok().click()`);
  await until(`say() === "uno.txt spostato nel Cestino"`);
  check("REQ-284 file nel Cestino e scheda chiusa", !has("App/fantino-prova/uno.txt") && !(await js(`tabs().includes("uno.txt")`)));
  check("REQ-291 scelto quello prima", (await js(`sel()`)) === "due.txt", await js(`sel()`));
  await choose("fantino-prova", "Elimina");
  check("REQ-283 conferma per una cartella", (await js(`part(".title")`)) === "Spostare la cartella fantino-prova e il suo file nel Cestino?", await js(`part(".title")`));
  write("App/fantino-prova/arrivato.txt", "non confermato");
  await js("ok().click()");
  await until('alertText().includes("cambiato dopo la conferma")');
  check("REQ-283 una cartella cambiata richiede una nuova conferma", read("App/fantino-prova/arrivato.txt") === "non confermato");
  await js('qs("#alert .x").click()');
  unlinkSync(join(repo, "App/fantino-prova/arrivato.txt"));
  await choose("fantino-prova", "Elimina");
  await js("ok().click()");
  await until('say() === "fantino-prova spostato nel Cestino"');
  check("REQ-291 scelto l'elemento che seguiva", !has("App/fantino-prova") && (await js(`sel()`)) === "Vendite", await js(`sel()`));

  // REQ-285: Cestino non disponibile, simulato nella risposta del motore; l'eliminazione definitiva è vera.
  await js(`(() => { const real = window.fetch; window.fetch = (url, o) => {
    if (!String(url).endsWith("/entry_remove")) return real(url, o);
    const asked = JSON.parse(o.body);
    if (asked.permanent && asked.paths.includes("App/note.txt")) {
      return new Promise((resolve) => { window.finishDelete = () => resolve(real(url, o)); });
    }
    if (asked.permanent) return real(url, o);
    return Promise.resolve(new Response(JSON.stringify({ kind: "noTrash", left: asked.paths }), { headers: { "Tauri-Response": "error", "Content-Type": "application/json" } }));
  }; })()`);
  write("App/cambio.txt", "prima");
  await until('!!row("cambio.txt")');
  await choose("cambio.txt", "Elimina");
  await js("ok().click()");
  await until('!!button("Elimina definitivamente")');
  unlinkSync(join(repo, "App/cambio.txt"));
  write("App/cambio.txt/nuovo.txt", "da conservare");
  await js('button("Elimina definitivamente").click()');
  await until('alertText().includes("cambiato dopo la conferma")');
  check("REQ-285 una cartella al posto del file non viene eliminata", read("App/cambio.txt/nuovo.txt") === "da conservare");
  await js('qs("#alert .x").click()');
  await choose("Clienti.razor", "Elimina");
  check("REQ-286 file collegati nell'eliminazione", (await js(`part(".list .item")`)) === "Clienti.razor.cs|Clienti.razor.css", await js(`part(".list .item")`));
  await shot("albero-elimina");
  await js(`ok().click()`);
  await until(`!!button("Elimina definitivamente")`);
  check("REQ-285 conferma con «Annulla» attivo", (await js(`qs("dialog[open] .title").textContent + "|" + qs("dialog[open] .text").textContent + "|" + document.activeElement.textContent`)) === "Il Cestino non è disponibile per Clienti.razor: eliminarlo definitivamente?|Non si potrà recuperare.|Annulla");
  await js(`button("Elimina definitivamente").click()`);
  await until(`say() === "Clienti.razor eliminato"`);
  check("REQ-285 eliminati anche i collegati", !readdirSync(join(repo, "App")).some((f) => f.startsWith("Clienti")));
  check("REQ-284 i file in Git risultano eliminati", changes().split("|").filter((l) => /Clienti|Ordini\.razor/.test(l)).every((l) => l.includes("D")), changes());
  // Una digitazione dopo la conferma non appartiene al testo che si è accettato di perdere.
  await js('row("note.txt").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))');
  await until('file().endsWith("/note.txt") && !!document.activeElement.closest(".cm-editor")');
  await choose("note.txt", "Elimina");
  await js("ok().click()");
  await until('!!button("Elimina definitivamente")');
  await js('button("Elimina definitivamente").click()');
  await until('!!window.finishDelete');
  await js('qs(".cm-content").focus()');
  await type("testo nuovo");
  await js("finishDelete()");
  await until('!row("note.txt")');
  check("REQ-284 resta il testo scritto durante l’eliminazione", await js('tabs().includes("note.txt") && qs("#editor").textContent.includes("testo nuovo")'));
  await choose("listino.json", "Rinomina...");
  await fill("note.txt");
  await key("Enter");
  await until('part(".error").includes("aperto in una scheda")');
  check("REQ-288 destinazione con scheda sospesa", has("App/listino.json") && !has("App/note.txt"));
  await cancel();
  check("nessun errore nella pagina", !(await js(`errors.length`)), await js(`errors.join(" | ")`));
});
rmSync(base, { recursive: true, force: true, maxRetries: 5 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
