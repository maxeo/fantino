// Prova dal vivo albero, barra sopra l'albero, colonna di sinistra, vista Modifiche e menu dei progetti
// su progetti finti creati in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova/release/fantino.exe node tools/e2e/column.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = join(tmpdir(), `fantino-colonna-${process.pid}`);
const repo = join(base, "Officina");
const other = join(base, "Magazzino");
const drafts = join(base, "Bozze");
const data = join(base, "dati");
const sln = join(repo, "Officina.sln");
const recent = [sln, other, drafts];
const RIGHE = 400;
const LUNGO = "RiepilogoMensileDelleConsegneAiClientiAbituali.cs";

const SLN = `Microsoft Visual Studio Solution File, Format Version 12.00
Project("{2150E333-8FDC-42A3-9474-1A3956D46DE8}") = "src", "src", "{A0000000-0000-0000-0000-000000000001}"
EndProject
Project("{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}") = "Officina.Web", "src\\Officina.Web\\Officina.Web.csproj", "{B0000000-0000-0000-0000-000000000002}"
EndProject
Project("{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}") = "Officina.Dati", "Officina.Dati\\Officina.Dati.csproj", "{C0000000-0000-0000-0000-000000000003}"
EndProject
Global
	GlobalSection(NestedProjects) = preSolution
		{B0000000-0000-0000-0000-000000000002} = {A0000000-0000-0000-0000-000000000001}
	EndGlobalSection
EndGlobal
`;

function create() {
  rmSync(base, { recursive: true, force: true });
  const files = {
    "Officina.sln": SLN, "src/Officina.Web/Officina.Web.csproj": "<Project />\n", "src/Officina.Web/Program.cs": "class Program {}\n",
    "src/Officina.Web/Pages/Index.razor": "<h1>Ordini</h1>\n", "src/Officina.Web/Pages/Index.razor.cs": "partial class Index {}\n",
    "src/Officina.Web/bin/Debug/Officina.Web.dll": "MZ", "Officina.Dati/Officina.Dati.csproj": "<Project />\n",
    "Officina.Dati/Ordini.cs": "class Ordini\n{\n}\n", "Officina.Dati/Clienti.cs": "class Clienti {}\n",
    "README.md": "# Officina manuale\n", "docs/guida.md": "guida\n", ".editorconfig": "root = true\n", ".github/ci.yml": "passi: []\n",
  };
  for (let i = 1; i <= RIGHE; i++) files[`src/Officina.Web/Componenti/Riga${String(i).padStart(3, "0")}.cs`] = `class Riga${i} {}\n`;
  for (const [p, t] of Object.entries(files)) {
    mkdirSync(join(repo, p, ".."), { recursive: true });
    writeFileSync(join(repo, p), t);
  }
  const git = (dir, ...a) => execFileSync("git", ["-c", "user.name=Prova", "-c", "user.email=prova@example.invalid", "-C", dir, ...a]);
  git(repo, "init", "-q");
  git(repo, "add", "-A");
  git(repo, "commit", "-q", "-m", "iniziale");
  writeFileSync(join(repo, "Officina.Dati/Ordini.cs"), "class Ordini\n{\n    int conta;\n}\n");
  rmSync(join(repo, "Officina.Dati/Clienti.cs"));
  writeFileSync(join(repo, "Officina.Dati/Nuovo.cs"), "class Nuovo {}\n");
  writeFileSync(join(repo, `Officina.Dati/${LUNGO}`), "class Riepilogo\n{\n}\n");
  mkdirSync(join(repo, "src/Officina.Web/Allegati"));
  writeFileSync(join(repo, "src/Officina.Web/Allegati/logo.bin"), Buffer.from([0, 1, 2, 0, 3]));
  mkdirSync(other, { recursive: true });
  writeFileSync(join(other, "Altro.cs"), "class Altro {}\n");
  git(other, "init", "-q");
  git(other, "add", "-A");
  git(other, "commit", "-q", "-m", "iniziale");
  writeFileSync(join(other, "Altro.cs"), "class Altro { int valore; }\n");
  writeFileSync(join(other, "Scorte.cs"), "class Scorte {}\n");
  mkdirSync(drafts, { recursive: true });
  writeFileSync(join(drafts, "appunti.txt"), "da fare\n");
}

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};

