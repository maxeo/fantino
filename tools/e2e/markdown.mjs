// Prova dal vivo colori di TypeScript, Python e Markdown e l'anteprima Markdown, con un documento malevolo,
// su un progetto finto creato in una cartella temporanea (solo Windows). Il browser non si apre: la pagina lo simula.
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/markdown.mjs
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-markdown-"));
const repo = join(base, "Negozio");
const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64");
const files = {
  "README.md": [
    "# Titolo principale", "", "Testo con **grassetto**, *corsivo*, ~~barrato~~ e `codice`.", "", "- uno", "- due", "", "1. primo", "2. secondo", "",
    "- [x] fatto", "- [ ] da fare", "", "| Nome | Valore |", "|:-----|------:|", "| a | 1 |", "", "> citazione", "", "---", "",
    "```csharp", "public class Ordine { private int _conta; }", "```", "", "```sconosciuto", "testo qualsiasi", "```", "",
    "[Vai alla sezione](#seconda-parte) [Apri guida](docs/guida.md) [Manca](docs/manca.md) [Sito](https://example.com/pagina)", "",
    "[Script](javascript:alert(1)) [Posta](mailto:qualcuno@example.com)", "",
    "![Logo](img/logo.png) ![Assente](img/assente.png) ![Remota](https://example.com/remota.png)", "",
    ...Array.from({ length: 60 }, (_, i) => `Riga di riempimento ${i + 1}.`), "", "## Seconda parte", "", "Fine.", "",
  ].join("\n"),
  "docs/guida.md": "# Guida\n\n![Logo relativo](../img/logo.png)\n\n[Torna](../README.md)\n",
  "img/logo.png": PNG,
  "vuoto.md": "",
  "casi.md": [
    "| A | B | C |", "|---|---|---|", "| | a\\|b | `c\\|d` |", "",
    "- voce", "  - figlia", "", "  ```cs", "  int x;", "  int y;", "  ```", "",
    "[Esterno](uscita/privato.txt) [Guida][id] e <b>testo</b>  ", "su due righe", "", "[id]: docs/guida.md",
  ].join("\n"),
  "righe.md": "- voce\n".repeat(40000),
  "tabella.md": "|A|B|\n|-|-|\n" + "|1|2|\n".repeat(16000),
  "url.md": "https://example.com/" + ")".repeat(20000),
  "largo.md": `# Larga\n\n|Nome|Descrizione|\n|----|${"-".repeat(700)}|\n|Uno|Due|\n\n![incorporata](data:image/png;base64,${"iVBOR+/w".repeat(8000)})\n`,
  "profondo.md": "> ".repeat(12000) + "fondo",
  "esteso.md": "<table><tr><td colspan=1000 rowspan=1000>x</td></tr></table>",
  "manuale.md": Array.from({ length: 250 }, (_, i) => [
    `## Capitolo ${i}`, "", "Per configurare il servizio, aprire **Impostazioni** e scegliere il profilo.",
    "Verificare il percorso indicato nella sezione [Guida](docs/guida.md).", "",
    "- Scegliere la cartella", "- Salvare le modifiche", "", "```cs", `int totale = ${i};`, "```", "",
  ].join("\n")).join("\n"),
  // REQ-115: un blocco per ogni linguaggio elencato, con una parola che il linguaggio colora.
  "linguaggi.md": [
    ["csharp", "public class A {}"], ["cs", "public class B {}"], ["razor", "@code { int x; }"], ["json", '{ "a": 1 }'], ["xml", "<a b=\"c\"/>"],
    ["html", "<p class=\"x\">t</p>"], ["css", "a { color: red; }"], ["js", "const a = 1;"], ["ts", "let a: number = 1;"],
    ["powershell", "$a = Get-Item 'x'"], ["python", "def f(): pass"], ["yaml", "chiave: valore"], ["sh", "echo \"ciao\""],
  ].map(([l, c]) => "```" + l + "\n" + c + "\n```").join("\n\n"),
  "lungo.md": Array.from({ length: 4000 }, (_, i) => `## Parte ${i}\n\nTesto **numero** ${i} con [collegamento](#parte-${i}).\n`).join("\n"),
  "codice.ts": "interface Ordine { conta: number }\nconst x: Ordine = { conta: 1 };\n",
  "script.py": "def somma(a, b):\n    return a + b  # commento\n",
  // REQ-127: niente di questo deve eseguire codice, caricare risorse o far navigare la finestra.
  "malevolo.md": [
    "# Documento malevolo", "",
    "<script>window.__pwned = 1</script>",
    "<img src=x onerror=\"window.__pwned = 2\">",
    "<img src=\"https://example.com/traccia.png\" srcset=\"https://example.com/a.png 2x\">",
    "<iframe src=\"https://example.com\"></iframe><object data=\"https://example.com/x\"></object><embed src=\"https://example.com/y\">",
    "<form action=\"https://example.com\"><input name=q value=x><button>Invia</button></form>",
    "<svg onload=\"window.__pwned = 3\"><image href=\"https://example.com/svg.png\"/></svg>",
    "<p style=\"background:url(https://example.com/sfondo.png)\" onclick=\"window.__pwned = 4\" id=\"status\" class=\"ftab on\">stile</p>",
    "<a href=\"javascript:window.__pwned = 5\" id=\"file\">collegamento cattivo</a> <a href=\"https://example.com\" target=\"_blank\">nuova finestra</a>",
    "<meta http-equiv=\"refresh\" content=\"0;url=https://example.com\"><link rel=\"preload\" href=\"https://example.com/p.css\" as=\"style\"><base href=\"https://example.com/\">",
    "<video poster=\"https://example.com/poster.png\" src=\"https://example.com/v.mp4\"></video><audio src=\"https://example.com/a.mp3\" autoplay></audio>",
    "<style>@import url(https://example.com/s.css); body { display: none }</style>",
    "<details open><summary>Dettagli</summary><b>grassetto</b> <kbd>Ctrl</kbd></details>",
    "", "[file locale](file:///C:/Windows/win.ini) [dati](data:text/html,ciao) ![Dati](data:image/png;base64,AAAA) ![Fuori](../../segreto.png)", "",
  ].join("\n"),
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(repo, p, ".."), { recursive: true });
  writeFileSync(join(repo, p), t);
}
writeFileSync(join(base, "segreto.png"), PNG);
const outsideDir = join(base, "esterno");
mkdirSync(outsideDir);
writeFileSync(join(outsideDir, "privato.txt"), "esterno");
symlinkSync(outsideDir, join(repo, "uscita"), "junction");

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await launchApp({ repo, out: process.env.FANTINO_SHOTS ?? base, data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot, text, listen, ram }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  // Richieste di rete verso l'esterno: non ce ne deve essere nessuna.
  const outside = [];
  listen((e) => {
    const url = e.params?.request?.url;
    if (e.method === "Network.requestWillBeSent" && url && !/^(blob:|data:|https?:\/\/(ipc|tauri)\.localhost)/.test(url)) outside.push(url);
  });
  await cdp("Network.enable");
  await js(`
    window.__opened = [];
    window.__violations = [];
    document.addEventListener("securitypolicyviolation", (e) => window.__violations.push(e.violatedDirective + " " + e.blockedURI + " " + e.sourceFile + ":" + e.lineNumber));
    // I comandi passano da fetch: «open_url» si ferma qui e il browser vero non si apre.
    const original = window.fetch;
    window.fetch = (url, init) => {
      if (!String(url).endsWith("/open_url")) return original(url, init);
      window.__opened.push(JSON.parse(init.body).url);
      return Promise.resolve(new Response("null", { headers: { "Tauri-Response": "ok", "Content-Type": "application/json" } }));
    };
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
        await t.expand();
        document.querySelector("#tree .row[data-path='" + p + "']").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      },
      /** Colore calcolato del testo \`word\` nella riga dell'editor che lo contiene. */
      color(word) {
        const w = document.createTreeWalker(document.querySelector("#editor .cm-content"), NodeFilter.SHOW_TEXT);
        for (let n; (n = w.nextNode()); ) if (n.data.includes(word)) return getComputedStyle(n.parentElement).color;
        return "";
      },
      body: () => document.querySelector("#mdpreview .md-body"),
      link: (text) => [...document.querySelectorAll("#mdpreview .md-link")].find((a) => a.textContent === text),
    };`);
  // Verifica il percorso IPC con un valore non apribile prima di simulare i clic.
  await js(`window.__TAURI_INTERNALS__.invoke("open_url", { url: "prova" })`);
  if (!(await js(`window.__opened.length === 1 && window.__opened.pop() === "prova"`))) throw new Error("Simulazione non attiva");
  const active = (name) => `document.querySelector(".ftab.on .name")?.textContent === ${JSON.stringify(name)}`;
  const ORANGE = "rgb(204, 120, 50)";

  // REQ-114: TypeScript con la sua sintassi e Python
  await js(`t.open("codice.ts")`);
  await until(active("codice.ts"));
  await sleep(150);
  check("REQ-114 TypeScript: «interface» è una parola chiave", (await js(`t.color("interface")`)) === ORANGE, await js(`t.color("interface")`));
  check("REQ-114 TypeScript: il tipo «number» è colorato", (await js(`t.color("number")`)) === ORANGE, await js(`t.color("number")`));
  await js(`t.open("script.py")`);
  await until(active("script.py"));
  await sleep(150);
  check("REQ-114 Python: «def» è una parola chiave", (await js(`t.color("def")`)) === ORANGE, await js(`t.color("def")`));
  check("REQ-114 Python: commento grigio", (await js(`t.color("# commento")`)) === "rgb(138, 138, 138)", await js(`t.color("# commento")`));
  check("i file Python e TypeScript non mostrano l'anteprima", await js(`document.getElementById("mdmodes")?.hidden !== false`));

  // REQ-119, REQ-120: un file Markdown si apre con testo e anteprima affiancati
  const before = await ram();
  await js(`t.open("README.md")`);
  await until(active("README.md"));
  await until(`!!t.body()?.querySelector("h1")`);
  await sleep(200);
  check("REQ-119 tre pulsanti delle modalità", (await js(`[...document.querySelectorAll("#mdmodes button")].map((b) => b.title).join("|")`)) === "Solo testo|Testo e anteprima|Solo anteprima");
  check("REQ-120 si apre in «Testo e anteprima»", await js(`document.querySelector("#mdmodes button.on").dataset.mode === "split" && !document.getElementById("editor").hidden && !document.getElementById("mdpreview").hidden`));
  check("REQ-119 testo a sinistra e anteprima a destra", await js(`document.getElementById("editor").getBoundingClientRect().right <= document.getElementById("mdpreview").getBoundingClientRect().left + 1`));
  await shot("markdown-affiancato");

  // REQ-115, REQ-118: colori del Markdown, anche nei blocchi di codice
  check("REQ-115 titolo colorato", (await js(`t.color("Titolo principale")`)) === ORANGE, await js(`t.color("Titolo principale")`));
  check("REQ-115 grassetto", (await js(`getComputedStyle([...document.querySelectorAll("#editor .cm-line span")].find((s) => s.textContent === "grassetto")).fontWeight`)) >= 600);
  check("REQ-115 blocco csharp colorato come C#", (await js(`t.color("public")`)) === ORANGE, await js(`t.color("public")`));
  check("REQ-115 blocco sconosciuto di un solo colore diverso dal testo", (await js(`t.color("testo qualsiasi")`)) === "rgb(214, 191, 85)", await js(`t.color("testo qualsiasi")`));
  check("REQ-115 collegamento colorato", (await js(`t.color("Apri guida")`)) === "rgb(88, 157, 246)", await js(`t.color("Apri guida")`));

  // REQ-122: elementi dell'anteprima
  const has = (sel) => js(`!!t.body().querySelector(${JSON.stringify(sel)})`);
  check("REQ-122 titoli, grassetto, corsivo, barrato", (await has("h1")) && (await has("h2")) && (await has("strong")) && (await has("em")) && (await has("del")));
  check("REQ-122 elenchi puntati e numerati", (await has("ul > li")) && (await has("ol > li")));
  check("REQ-122 lista di controllo", (await js(`t.body().querySelectorAll(".md-check").length === 2 && t.body().querySelectorAll(".md-check.on").length === 1`)));
  check("REQ-122 tabella con allineamento", (await js(`t.body().querySelector("table td:last-child")?.getAttribute("align") === "right"`)));
  check("REQ-122 citazione, riga orizzontale, codice in linea", (await has("blockquote")) && (await has("hr")) && (await has("p > code")));
  check("REQ-122 blocco di codice colorato", (await js(`[...t.body().querySelectorAll("pre code.md-lang span")].some((s) => s.textContent === "public" && getComputedStyle(s).color === "${ORANGE}")`)));
  check("REQ-122 blocco sconosciuto di un solo colore", (await js(`(() => { const c = [...t.body().querySelectorAll("pre code")].find((c) => c.textContent === "testo qualsiasi"); return !!c && !c.querySelector("span") && getComputedStyle(c).color === "rgb(214, 191, 85)"; })()`)));

  // REQ-123, REQ-124: immagini
  await until(`!!t.body().querySelector(".md-img img")`);
  check("REQ-123 immagine del progetto mostrata", await js(`t.body().querySelector(".md-img img").src.startsWith("blob:") && t.body().querySelector(".md-img img").naturalWidth === 1`));
  check("REQ-123 immagine mancante", (await js(`[...t.body().querySelectorAll(".md-img.missing")].map((e) => e.textContent).join("|")`)).includes("AssenteImmagine non trovata: img/assente.png"));
  check("REQ-124 immagine remota non scaricata: testo alternativo e indirizzo", (await js(`[...t.body().querySelectorAll(".md-img.missing")].map((e) => e.textContent).join("|")`)).includes("Remotahttps://example.com/remota.png"));

  // REQ-121: l'anteprima segue il testo non salvato
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await key("End", { ctrl: true });
  await type("\nParagrafo **scritto adesso**\n");
  await until(`t.body().textContent.includes("Paragrafo scritto adesso")`);
  check("REQ-121 l'anteprima mostra il testo appena scritto", true);
  await type("### Titolo scritto\n");
  await sleep(100);
  check("REQ-118 il titolo scritto si colora subito", (await js(`t.color("Titolo scritto")`)) === ORANGE, await js(`t.color("Titolo scritto")`));

  // REQ-125: collegamenti a titoli e file
  await js(`document.getElementById("mdpreview").scrollTop = 0`);
  await js(`t.link("Vai alla sezione").click()`);
  await sleep(100);
  check("REQ-125 #sezione porta al titolo", (await js(`document.getElementById("mdpreview").scrollTop`)) > 200);
  const top = await js(`document.getElementById("mdpreview").scrollTop`);
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await type("Riga aggiunta");
  await until(`t.body().textContent.includes("Riga aggiunta")`);
  check("REQ-121 aggiornando l'anteprima resta la posizione di scorrimento", Math.abs((await js(`document.getElementById("mdpreview").scrollTop`)) - top) < 2);
  await js(`t.link("Manca").click()`);
  await until(`document.getElementById("status").textContent.includes("File non trovato")`);
  check("REQ-125 file mancante", (await text("#status")) === "File non trovato: docs/manca.md", await text("#status"));
  // REQ-126: siti nel browser, con l'indirizzo nel suggerimento
  check("REQ-126 il suggerimento mostra l'indirizzo", (await js(`t.link("Sito").title`)) === "https://example.com/pagina");
  check("REQ-127 nessun collegamento ha un href", await js(`!document.querySelector("#mdpreview [href]")`));
  await js(`t.link("Sito").click(); t.link("Posta").click(); t.link("Script").click()`);
  await sleep(200);
  check("REQ-126 il sito va al browser del sistema", (await js(`window.__opened.join("|")`)) === "https://example.com/pagina|mailto:qualcuno@example.com", await js(`window.__opened.join("|")`));
  check("REQ-126 javascript: non si apre", (await text("#status")).startsWith("Collegamento non supportato"), await text("#status"));
  check("REQ-126 la finestra resta su Fantino", await js(`/^(tauri\.)?localhost$/.test(location.hostname)`));

  // REQ-11, REQ-129: si seleziona e si copia, non si modifica
  await js(`Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (s) => { window.__copied = s; } } })`);
  const menu = async () => {
    await js(`document.querySelector("#mdpreview h1").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 900, clientY: 200 }))`);
    return js(`[...document.querySelectorAll("#menu button")].map((b) => b.textContent + (b.disabled ? "-" : "+")).join("|")`);
  };
  check("REQ-11 menu dell'anteprima senza selezione", (await menu()) === "TagliaCtrl+X-|CopiaCtrl+C-|IncollaCtrl+V-|Seleziona tuttoCtrl+A+", await menu());
  await key("Escape");
  await js(`getSelection().selectAllChildren(document.querySelector("#mdpreview h1"))`);
  check("REQ-129 con il testo selezionato si può copiare", (await menu()) === "TagliaCtrl+X-|CopiaCtrl+C+|IncollaCtrl+V-|Seleziona tuttoCtrl+A+", await menu());
  check("REQ-136 nell'anteprima il clic destro non offre il blame", !(await menu()).includes("blame"));
  await js(`document.querySelectorAll("#menu button")[1].click()`);
  await sleep(100);
  check("REQ-129 Copia copia il testo selezionato", (await js(`window.__copied`)) === "Titolo principale", await js(`window.__copied`));
  check("REQ-129 l'anteprima non si modifica", await js(`!document.querySelector("#mdpreview [contenteditable]") && !document.getElementById("mdpreview").isContentEditable`));
  await js(`Object.defineProperty(navigator, "clipboard", { configurable: true, value: {
    readText: () => new Promise(resolve => { window.completePaste = resolve; })
  } });
  const content = document.querySelector("#editor .cm-content");
  content.focus();
  content.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 550, clientY: 300 }));
  document.querySelectorAll("#menu button")[2].click()`);

  // REQ-119, REQ-120: modalità per scheda
  await js(`document.querySelector("#mdmodes button[data-mode=preview]").click()`);
  check("REQ-119 «Solo anteprima» nasconde il testo", await js(`document.getElementById("editor").hidden && !document.getElementById("mdpreview").hidden`));
  await js(`window.completePaste("INCOLLA TARDIVO"); delete navigator.clipboard`);
  await sleep(350);
  check("REQ-129 incolla in ritardo ignorato con editor nascosto", await js(`!t.body().textContent.includes("INCOLLA TARDIVO")`));
  await shot("markdown-solo-anteprima");
  await key("a", { ctrl: true });
  check("REQ-129 Ctrl+A seleziona solo l'anteprima", await js(`getSelection().containsNode(t.body().querySelector("h1"), true) && !getSelection().containsNode(document.querySelector("footer"), true)`));
  await type("NON SCRIVERE");
  await key("z", { ctrl: true });
  await key("s", { ctrl: true });
  await sleep(350);
  const saved = readFileSync(join(repo, "README.md"), "utf8");
  check("REQ-94 Ctrl+S salva il testo lasciato nell’editor", saved.includes("Riga aggiunta") && !saved.includes("NON SCRIVERE"));
  check("REQ-129 la digitazione e Ctrl+Z non modificano il testo nascosto", await js(`!t.body().textContent.includes("NON SCRIVERE") && t.body().textContent.includes("Riga aggiunta")`));
  await key("f", { ctrl: true });
  await until(`document.querySelector(".cm-find input")?.offsetWidth > 0`);
  await key("Escape");
  await until(`!document.querySelector(".cm-find")`);
  check("REQ-109 Ctrl+F mostra la ricerca ed Esc ripristina la modalità", await js(`document.getElementById("editor").hidden && document.activeElement.id === "mdpreview"`));
  await js(`document.querySelector("#mdmodes button[data-mode=split]").click(); document.querySelector("#editor .cm-scroller").scrollTop = 500`);
  await sleep(200);
  await js(`document.querySelector("#mdmodes button[data-mode=preview]").click()`);
  await js(`t.link("Apri guida").click()`);
  await until(active("guida.md"));
  check("REQ-125 il collegamento apre il file in una scheda", true);
  await until(`document.querySelector("#tree .row.sel")?.dataset.path === "docs/guida.md"`);
  check("REQ-48 l'albero evidenzia il file aperto dal collegamento", true);
  check("REQ-120 l'altro file si apre in «Testo e anteprima»", await js(`document.querySelector("#mdmodes button.on").dataset.mode === "split"`));
  await until(`!!t.body()?.querySelector(".md-img img")`);
  check("REQ-123 immagine relativa al documento (../img)", true);
  await js(`window.revoked = []; const revoke = URL.revokeObjectURL;
    URL.revokeObjectURL = url => { window.revoked.push(url); revoke.call(URL, url); };
    window.imageUrl = t.body().querySelector("img").src;
    document.querySelector("#mdmodes button[data-mode=text]").click()`);
  check("REQ-119 Solo testo libera le immagini", await js(`window.revoked.includes(window.imageUrl) && !t.body().firstChild`));
  check("REQ-119 «Solo testo» nasconde l'anteprima", await js(`!document.getElementById("editor").hidden && document.getElementById("mdpreview").hidden`));
  await js(`[...document.querySelectorAll(".ftab")].find((e) => e.textContent.includes("README.md")).click()`);
  await until(active("README.md"));
  check("REQ-120 tornando sulla scheda la modalità resta", await js(`document.querySelector("#mdmodes button.on").dataset.mode === "preview" && document.getElementById("editor").hidden`));
  await sleep(200);
  await js(`document.querySelector("#mdmodes button[data-mode=split]").click()`);
  await sleep(200);
  check("REQ-83 scorrimento del testo dopo Solo anteprima", await js(`Math.abs(document.querySelector("#editor .cm-scroller").scrollTop - 500) < 3`));
  await js(`document.querySelector("#mdmodes button[data-mode=preview]").click()`);
  await js(`[...document.querySelectorAll(".ftab")].find((e) => e.textContent.includes("guida.md")).click()`);
  await until(active("guida.md"));
  check("REQ-120 ogni scheda ha la sua modalità", await js(`document.querySelector("#mdmodes button.on").dataset.mode === "text"`));
  await js(`t.open("codice.ts")`);
  await until(active("codice.ts"));
  check("un file non Markdown torna senza anteprima", await js(`document.getElementById("mdmodes").hidden && document.getElementById("mdpreview").hidden && !document.getElementById("editor").hidden`));

  // REQ-115, REQ-122: ogni linguaggio elencato colora il suo blocco, nell'editor e nell'anteprima
  await js(`t.open("linguaggi.md")`);
  await until(active("linguaggi.md"));
  await until(`t.body()?.querySelectorAll("pre code").length === 13`);
  await sleep(300);
  const plain = await js(`[...t.body().querySelectorAll("pre code")].filter((c) => !c.querySelector("span")).map((c) => c.textContent).join(" | ")`);
  check("REQ-122 tutti i linguaggi elencati colorati nell'anteprima", plain === "", plain);
  const uncolored = await js(`[...document.querySelectorAll("#editor .cm-line")].filter((l) => l.textContent && !l.textContent.startsWith("\x60\x60\x60") && !l.querySelector("span")).map((l) => l.textContent).join(" | ")`);
  check("REQ-115 tutti i linguaggi elencati colorati nell'editor", uncolored === "", uncolored);

  // REQ-128
  await js(`t.open("vuoto.md")`);
  await until(active("vuoto.md"));
  await until(`t.body()?.textContent === "Documento vuoto"`);
  check("REQ-128 documento vuoto", true);

  // REQ-127: documento malevolo
  await js(`t.open("malevolo.md")`);
  await until(active("malevolo.md"));
  await until(`!!t.body()?.querySelector("details")`);
  await sleep(800);
  await shot("markdown-malevolo");
  const bad = await js(`(() => {
    const b = t.body();
    const found = [];
    for (const e of b.querySelectorAll("*")) {
      if (/^(script|style|iframe|object|embed|form|input|button|svg|image|meta|link|base|video|audio|textarea|select)$/i.test(e.localName)) found.push(e.localName);
      for (const a of e.attributes) {
        if (/^on|^(id|name|href|srcset|action|formaction|poster|background|target|class)$/i.test(a.name) && !(a.name === "class" && /^(md-|on$)/.test(a.value))) found.push(e.localName + "[" + a.name + "]");
        if (a.name === "src" && !a.value.startsWith("blob:")) found.push("src " + a.value);
        if (a.name === "style" && /url|expression|import/i.test(a.value)) found.push("style " + a.value);
      }
    }
    return found.join(", ");
  })()`);
  check("REQ-127 solo elementi e attributi ammessi", bad === "", bad);
  check("REQ-127 l'HTML ammesso è mostrato formattato", await js(`!!t.body().querySelector("details[open] summary") && !!t.body().querySelector("kbd") && !!t.body().querySelector("b")`));
  check("REQ-127 nessun codice eseguito", (await js(`String(window.__pwned)`)) === "undefined", await js(`String(window.__pwned)`));
  check("REQ-127 gli id del documento non coprono quelli del programma", await js(`document.getElementById("status").closest("footer") !== null && document.getElementById("file").closest("footer") !== null`));
  check("REQ-127 la pagina resta visibile", await js(`getComputedStyle(document.body).display !== "none"`));
  check("REQ-127 file:, data: e percorsi fuori dal progetto non mostrati", (await js(`[...t.body().querySelectorAll(".md-img.missing")].map((e) => e.textContent).join("|")`)).includes("Immagine non trovata: ../../segreto.png"));
  await js(`t.link("collegamento cattivo").click(); t.link("nuova finestra").click(); t.link("file locale").click(); t.link("dati").click()`);
  await sleep(300);
  check("REQ-127 javascript:, file: e data: non si aprono", (await js(`window.__opened.join("|")`)) === "https://example.com/pagina|mailto:qualcuno@example.com|https://example.com/", await js(`window.__opened.join("|")`));
  check("REQ-127 nessuna navigazione della finestra", await js(`/^(tauri\.)?localhost$/.test(location.hostname) && String(window.__pwned) === "undefined"`));
  check("REQ-124 REQ-127 nessuna richiesta verso Internet", outside.length === 0, outside.join(", "));
  // Il documento inerte segnala il <base> rifiutato dalla politica dei contenuti: nella pagina non arriva.
  const violations = await js(`window.__violations.filter((v) => !v.startsWith("base-uri ")).join(", ")`);
  check("nessuna violazione della politica dei contenuti", violations === "", violations);
  // Anche chiedendolo direttamente alla pagina, la finestra non va altrove e non se ne apre un'altra.
  await js(`window.open("https://example.com/nuova"); location.href = "https://example.com/via";`).catch(() => {});
  await sleep(1000);
  check("la finestra non naviga e non apre finestre", await js(`/^(tauri\.)?localhost$/.test(location.hostname) && !!document.getElementById("status")`).catch(() => false));

  await js(`t.open("casi.md")`);
  await until(`!!t.body().querySelector("td")`);
  check("REQ-122 celle vuote e barre protette", await js(`[...t.body().querySelectorAll("td")].map(c => c.textContent).join(";") === ";a|b;c|d"`));
  check("REQ-122 elenchi annidati, codice, riferimenti, HTML e a capo", await js(`!!t.body().querySelector("li li") && t.body().querySelector("li pre")?.textContent === "int x;\\nint y;" && t.link("Guida")?.dataset.href === "docs/guida.md" && !!t.body().querySelector("p b + br")`));
  await js(`t.link("Esterno").click()`);
  await until(`document.getElementById("status").textContent === "File non trovato: uscita/privato.txt"`);
  check("REQ-125 un collegamento non esce dal progetto", await js(active("casi.md")));
  await js(`t.open("manuale.md")`);
  await until(`t.body().querySelectorAll("h2").length === 250`);
  await sleep(2000);
  console.log("     manuale 3000 righe:", ram());
  await js(`document.querySelector("#mdmodes button[data-mode=text]").click()`);
  await sleep(3000);
  console.log("     manuale solo testo:", ram());
  await key("F4", { ctrl: true });
  await until(`!(document.querySelector(".ftab.on .name")?.textContent === "manuale.md")`);
  await sleep(3000);
  console.log("     manuale chiuso:", ram());
  await cdp("HeapProfiler.collectGarbage");
  await sleep(1200);
  console.log("     manuale chiuso dopo raccolta:", ram());

  // Documento lungo: la scrittura non aspetta l'anteprima.
  await js(`t.open("lungo.md")`);
  await until(active("lungo.md"));
  await until(`t.body()?.querySelectorAll("h2").length === 4000`);
  await js(`document.querySelector("#editor .cm-content").focus()`);
  const started = performance.now();
  for (let i = 0; i < 30; i++) await type("a");
  await js(`new Promise((r) => requestAnimationFrame(r))`);
  const typing = Math.round((performance.now() - started) / 30);
  const render = await js(`(async () => { const s = performance.now(); document.querySelector("#mdmodes button[data-mode=text]").click(); document.querySelector("#mdmodes button[data-mode=split]").click(); return Math.round(performance.now() - s); })()`);
  console.log(`     documento di 4000 titoli: ${typing} ms per carattere digitato, ${render} ms per ridisegnare l'anteprima`);
  check("REQ-121 nel documento lungo la scrittura resta fluida", typing >= 0 && typing < 50, String(typing));
  console.log("     memoria prima del Markdown:", before);
  console.log("     memoria dopo l'anteprima:", await ram());
  for (const p of ["profondo.md", "esteso.md", "righe.md", "tabella.md", "url.md"]) {
    await js(`t.open(${JSON.stringify(p)})`);
    await until(active(p));
    await until(`t.body().textContent.includes("troppo complesso")`);
    check("Limite di complessità " + p, true);
  }
  await js(`t.open("largo.md")`);
  await until(active("largo.md"));
  await until(`!!t.body().querySelector("td")`);
  check("Tabella larga e immagine incorporata non sono troppo complesse", await js(`t.body().querySelector("h1").textContent === "Larga" && t.body().querySelector(".md-img.missing").textContent.length < 300 && !!document.querySelector("#editor .cm-line span")`));
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