/** Funzioni nella pagina; gli appunti del sistema non si toccano: `writeText` è finto. */
const HELPERS = `
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (t) => { c.copied = t; }, readText: async () => "" } });
  window.c = {
    copied: "",
    lines: () => [...document.querySelectorAll("#tree .rows > *")].sort((a, b) => parseFloat(a.style.top) - parseFloat(b.style.top)),
    rows: () => c.lines().map((r) => r.querySelector(".label, .name")?.textContent ?? r.textContent),
    row: (name) => c.lines().find((r) => (r.querySelector(".label, .name")?.textContent ?? "") === name),
    sel: () => document.querySelector("#tree .row.sel .label, #tree .change.sel .name")?.textContent ?? "",
    total: () => Math.round(parseFloat(document.querySelector("#tree .rows")?.style.height ?? "0") / 22),
    /** La riga scelta si vede nell'albero. */
    selShown() {
      const el = document.querySelector("#tree .row.sel"), h = document.getElementById("tree").getBoundingClientRect();
      return !!el && el.getBoundingClientRect().top >= h.top - 1 && el.getBoundingClientRect().bottom <= h.bottom + 1;
    },
    menu(el) {
      const r = el.getBoundingClientRect();
      el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));
      const m = document.getElementById("menu");
      return m?.matches(":popover-open") ? [...m.querySelectorAll("button")].map((b) => b.textContent + (b.disabled ? " (off)" : "")) : [];
    },
    pick: (label) => [...document.querySelectorAll("#menu button")].find((b) => b.textContent.startsWith(label)).click(),
    closeMenu: () => document.getElementById("menu")?.hidePopover(),
    active: () => document.querySelector(".ftab.on .name")?.textContent ?? "",
    inEditor: () => !!document.activeElement?.closest("#editor"),
    focused: () => document.activeElement?.id || document.activeElement?.dataset?.view || document.activeElement?.tagName,
    visible: (id) => { const e = document.getElementById(id); return !!e && e.offsetParent !== null; },
    set(id, text) { const f = document.getElementById(id); f.value = text; f.dispatchEvent(new Event("input")); },
    find(text) { if (!document.getElementById("search").open) document.getElementById("btn-search").click(); c.set("q", text); },
    filter: (text) => c.set("filter-text", text),
    tabs: () => [...document.querySelectorAll("#tabs .tab .name")].map((n) => n.textContent),
    /** Righe aggiunte e tolte mostrate sulla riga: nell'albero dopo il nome, nella vista Modifiche dopo la cartella. */
    counts(name) {
      const r = c.row(name);
      const parts = r?.classList.contains("change") ? [...r.children].slice([...r.children].indexOf(r.querySelector(".dir")) + 1) : [...(r?.querySelector(".counts")?.children ?? [])];
      return parts.map((e) => e.textContent).join(" ");
    },
  };`;

async function steps({ js, until, cdp, type, closes }) {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(HELPERS);
  await until(`c.rows().length >= 3`);
  /** Tasto premuto come dall'utente, sull'elemento attivo. */
  const ctrlW = async () => {
    for (const t of ["rawKeyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type: t, modifiers: 2, key: "w", code: "KeyW", windowsVirtualKeyCode: 87 });
  };
  const press = async (k, { alt = false, shift = false } = {}) => {
    const vk = { ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, Enter: 13, Escape: 27, Tab: 9, " ": 32, 1: 49 }[k];
    const code = { " ": "Space", 1: "Digit1" }[k] ?? k;
    const modifiers = (alt ? 1 : 0) | (shift ? 8 : 0);
    const text = alt ? undefined : { Enter: "\r", " ": " " }[k];
    const ev = { modifiers, key: k, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
    await cdp("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", text, unmodifiedText: text, ...ev });
    await cdp("Input.dispatchKeyEvent", { type: "keyUp", ...ev });
    await sleep(120);
  };
  const rows = () => js(`c.rows()`);
  /** Solo le righe in vista: quante ce ne sono fuori dipende da come ci si è arrivati. */
  const seen = () => js(`(() => { const t = document.getElementById("tree").getBoundingClientRect(); return [...document.querySelectorAll("#tree .rows > *")].map((r) => [r.getBoundingClientRect(), r.textContent]).filter(([b]) => b.bottom > t.top && b.top < t.bottom).sort((a, b) => a[0].top - b[0].top).map(([b, n]) => Math.round(b.top) + n); })()`);
  const act = async (code, ms = 200) => { await js(code); await sleep(ms); };
  /** Apre un file dalla ricerca nei file, con Invio. */
  const openBySearch = async (text, name) => {
    await js(`c.find(${JSON.stringify(text)})`);
    await until(`!!document.querySelector(".hit.sel")`);
    await js(`document.getElementById("q").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))`);
    await until(`c.active() === ${JSON.stringify(name)}`);
    await sleep(300);
  };
  const view = (v) => js(`document.querySelector('[data-view="${v}"]').click()`).then(() => sleep(250));
  const tool = (id) => js(`document.getElementById("${id}").click()`).then(() => sleep(250));
  const rect = (sel) => js(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return { l: Math.round(r.left), r: Math.round(r.right), t: Math.round(r.top), b: Math.round(r.bottom), w: Math.round(r.width) }; })()`);

  // REQ-4, REQ-72: disposizione e striscia dei pannelli
  const [head, strip, aside, filesArea, foot] = [await rect("header"), await rect("#strip"), await rect("aside"), await rect("#files"), await rect("footer")];
  check("REQ-4 schede dei progetti in alto, striscia, colonna, file e barra di stato", strip.l === 0 && strip.t >= head.b - 1 && aside.l === strip.r && filesArea.l >= aside.r - 3 && foot.t >= filesArea.b - 1, JSON.stringify({ head, strip, aside, filesArea, foot }));
  check("REQ-72 icone «Progetto» e «Modifiche» con il suggerimento", (await js(`[...document.querySelectorAll("#strip button")].map((b) => b.title).join("|")`)) === "Progetto (Alt+1)|Modifiche (Alt+0)|Git (Alt+9)");
  check("REQ-72 evidenziata l'icona della vista aperta", await js(`document.getElementById("strip-project").classList.contains("on") && !document.getElementById("strip-changes").classList.contains("on")`));

  // REQ-57, REQ-66: barra sopra l'albero
  check("REQ-57 pulsanti con icona nell'ordine, con il nome al passaggio del mouse", (await js(`[...document.querySelectorAll(".tools button")].map((b) => b.title).join("|")`)) === "Mostra tutti i file|Filtra|Vai al file aperto|Raggruppa per cartella|Espandi tutto|Comprimi tutto");
  check("REQ-66 senza scheda del file «Vai al file aperto» è disattivato", await js(`document.getElementById("btn-locate").disabled`));

  // REQ-45, REQ-55: fuori indice
  check("REQ-45 vista Soluzione: niente file fuori dai progetti", JSON.stringify(await rows()) === JSON.stringify(["Officina", "src", "Officina.Dati"]), (await rows()).join(","));
  await tool("btn-all");
  check("REQ-55 vista Soluzione con tutti i file: fuori progetto attenuati, cartelle con la nota", await js(`c.row("README.md").classList.contains("off") && c.row("docs").classList.contains("off") && c.row("docs").textContent.includes("fuori indice") && !c.row("Officina.Dati").classList.contains("off")`));
  await tool("btn-all");
  await view("folders");
  check("REQ-45 vista Cartelle: niente file e cartelle nascosti", !(await rows()).some((r) => r.startsWith(".")), (await rows()).join(","));
  await tool("btn-all");
  check("REQ-45/55 con «Mostra tutti i file» i nascosti compaiono attenuati", await js(`c.row(".editorconfig")?.classList.contains("off") && c.row(".github")?.textContent.includes("fuori indice")`));
  await tool("btn-expand");
  check("REQ-61 «Espandi tutto» non apre le cartelle fuori indice", await js(`!!c.row("bin") && c.row("bin").querySelector("i").className === "closed" && c.row("bin").classList.contains("off")`));
  await tool("btn-all");
  await view("solution");

  // REQ-61, REQ-60: espandi e comprimi
  await tool("btn-expand");
  check("REQ-61 «Espandi tutto» apre cartelle di soluzione, progetti, cartelle e gruppi collegati", (await js(`c.total()`)) > RIGHE && (await rows()).includes("Componenti") && await js(`!!c.row("Index.razor.cs") || c.total() > ${RIGHE + 5}`));
  check("nella pagina solo le righe visibili", (await js(`document.querySelectorAll("#tree .row").length`)) < 80, String(await js(`document.querySelectorAll("#tree .row").length`)));
  await js(`c.row("Riga003.cs").click()`);
  await tool("btn-collapse");
  check("REQ-60 «Comprimi tutto» lascia il primo livello sotto la radice", JSON.stringify(await rows()) === JSON.stringify(["Officina", "src", "Officina.Dati"]), (await rows()).join(","));
  await tool("btn-expand");
  check("REQ-60 l'elemento selezionato resta selezionato", (await js(`c.sel()`)) === "Riga003.cs");
  await tool("btn-collapse");

  // REQ-77: tastiera nell'albero
  await act(`c.row("Officina.Dati").click()`, 200);
  check("REQ-77 riga attiva segnata da un bordo", await js(`document.activeElement.id === "tree" && getComputedStyle(document.querySelector("#tree .row.sel")).outlineStyle === "solid"`));
  await press("ArrowLeft");
  check("REQ-77 freccia sinistra chiude la cartella aperta", (await rows()).length === 3);
  await press("ArrowRight");
  check("REQ-77 freccia destra apre la cartella chiusa", (await rows()).includes("Ordini.cs"));
  await press("ArrowRight");
  check("REQ-77 freccia destra va al primo elemento", (await js(`c.sel()`)) === "Nuovo.cs", await js(`c.sel()`));
  await press("ArrowDown");
  check("REQ-77 freccia giù sposta la riga attiva", (await js(`c.sel()`)) === "Ordini.cs", await js(`c.sel()`));
  await press("ArrowUp");
  check("REQ-77 freccia su sposta la riga attiva", (await js(`c.sel()`)) === "Nuovo.cs", await js(`c.sel()`));
  await press("ArrowRight");
  check("REQ-77 freccia destra su un file va alla riga dopo", (await js(`c.sel()`)) === "Ordini.cs", await js(`c.sel()`));
  await press("End");
  const end = await js(`c.sel()`);
  await press("Home");
  check("REQ-77 Inizio e Fine", (await js(`c.sel()`)) === (await rows())[0] && end === (await rows()).at(-1), end);
  await js(`c.row("Nuovo.cs").click()`);
  await press("ArrowLeft");
  check("REQ-77 freccia sinistra va alla cartella che contiene la riga", (await js(`c.sel()`)) === "Officina.Dati");
  await press("ArrowUp");
  await press("Enter");
  check("REQ-77 Invio su una cartella la apre", (await rows()).includes("Officina.Web"));
  await press("Enter");
  check("REQ-77 Invio su una cartella la chiude", !(await rows()).includes("Officina.Web"));
  await js(`c.row("Ordini.cs").click()`);
  await press("Enter");
  await until(`c.active() === "Ordini.cs"`);
  check("REQ-77 Invio su un file lo apre e porta lo stato attivo nel file", await js(`c.inEditor()`));
  check("REQ-66 con una scheda del file «Vai al file aperto» è attivo", !(await js(`document.getElementById("btn-locate").disabled`)));
  await js(`document.getElementById("tree").focus()`);
  await press("Escape");
  check("REQ-77 Esc riporta lo stato attivo nel file senza chiudere la colonna", (await js(`c.inEditor()`)) && (await js(`c.visible("tree")`)));

  // REQ-168: dopo il salvataggio automatico i totali si aggiornano
  const plusBefore = await js(`document.querySelector("#n-changes .plus")?.textContent`);
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await type("// una\n// due\n");
  await until(`document.querySelector("#n-changes .plus")?.textContent !== ${JSON.stringify(plusBefore)}`).catch(() => {});
  check("REQ-168 totali aggiornati dopo il salvataggio automatico", (await js(`document.querySelector("#n-changes .plus")?.textContent`)) !== plusBefore, plusBefore);

  // REQ-48, REQ-66, REQ-49: il file aperto nell'albero
  await openBySearch("Riga350 {", "Riga350.cs");
  check("REQ-48 aperto dalla ricerca: cartelle aperte, file evidenziato e in vista", (await js(`c.sel()`)) === "Riga350.cs" && await js(`c.selShown()`));
  await tool("btn-collapse");
  await act(`document.querySelector(".ftab").click()`, 300);
  check("REQ-48 clic su una scheda del file: l'albero si apre sul file", (await js(`c.sel()`)) === "Ordini.cs" && await js(`c.selShown()`));
  await js(`document.querySelectorAll(".ftab")[1].click()`);
  await tool("btn-collapse");
  await tool("btn-locate");
  check("REQ-66 «Vai al file aperto» dopo aver chiuso le cartelle", (await js(`c.sel()`)) === "Riga350.cs" && await js(`c.selShown()`));
  await js(`document.getElementById("tree").scrollTop = 0`);
  await tool("btn-locate");
  check("REQ-66 «Vai al file aperto» dopo aver fatto scorrere l'albero", await js(`c.selShown()`));
  await openBySearch("Officina manuale", "README.md");
  check("REQ-49 file fuori dai progetti: si apre ma non si evidenzia nulla", (await js(`c.sel()`)) === "" && (await js(`document.getElementById("file").textContent`)).includes("README.md"));

  // REQ-176: menu del clic destro nell'albero
  await tool("btn-collapse");
  await act(`c.row("Officina.Dati").click()`, 200);
  const menuOf = (name) => js(`c.menu(c.row(${JSON.stringify(name)}))`);
  /** «Copia percorso» dal menu dell'elemento; restituisce il testo copiato. */
  const copied = async (name) => { await menuOf(name); await act(`c.pick("Copia percorso")`, 100); return js(`c.copied`); };
  check("REQ-176 menu su un file", JSON.stringify(await menuOf("Ordini.cs")) === JSON.stringify(["Rinomina...Maiusc+F6", "Sposta...F6", "EliminaCanc", "Mostra cronologia", "Copia percorso", "Mostra nella cartella"]));
  await js(`c.closeMenu()`);
  check("REQ-176 «Copia percorso» copia il percorso completo del file", (await copied("Ordini.cs")) === join(repo, "Officina.Dati", "Ordini.cs"));
  check("REQ-176 radice della vista Soluzione: il file della soluzione", (await copied("Officina")) === sln);
  check("REQ-176 progetto .NET: il file del progetto", (await copied("Officina.Dati")) === join(repo, "Officina.Dati", "Officina.Dati.csproj"));
  for (const [node, label, name] of [["Officina.Dati", "Apri file di progetto", "Officina.Dati.csproj"], ["Officina", "Apri file della soluzione", sln.split(/[\\/]/).pop()]]) {
    check(`REQ-176 voci su ${node}`, JSON.stringify(await menuOf(node)) === JSON.stringify([...(node === "Officina" ? [] : ["Nuovo file...", "Nuova cartella..."]), label, "Copia percorso", "Mostra nella cartella"]), JSON.stringify(await menuOf(node)));
    await js(`c.pick("${label}")`);
    await until(`document.querySelector(".ftab.on .name")?.textContent === "${name}"`);
    check(`REQ-176 «${label}» apre il file in una scheda`, true);
    await ctrlW();
    await until(`document.querySelector(".ftab.on .name")?.textContent !== "${name}" && !document.body.inert`);
  }
  check("REQ-176 le cartelle di soluzione non hanno menu", (await menuOf("src")).length === 0);
  await view("folders");
  check("REQ-176 radice della vista Cartelle: la cartella", (await copied("Officina")) === repo);
  await view("solution");

  // REQ-62 - REQ-65: filtro
  await tool("btn-expand");
  await act(`document.getElementById("tree").scrollTop = 0`, 100);
  await js(`c.row("Riga004.cs").click()`);
  await act(`document.getElementById("tree").scrollTop = 220`, 200);
  const before = JSON.stringify([await seen(), await js(`c.sel()`), await js(`document.getElementById("tree").scrollTop`)]);
  await tool("btn-filter");
  check("REQ-62 campo del filtro con il cursore dentro, la scritta e la ×", (await js(`c.focused()`)) === "filter-text" && (await js(`document.getElementById("filter-text").placeholder`)) === "Filtra per nome" && (await js(`c.visible("filter-close")`)));
  check("REQ-57 «Filtra» evidenziato finché è attivo", await js(`document.getElementById("btn-filter").classList.contains("on")`));
  await type("riga01");
  await sleep(300);
  const found = (await rows()).filter((r) => r.endsWith(".cs"));
  check("REQ-63 restano i file che contengono il testo e ciò che li contiene, tutti aperti", found.length === 10 && JSON.stringify((await rows()).slice(0, 4)) === JSON.stringify(["Officina", "src", "Officina.Web", "Componenti"]), (await rows()).join(","));
  check("REQ-63 la parte del nome trovata è evidenziata", (await js(`[...document.querySelectorAll("#tree .row mark")].map((m) => m.textContent)`)).every((m) => m === "Riga01"));
  await act(`c.filter("RIGA01zz")`, 200);
  check("REQ-64 nessun file corrisponde", (await js(`document.querySelector("#tree .empty")?.textContent`)) === 'Nessun file contiene "RIGA01zz"');
  await act(`c.filter("guida")`, 200);
  check("REQ-63 il filtro considera solo i file dell'indice", (await js(`document.querySelector("#tree .empty")?.textContent ?? ""`)).startsWith("Nessun file"));
  await view("folders");
  check("REQ-65 cambiando vista il filtro resta", (await js(`document.getElementById("filter-text").value`)) === "guida" && (await rows()).includes("guida.md"));
  await js(`c.filter("ordini")`);
  await view("changes");
  check("REQ-63 nella vista Modifiche filtra i file del progetto", JSON.stringify(await rows()) === JSON.stringify(["Officina", "Officina.Dati", "Ordini.cs", "Progetti recenti"]), (await rows()).join(","));
  await js(`[...document.querySelectorAll("#tree .othershead")].find((r) => r.textContent === "Progetti recenti")?.click()`);
  await js(`c.filter("scorte")`);
  await until(`c.rows().includes("Scorte.cs")`).catch(() => {});
  check("REQ-63 nella vista Modifiche filtra anche gli altri progetti", JSON.stringify(await rows()) === JSON.stringify(["Progetti recenti", "Magazzino", "Scorte.cs"]), (await rows()).join(","));
  await view("solution");
  await act(`c.filter("riga01")`, 200);
  await act(`document.getElementById("filter-close").click()`, 300);
  const after = JSON.stringify([await seen(), await js(`c.sel()`), await js(`document.getElementById("tree").scrollTop`)]);
  check("REQ-65 la × riporta l'albero com'era: cartelle aperte, selezione, scorrimento", after === before, `${before.slice(0, 120)} / ${after.slice(0, 120)}`);
  await tool("btn-filter");
  await type("riga015");
  await sleep(200);
  // Doppio clic vero, con il puntatore.
  const p = await js(`(() => { const r = c.row("Riga015.cs").getBoundingClientRect(); return { x: r.left + 120, y: r.top + 10 }; })()`);
  for (const clickCount of [1, 2]) for (const t of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type: t, ...p, button: "left", clickCount });
  await until(`c.active() === "Riga015.cs"`);
  await js(`document.getElementById("filter-text").focus()`);
  await press("Escape");
  await sleep(300);
  check("REQ-65 Esc chiude il filtro e l'albero si apre sul file aperto intanto", !(await js(`c.visible("filter")`)) && (await js(`c.sel()`)) === "Riga015.cs" && (await js(`c.total()`)) > RIGHE && await js(`c.selShown()`));
  for (const n of [1, 2]) await tool("btn-filter", n);
  check("REQ-65 un nuovo clic su «Filtra» chiude il campo", !(await js(`c.visible("filter")`)) && !(await js(`document.getElementById("btn-filter").classList.contains("on")`)));

  // REQ-58, REQ-170, REQ-77, REQ-176: vista Modifiche
  await view("changes");
  check("REQ-58 nella vista Modifiche solo «Filtra», «Raggruppa per cartella», «Espandi tutto» e «Comprimi tutto»", (await js(`[...document.querySelectorAll(".tools button")].filter((b) => !b.hidden).map((b) => b.title).join("|")`)) === "Filtra|Raggruppa per cartella|Espandi tutto|Comprimi tutto");
  // Da qui l'elenco unico: le cartelle hanno la loro prova, group.mjs.
  await tool("btn-group");
  await until(`c.rows().includes("Magazzino")`);
  await tool("btn-expand");
  check("REQ-58 «Espandi tutto» apre gli elenchi degli altri progetti", (await rows()).includes("Altro.cs"));
  await tool("btn-collapse");
  check("REQ-58 «Comprimi tutto» li chiude", !(await rows()).includes("Altro.cs"));
  await act(`c.row("Magazzino").click()`, 150);
  await js(`c.row("Altro.cs").click()`);
  await until(`c.active() === "Altro.cs (modifiche)" && document.getElementById("file").textContent.includes("Altro.cs")`);
  check("REQ-170 il percorso nella barra di stato comincia con l'altro progetto", (await js(`document.querySelector("#file span")?.textContent`)) === "Magazzino", await js(`document.getElementById("file").textContent`));
  check("REQ-176 menu su un file eliminato: «Mostra nella cartella» disattivata", JSON.stringify(await js(`c.menu(c.row("Clienti.cs"))`)) === JSON.stringify(["Scarta modifiche...Ctrl+Alt+Z", "Copia percorso", "Mostra nella cartella (off)", "Mostra cronologia"]));
  await js(`c.closeMenu()`);
  check("REQ-176 «Copia percorso» nella vista Modifiche", (await copied("Clienti.cs")) === join(repo, "Officina.Dati", "Clienti.cs"));
  check("REQ-176 le righe dei progetti non hanno menu", (await js(`c.menu(c.row("Magazzino"))`)).length === 0);
  await js(`document.getElementById("tree").focus()`);
  await js(`c.row("Ordini.cs").click()`);
  await press("ArrowUp");
  await press("Enter");
  await until(`c.active() === "Nuovo.cs (modifiche)"`);
  check("REQ-77 nella vista Modifiche frecce e Invio aprono il confronto", true);
  await js(`document.getElementById("tree").focus()`);
  await press("End");
  const bottom = await js(`c.sel()`);
  await press("Home");
  check("REQ-77 Inizio e Fine nella vista Modifiche", !!bottom && (await js(`c.sel()`)) !== bottom, bottom);
  writeFileSync(join(repo, "Officina.Dati/Nuovo.cs"), "class Nuovo { int esterno; }\n");
  await until(`[...document.querySelectorAll("#editor .cm-line")].some((l) => l.textContent.includes("esterno"))`).catch(() => {});
  check("REQ-168 il confronto aperto si aggiorna quando il file cambia fuori", await js(`[...document.querySelectorAll("#editor .cm-line")].some((l) => l.textContent.includes("esterno"))`));

  // REQ-182: righe cambiate accanto ai file nell'albero, uguali alla vista Modifiche
  const listed = { ordini: await js(`c.counts("Ordini.cs")`), bin: await js(`c.counts("logo.bin")`), lungo: await js(`c.counts(${JSON.stringify(LUNGO)})`) };
  await view("solution");
  await tool("btn-expand");
  await act(`document.getElementById("tree").scrollTop = 0`, 200);
  check("REQ-182 file binario: «binario»", listed.bin === "binario" && (await js(`c.counts("logo.bin")`)) === "binario", JSON.stringify(listed));
  check("REQ-182 cartelle, progetti .NET e file senza modifiche senza numeri", await js(`["Allegati", "Officina.Web", "Componenti", "Riga001.cs", "Officina", "src"].every((n) => c.row(n) && !c.row(n).querySelector(".counts"))`));
  await act(`document.getElementById("tree").scrollTop = 1e6`, 200);
  check("REQ-182 stessi numeri della vista Modifiche, a destra della riga", listed.ordini.startsWith("+") && (await js(`c.counts("Ordini.cs")`)) === listed.ordini && await js(`(() => { const r = c.row("Ordini.cs").getBoundingClientRect(), n = c.row("Ordini.cs").querySelector(".counts").getBoundingClientRect(); return r.right - n.right < 12 && !c.row("Officina.Dati").querySelector(".counts"); })()`), `${listed.ordini} / ${await js(`c.counts("Ordini.cs")`)}`);
  check("REQ-182 colori delle modifiche insieme ai numeri", await js(`c.row(${JSON.stringify(LUNGO)}).classList.contains("added") && c.row("Ordini.cs").classList.contains("modified")`));
  const asideWidth = (await rect("aside")).w;
  await act(`document.querySelector("main").style.setProperty("--column", "200px")`, 200);
  check("REQ-182 colonna stretta: si accorcia il nome, non i numeri", await js(`(() => { const r = c.row(${JSON.stringify(LUNGO)}), l = r.querySelector(".label"), n = r.querySelector(".counts"), t = document.getElementById("tree").getBoundingClientRect();
    return l.scrollWidth > l.clientWidth && n.scrollWidth <= n.clientWidth + 1 && n.getBoundingClientRect().right <= t.right + 1; })()`));
  await js(`document.querySelector("main").style.setProperty("--column", "${asideWidth}px")`);
  writeFileSync(join(repo, "src/Officina.Web/Componenti/Riga400.cs"), "class Riga400 { int nuovo; }\n");
  await until(`c.counts("Riga400.cs") === "+1 -1"`).catch(() => {});
  check("REQ-182 i numeri si aggiornano insieme ai colori", (await js(`c.counts("Riga400.cs")`)) === "+1 -1" && await js(`c.row("Riga400.cs").classList.contains("modified")`), await js(`c.counts("Riga400.cs")`));
  await view("changes");

  // REQ-73, REQ-75, REQ-76: colonna richiudibile
  const width = (await rect("aside")).w;
  await act(`document.getElementById("strip-changes").click()`, 200);
  check("REQ-73 clic sull'icona evidenziata: la colonna si chiude e i file occupano lo spazio", !(await js(`c.visible("tree")`)) && (await rect("#files")).l <= strip.r + 1);
  check("REQ-75 a colonna chiusa il totale è nella barra di stato", (await js(`c.visible("st-changes")`)) && (await js(`document.getElementById("st-changes").textContent`)) === (await js(`document.getElementById("n-changes").textContent`)));
  await act(`document.getElementById("st-changes").click()`, 250);
  check("REQ-75 clic sul totale: colonna aperta sulla vista Modifiche, con la larghezza di prima", (await js(`c.visible("tree")`)) && (await js(`document.querySelector('[data-view="changes"]').classList.contains("on")`)) && (await rect("aside")).w === width);
  await view("folders");
  await view("changes");
  await act(`document.getElementById("strip-project").click()`, 250);
  check("REQ-73 «Progetto» apre l'ultima vista usata tra Soluzione e Cartelle", await js(`document.querySelector('[data-view="folders"]').classList.contains("on") && document.getElementById("strip-project").classList.contains("on")`));
  await view("solution");
  await act(`document.getElementById("strip-project").click()`, 150);
  await openBySearch("Riga222 {", "Riga222.cs");
  check("REQ-76 a colonna chiusa, aprendo un file la colonna resta chiusa", !(await js(`c.visible("tree")`)) && (await js(`localStorage.getItem("colonna-chiusa")`)) === "1");
  await act(`document.getElementById("strip-project").click()`, 300);
  check("REQ-76 riaprendo la colonna il file è evidenziato", (await js(`c.sel()`)) === "Riga222.cs" && await js(`c.selShown()`));

  // REQ-74: Alt+1
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await press("1", { alt: true });
  check("REQ-74 Alt+1 con lo stato attivo altrove lo porta nell'albero", (await js(`c.focused()`)) === "tree");
  await press("1", { alt: true });
  check("REQ-74 Alt+1 nell'albero chiude la colonna e torna al file", !(await js(`c.visible("tree")`)) && await js(`c.inEditor()`));
  await view("changes").catch(() => {});
  await press("1", { alt: true });
  check("REQ-74 Alt+1 a colonna chiusa la apre sulla vista Progetto con lo stato attivo nell'albero", (await js(`c.visible("tree")`)) && (await js(`c.focused()`)) === "tree" && await js(`document.getElementById("strip-project").classList.contains("on")`));

  // REQ-78: Tab tra i pulsanti, il filtro e l'albero
  await tool("btn-filter");
  await js(`document.querySelector('[data-view="solution"]').focus()`);
  const order = [];
  for (let i = 0; i < 10; i++) {
    await press("Tab");
    order.push(await js(`c.focused()`));
  }
  check("REQ-78 Tab passa per pulsanti, campo del filtro e albero", order.join(",") === "folders,changes,btn-all,btn-filter,btn-locate,btn-expand,btn-collapse,filter-text,filter-close,tree", order.join(","));
  await press("Tab", { shift: true });
  check("REQ-78 Maiusc+Tab torna indietro", (await js(`c.focused()`)) === "filter-close");
  await js(`document.getElementById("filter-close").click()`);
  await js(`document.getElementById("btn-all").focus()`);
  await press(" ");
  check("REQ-78 Spazio attiva il pulsante", await js(`document.getElementById("btn-all").classList.contains("on")`));
  await press("Enter");
  check("REQ-78 Invio attiva il pulsante", !(await js(`document.getElementById("btn-all").classList.contains("on")`)));

  // REQ-59: colonna stretta
  const bar = () => js(`(() => { const v = document.querySelector(".views").getBoundingClientRect(), t = document.querySelector(".tools").getBoundingClientRect(), a = document.querySelector(".toolbar").getBoundingClientRect();
    const whole = [...document.querySelectorAll(".views button")].every((b) => b.scrollWidth <= b.clientWidth + 1 && b.getBoundingClientRect().right <= a.right + 1);
    return { second: t.top >= v.bottom - 1, right: Math.abs(t.right - (a.right - 6)) <= 2, whole, one: Math.abs(t.top - v.top) < 2 }; })()`);
  await act(`document.querySelector("main").style.setProperty("--column", "700px")`, 200);
  const wide = await bar();
  await act(`document.querySelector("main").style.setProperty("--column", "200px")`, 200);
  const narrow = await bar();
  check("REQ-59 colonna stretta: icone su una seconda riga a destra, viste intere", wide.one && narrow.second && narrow.right && narrow.whole, JSON.stringify({ wide, narrow }));
  await js(`document.querySelector("main").style.setProperty("--column", "${width}px")`);

  // REQ-15, REQ-181: menu dei progetti e ricerca nei recenti
  await js(`document.getElementById("btn-project").click()`);
  await until(`!!document.querySelector("#projects:popover-open .project")`);
  const items = await js(`[...document.getElementById("projects").children].map((e) => e.tagName === "INPUT" ? "casella" : e.querySelector?.(".name")?.textContent ?? e.textContent)`);
  check("REQ-15 ordine: apri, progetto aperto, recenti", items.slice(0, 2).join("|") === "casella|Apri...", items.join("|"));
  check("REQ-181 casella di ricerca già attiva e prima voce scelta", (await js(`document.activeElement.className`)) === "find" && (await js(`document.querySelector("#projects button.sel .name")?.textContent`)) === "Officina");
  await type("magaz COLONNA");
  check("REQ-181 restano i progetti con tutte le parole, nel nome o nel percorso", JSON.stringify(await js(`[...document.querySelectorAll("#projects button.project .name")].map((n) => n.textContent)`)) === JSON.stringify(["Magazzino"]));
  await type(" zzz");
  check("REQ-181 nessun progetto: «Nessun progetto trovato»", (await js(`document.querySelector("#projects .empty")?.textContent`)) === "Nessun progetto trovato");
  await press("Escape");
  check("REQ-181 Esc chiude l'elenco", !(await js(`document.getElementById("projects").matches(":popover-open")`)));
  await js(`document.getElementById("btn-project").click()`);
  await until(`document.getElementById("projects").matches(":popover-open")`);
  check("REQ-181 riaprendo l'elenco la casella è vuota", (await js(`document.querySelector("#projects .find").value`)) === "");
  await type("o");
  for (const k of ["ArrowDown", "ArrowDown", "ArrowUp"]) await press(k);
  check("REQ-181 frecce scelgono la voce", (await js(`document.querySelector("#projects button.sel .name")?.textContent`)) === "Magazzino");
  await press("Enter");
  await until(`document.querySelector(".tab.on .name")?.textContent === "Magazzino"`);
  check("REQ-181 Invio apre il progetto scelto", true);

  // REQ-180: pulsante menu
  const mb = await rect("#btn-menu");
  check("REQ-180 pulsante menu all'inizio della riga, prima delle schede", mb.r <= (await rect("#tabs")).l && (await js(`document.querySelector("header").firstElementChild.id`)) === "btn-menu" && (await js(`document.getElementById("btn-menu").title`)) === "Menu");
  await js(`document.getElementById("btn-menu").click()`);
  const labels = await js(`[...document.querySelectorAll("#menu button")].map((b) => [b.firstChild.textContent, b.lastChild.textContent, b.disabled])`);
  check("REQ-180 voci e scorciatoie del menu", labels.map((l) => l[0] + (l[1] ? ` ${l[1]}` : "")).join("|") === "Apri... Ctrl+O|Chiudi scheda Ctrl+W|Riapri scheda chiusa Ctrl+Shift+T|Chiudi progetto|Esci", JSON.stringify(labels));
  check("REQ-180 con due schede «Chiudi progetto» è attiva", labels[3][2] === false);
  await press("Escape");
  check("REQ-180 Esc chiude il menu", !(await js(`document.getElementById("menu").matches(":popover-open")`)));
  await js(`document.getElementById("btn-menu").click()`);
  for (const type of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type, x: 900, y: 500, button: "left", clickCount: 1 });
  check("REQ-180 un clic fuori chiude il menu", !(await js(`document.getElementById("menu").matches(":popover-open")`)));
  await act(`document.getElementById("btn-menu").click(); [...document.querySelectorAll("#menubar button")].find((b) => b.textContent === "Progetti recenti").click()`, 300);
  check("REQ-180 «Progetti recenti» apre l'elenco dei recenti con la ricerca", (await js(`document.getElementById("projects").matches(":popover-open")`)) && (await js(`document.activeElement.className`)) === "find");
  await press("Escape");
  await act(`document.getElementById("btn-menu").click(); [...document.querySelectorAll("#menubar button")].find((b) => b.textContent === "Cerca").click(); c.pick("Cerca nei file")`, 200);
  check("REQ-180 «Cerca nei file» apre la ricerca", await js(`document.getElementById("search").open`));
  await js(`document.getElementById("search").close()`);

  // REQ-178: menu sulle schede dei progetti
  const tabMenu = (name) => js(`c.menu([...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes(${JSON.stringify(name)})))`);
  check("REQ-178 voci del menu della scheda del progetto", JSON.stringify(await tabMenu("Officina")) === JSON.stringify(["Copia percorso", "Mostra nella cartella", "Chiudi le altre"]));
  await act(`c.pick("Copia percorso")`, 100);
  check("REQ-178 «Copia percorso» copia il file della soluzione", (await js(`c.copied`)) === sln, await js(`c.copied`));

  // REQ-167: progetto non sotto Git
  await js(`document.getElementById("btn-project").click()`);
  await until(`document.getElementById("projects").matches(":popover-open")`);
  await type("bozze");
  await press("Enter");
  await until(`document.querySelector(".tab.on .name")?.textContent === "Bozze"`);
  await view("changes");
  await until(`c.rows()[0] === "Il progetto non è sotto Git"`).catch(() => {});
  check("REQ-167 il progetto non è sotto Git", (await rows())[0] === "Il progetto non è sotto Git", (await rows()).join(","));

  // REQ-65: cambiando progetto il filtro si chiude
  await tool("btn-filter");
  await type("appunti");
  await js(`[...document.querySelectorAll("#tabs .tab")].find((t) => t.textContent.includes("Officina")).click()`);
  await until(`document.querySelector(".tab.on .name")?.textContent === "Officina"`);
  await sleep(300);
  check("REQ-65 cambiando progetto il filtro si chiude", !(await js(`c.visible("filter")`)) && (await js(`c.total()`)) > 3);

  // REQ-178 «Chiudi le altre», poi REQ-180 «Chiudi progetto» disattivata con una sola scheda
  await tabMenu("Magazzino");
  await js(`c.pick("Chiudi le altre")`);
  await until(`!!document.querySelector("dialog.confirm[open]")`);
  await js(`document.querySelector("dialog.confirm .primary").click()`);
  await until(`document.querySelectorAll("#tabs .tab").length === 1`).catch(() => {});
  check("REQ-178 «Chiudi le altre» lascia solo la scheda scelta, attiva", JSON.stringify(await js(`c.tabs()`)) === JSON.stringify(["Magazzino"]) && (await js(`document.querySelector(".tab.on .name").textContent`)) === "Magazzino", (await js(`c.tabs()`)).join(","));
  check("REQ-178 con una sola scheda «Chiudi le altre» è disattivata", (await tabMenu("Magazzino")).includes("Chiudi le altre (off)"));
  await js(`c.closeMenu()`);
  await js(`document.getElementById("btn-menu").click()`);
  check("REQ-180 con una sola scheda «Chiudi progetto» è disattivata", await js(`[...document.querySelectorAll("#menu button")].find((b) => b.textContent.startsWith("Chiudi progetto")).disabled`));
  await js(`c.closeMenu()`);
  await act(`document.querySelector("#strip button.on").click()`, 200);
  const closing = closes();
  void js(`document.getElementById("btn-menu").click(); c.pick("Esci")`).catch(() => {});
  check("REQ-180 «Esci» chiude Fantino", await closing);
}

create();
await launchApp({ repo, out: base, recent, data }, steps);
// REQ-76: la colonna chiusa resta chiusa riaprendo Fantino. REQ-167: senza Git nel PATH.
const path = process.env.PATH;
process.env.PATH = [join(process.env.SystemRoot ?? "C:\\Windows", "System32"), process.env.SystemRoot ?? "C:\\Windows"].join(";");
await launchApp({ repo: other, out: base, recent, data }, async ({ js, until }) => {
  await js(HELPERS);
  await until(`c.rows().length >= 1`);
  check("REQ-76 lo stato della colonna resta riaprendo Fantino", !(await js(`c.visible("tree")`)));
  await js(`document.getElementById("strip-changes").click()`);
  await until(`c.rows()[0] === "Git non è installato o non si trova"`).catch(() => {});
  check("REQ-167 Git non installato o non trovato", (await js(`c.rows()[0]`)) === "Git non è installato o non si trova", await js(`c.rows().join(",")`));
});
process.env.PATH = path;

// WebView2 può tenere ancora per poco i suoi file: la cartella temporanea si toglie appena possibile.
for (let i = 0; i < 20; i++) try { rmSync(base, { recursive: true, force: true }); break; } catch { await sleep(500); }
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
