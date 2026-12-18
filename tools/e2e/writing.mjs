// Prova dal vivo della scrittura nel testo (REQ-305 - REQ-309) su file finti in una cartella temporanea. Solo Windows.
// Uso: node tools/e2e/writing.mjs   (FANTINO_EXE indica l'eseguibile; FANTINO_SHOTS la cartella delle schermate)
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-writing-"));
const out = process.env.FANTINO_SHOTS ?? base;
const repo = join(base, "Officina");
mkdirSync(repo);
const FILES = {
  "a.cs": "class A\n{\n    void B()\n    {\n        C();\n    }\n}\n", "due.js": "function a() {\n  if (b) {\n    c();\n  }\n}\n", "tab.go": "package a\n\nfunc b() {\n\tc()\n}\n",
  "vuoto.go": "", "vuoto.txt": "", "Makefile": "", "a.py": "def a():\n    pass\n", "a.yml": "a:\n  b: 1\n", "a.json": "{}\n", "a.sql": "\n", "a.vb": "\n", "a.css": "a {}\n", "a.ts": "let a = 1;\n",
  "a.md": "Testo\n\n```python\nx = 1\n```\n", "a.html": "<p>ciao</p>\n<script>\nlet a = 1;\n</script>\n", "a.razor": "<p>ciao</p>\n@code {\n    int a;\n}\n", "a.xml": "<a>\n  <b/>\n</a>\n",
  "parole.cs": "using A;\nusing B;\n" + "// riga\n".repeat(40_000) + "class C { }\n",
};
for (const [name, text] of Object.entries(FILES)) writeFileSync(join(repo, name), text);

let failed = 0;
const check = (name, ok, detail = "") => {
  if (!ok) failed++;
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : ` - ${detail}`}`);
};
const VK = { Tab: 9, Enter: 13, Backspace: 8, Escape: 27, Home: 36, ArrowUp: 38, ArrowDown: 40, "/": 111, " ": 32 };

await launchApp({ repo, out, data: join(base, "dati") }, async ({ js, until, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.cm = () => qs("#editor .cm-content").cmTile?.view ?? qs("#editor .cm-content").cmView.view;
    window.options = () => [...document.querySelectorAll(".cm-tooltip-autocomplete li")].map((l) => l.textContent);
    window.errors = []; const logged = console.error; console.error = (...a) => { errors.push(a.map(String).join(" ")); logged(...a); }; addEventListener("error", (e) => { if (!/ResizeObserver/.test(e.message)) errors.push(e.message); }); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
    // Il cursore è «|», una selezione sta tra «<<» e «>>».
    window.put = (t) => {
      const v = cm(); let a = t.indexOf("<<"), b = -1;
      if (a >= 0) { t = t.replace("<<", ""); b = t.indexOf(">>"); t = t.replace(">>", ""); } else { a = b = t.indexOf("|"); t = t.replace("|", ""); }
      v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: t }, selection: { anchor: a, head: b } }); v.focus();
    };
    window.got = () => {
      const { doc, selection: { main: r } } = cm().state; const t = doc.toString();
      return r.empty ? t.slice(0, r.head) + "|" + t.slice(r.head) : t.slice(0, r.from) + "<<" + t.slice(r.from, r.to) + ">>" + t.slice(r.to);
    };
  `);
  const press = async (k, { ctrl = false, shift = false, code } = {}) => {
    const ev = { modifiers: (ctrl ? 2 : 0) | (shift ? 8 : 0), key: k === "/" && shift && !code ? "?" : k, code: code ?? { " ": "Space", "/": "Slash" }[k] ?? (k.length === 1 ? `Key${k.toUpperCase()}` : k), windowsVirtualKeyCode: k === "/" && !code ? 191 : VK[k] ?? k.toUpperCase().charCodeAt(0) };
    await cdp("Input.dispatchKeyEvent", { type: "rawKeyDown", ...ev });
    await cdp("Input.dispatchKeyEvent", { type: "keyUp", ...ev });
  };
  const type = async (text) => { for (const c of text) await cdp("Input.insertText", { text: c }); };
  const open = async (name) => {
    await until(`!!qs('#tree .row[data-path="${name}"]')`);
    await js(`qs('#tree .row[data-path="${name}"] .label').dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
    await until(`qs(".ftab.on .name")?.textContent === "${name}" && !!qs("#editor .cm-content")`);
    await sleep(250);
  };
  /** Parte da un testo, fa qualcosa e confronta testo e cursore. */
  const step = async (name, from, act, want) => {
    await js(`put(${JSON.stringify(from)})`);
    await sleep(40);
    await act();
    await sleep(30);
    const got = await js(`got()`);
    check(name, got === want, JSON.stringify(got));
  };
  const tab = () => press("Tab"), back = () => press("Tab", { shift: true }), enter = () => press("Enter");

  // REQ-305.
  await open("a.cs");
  await step("REQ-305 Tab al cursore, con 4 spazi", "a {\n    b\n}\n|", tab, "a {\n    b\n}\n    |");
  await step("REQ-305 Tab su più righe, senza toccare quelle vuote", "a\n    <<b\n\nc>>\n", tab, "a\n        <<b\n\n    c>>\n");
  await step("REQ-305 Maiusc+Tab toglie un livello", "a\n    b\n        c|\n", back, "a\n    b\n    c|\n");
  await step("REQ-305 Maiusc+Tab su più righe", "<<    a\n        b\nc>>\n", back, "<<a\n    b\nc>>\n");
  check("REQ-305 Tab non porta fuori dal testo", await js(`document.activeElement === qs("#editor .cm-content")`));
  await step("REQ-305 Invio mantiene l'indentazione", "    a();|\n", enter, "    a();\n    |\n");
  await step("REQ-305 Invio dopo una parentesi rimasta aperta", "    if (a) {|\n", enter, "    if (a) {\n        |\n");
  await step("REQ-305 Invio fra due parentesi", "    if (a) {|}\n", enter, "    if (a) {\n        |\n    }\n");
  await step("REQ-305 una parentesi in una stringa non conta", "    a(\"{\");|\n", enter, "    a(\"{\");\n    |\n");
  await step("REQ-305 una parentesi chiusa a inizio riga torna al livello di quella aperta", "  if (a) {\n        b();\n        |\n", () => type("}"), "  if (a) {\n        b();\n  }|\n");
  // Ogni cursore fa la sua parte e un solo Ctrl+Z annulla tutto.
  const two = "  a {\n      b\n      \n  c {\n      d\n      \n";
  const cursors = async (name, act, want) => {
    await js(`put(${JSON.stringify(two)} + "|"); (() => { const v = cm(); const S = v.state.selection; const at = (n) => v.state.doc.line(n).to;
      v.dispatch({ selection: S.constructor.create([3, 6].map((n) => S.constructor.cursor(at(n)))) }); })()`);
    await sleep(600);
    await act();
    check(name, (await js(`cm().state.doc.toString()`)) === want, JSON.stringify(await js(`cm().state.doc.toString()`)));
    await press("z", { ctrl: true });
    check(`${name}: un solo Ctrl+Z`, (await js(`cm().state.doc.toString()`)) === two, JSON.stringify(await js(`cm().state.doc.toString()`)));
  };
  await cursors("REQ-305 parentesi chiusa con due cursori", () => type("}"), "  a {\n      b\n  }\n  c {\n      d\n  }\n");
  await js(`put("  a {\\n      \\nb|\\n"); (() => {
    const v = cm(), S = v.state.selection.constructor;
    v.dispatch({ selection: S.create([S.cursor(v.state.doc.line(2).to), S.cursor(v.state.doc.line(3).to)]) });
  })()`);
  await type("}");
  check("REQ-305 parentesi chiusa con un cursore in mezzo a una riga", (await js(`cm().state.doc.toString()`)) === "  a {\n  }\nb}\n", JSON.stringify(await js(`cm().state.doc.toString()`)));
  await cursors("REQ-307 Ctrl+D con due cursori", () => press("d", { ctrl: true }), "  a {\n      b\n      \n      \n  c {\n      d\n      \n      \n");
  for (const mixed of [false, true]) {
    await js(`put("a\\nb|"); (() => {
      const v = cm(), S = v.state.selection.constructor;
      v.dispatch({ selection: S.create([${mixed ? "S.range(0, 1)" : "S.cursor(1)"}, S.cursor(3)]) });
    })()`);
    await press("d", { ctrl: true });
    check(`REQ-307 Ctrl+D con ${mixed ? "selezione e cursore" : "cursori su righe adiacenti"}`, await js("cm().state.doc.toString()") === (mixed ? "aa\nb\nb" : "a\na\nb\nb"));
    await press("z", { ctrl: true });
    check("REQ-307 un solo Ctrl+Z dopo Ctrl+D", await js("cm().state.doc.toString()") === "a\nb");
  }
  check("REQ-305 tab larghi 4 colonne", (await js(`cm().state.tabSize`)) === 4);
  await open("due.js");
  await step("REQ-305 livello di 2 spazi, come nel file", "a {\n  b {\n    c\n  }\n}\n|", tab, "a {\n  b {\n    c\n  }\n}\n  |");
  await open("tab.go");
  await step("REQ-305 livello con i tab, come nel file", "a {\n\tb\n}\n|", tab, "a {\n\tb\n}\n\t|");
  for (const [name, level] of [["vuoto.go", "\t"], ["Makefile", "\t"], ["vuoto.txt", "    "]]) {
    await open(name);
    await step(`REQ-305 file vuoto ${name}`, "|", tab, `${level}|`);
  }
  await open("a.py");
  await step("REQ-305 Python, Invio dopo i due punti", "def a():|\n", enter, "def a():\n    |\n");
  await open("a.yml");
  await step("REQ-305 YAML, Invio dopo i due punti", "a:\n  b: 1\nc:|", enter, "a:\n  b: 1\nc:\n  |");

  // REQ-306.
  await open("a.cs");
  await step("REQ-306 parentesi chiusa da sola", "a|\n", () => type("("), "a(|)\n");
  await step("REQ-306 la chiusura si scavalca", "a|\n", () => type("([])"), "a([])|\n");
  await step("REQ-306 virgolette chiuse da sole e scavalcate", "a = |;\n", () => type("\"b\""), "a = \"b\"|;\n");
  await step("REQ-306 niente virgolette in un commento", "// a |\n", () => type("\""), "// a \"|\n");
  await step("REQ-306 niente coppia per un apostrofo dopo una lettera", "a|\n", () => type("'"), "a'|\n");
  await step("REQ-306 Backspace toglie la coppia vuota", "a|\n", async () => { await type("("); await press("Backspace"); }, "a|\n");
  await step("REQ-306 la parentesi racchiude la selezione", "a <<b>>\n", () => type("("), "a (<<b>>)\n");
  await step("REQ-306 la virgoletta racchiude la selezione", "a <<b>>\n", () => type("\""), "a \"<<b>>\"\n");
  await js(`put("a(b)|")`);
  await until(`document.querySelectorAll("#editor .cm-matchingBracket").length === 2`).catch(() => {});
  check("REQ-306 parentesi corrispondenti evidenziate", (await js(`document.querySelectorAll("#editor .cm-matchingBracket").length`)) === 2);
  await js(`put("a(b))|")`);
  await until(`!!qs("#editor .cm-nonmatchingBracket")`).catch(() => {});
  check("REQ-306 parentesi senza corrispondente in rosso", await js(`!!qs("#editor .cm-nonmatchingBracket")`));
  await open("vuoto.txt");
  await step("REQ-306 testo semplice: parentesi sì, virgolette no", "|", () => type("(\""), "(\"|)");
  await open("a.md");
  await step("REQ-306 Markdown: niente virgolette", "a |\n", () => type("\""), "a \"|\n");
  await step("REQ-306 blocco di codice Markdown: virgolette chiuse", "```python\na = |\n```\n", async () => { await sleep(200); await type("\""); }, "```python\na = \"|\"\n```\n");
  await open("a.ts");
  await step("REQ-306 TypeScript: anche l'apice inverso", "a = |\n", () => type("`"), "a = `|`\n");

  // REQ-307.
  await open("a.cs");
  await step("REQ-307 Ctrl+D duplica la riga", "a\nb|c\nd\n", () => press("d", { ctrl: true }), "a\nbc\nb|c\nd\n");
  await step("REQ-307 Ctrl+D ripete la selezione", "a <<bc>> d\n", () => press("d", { ctrl: true }), "a bc<<bc>> d\n");
  await step("REQ-307 Ctrl+Y elimina la riga", "a\nb|\nc\n", () => press("y", { ctrl: true }), "a\nc|\n");
  await step("REQ-307 Ctrl+Y elimina le righe della selezione", "a\n<<b\nc>>\nd\n", () => press("y", { ctrl: true }), "a\nd|\n");
  await step("REQ-307 Ctrl+Maiusc+freccia giù", "a|\nb\nc\n", () => press("ArrowDown", { ctrl: true, shift: true }), "b\na|\nc\n");
  await step("REQ-307 Ctrl+Maiusc+freccia su", "a\nb\n<<c\nd>>\n", () => press("ArrowUp", { ctrl: true, shift: true }), "a\n<<c\nd>>\nb\n");
  await step("REQ-307 Home va al primo carattere", "    ab|c\n", () => press("Home"), "    |abc\n");
  await step("REQ-307 Home di nuovo va a inizio riga", "    |abc\n", () => press("Home"), "|    abc\n");
  const line = () => press("/", { ctrl: true }), block = () => press("/", { ctrl: true, shift: true });
  await step("REQ-307 Ctrl+/ allineato alla riga meno indentata", "<<    a\n        b>>\n", line, "<<    // a\n    //     b>>\n");
  await step("REQ-307 Ctrl+/ di nuovo lo toglie", "<<    // a\n    //     b>>\n", line, "<<    a\n        b>>\n");
  await step("REQ-307 Ctrl+Maiusc+/ racchiude la selezione", "a <<b>> c\n", block, "a /* <<b>> */ c\n");
  await step("REQ-307 Ctrl+Maiusc+/ lo toglie", "a /* <<b>> */ c\n", () => press("/", { ctrl: true, shift: true, code: "NumpadDivide" }), "a <<b>> c\n");
  for (const [name, from, want] of [
    ["a.py", "a|\n", "# a|\n"], ["a.sql", "a|\n", "-- a|\n"], ["a.xml", "<a/>|\n", "<!-- <a/>| -->\n"], ["a.md", "a|\n", "<!-- a| -->\n"], ["a.css", "a {}|\n", "/* a {}| */\n"], ["a.json", "1|\n", "1|\n"],
    ["a.html", "<p>a</p>|\n", "<!-- <p>a</p>| -->\n"], ["a.html", "<script>\nlet a|\n</script>\n", "<script>\n// let a|\n</script>\n"],
    ["a.razor", "<p>a</p>|\n", "@* <p>a</p>| *@\n"], ["a.razor", "@code {\n    int a;|\n}\n", "@code {\n    // int a;|\n}\n"],
  ]) {
    await open(name);
    await step(`REQ-307 commento in ${name}`, from, line, want);
  }

  // REQ-308.
  const list = async (from, typed) => {
    await js(`put(${JSON.stringify(from)})`);
    await sleep(250);
    await type(typed);
    await sleep(350);
    return js(`options()`);
  };
  const has = async (name, from, typed, word) => { const l = await list(from, typed); check(name, l.includes(word), JSON.stringify(l)); };
  const none = async (name, from, typed) => { const l = await list(from, typed); check(name, l.length === 0, JSON.stringify(l)); };
  await open("a.cs");
  await has("REQ-308 C#: «pu» propone public", "|\n", "pu", "public");
  check("REQ-308 solo parole che iniziano così", await js(`options().every((w) => w.startsWith("pu"))`), await js(`options().join()`));
  await shot("completamento");
  await press("Enter");
  check("REQ-308 Invio sostituisce le lettere scritte", (await js(`got()`)) === "public|\n", await js(`got()`));
  await none("REQ-308 niente elenco con una lettera sola", "|\n", "p");
  await press(" ", { ctrl: true });
  await until(`options().includes("public")`).catch(() => {});
  check("REQ-308 Ctrl+Spazio lo apre prima", await js(`options().includes("public")`));
  await press("Escape");
  check("REQ-308 Esc chiude l'elenco", (await js(`options().length`)) === 0 && (await js(`got()`)) === "p|\n");
  await list("|\n", "st");
  await press("ArrowDown");
  const second = await js(`options()[1]`);
  await press("Tab");
  check("REQ-308 freccia giù e Tab", (await js(`got()`)) === `${second}|\n`, await js(`got()`));
  await none("REQ-308 sparisce se nessuna parola corrisponde", "|\n", "puz");
  await none("REQ-308 non nei commenti", "// |\n", "pu");
  await none("REQ-308 non nelle stringhe", "a = \"|\";\n", "pu");
  await none("REQ-308 non dopo un punto", "a.|\n", "pu");
  await list("|\n", "do");
  await press("Enter");
  check("REQ-308 con la parola già intera Invio va a capo", (await js(`got()`)) === "do\n|\n", await js(`got()`));
  await open("a.py");
  await has("REQ-308 Python: «im» propone import", "|\n", "im", "import");
  await open("a.sql");
  await has("REQ-308 SQL minuscolo", "|\n", "se", "select");
  await has("REQ-308 SQL maiuscolo", "|\n", "SE", "SELECT");
  await open("a.vb");
  await has("REQ-308 Visual Basic nella forma abituale", "|\n", "pu", "Public");
  await open("a.md");
  await none("REQ-308 non in Markdown", "|\n", "im");
  await has("REQ-308 in un blocco di codice Markdown", "```python\n|\n```\n", "im", "import");
  await open("vuoto.txt");
  await none("REQ-308 non nel testo semplice", "|", "im");
  await open("a.razor");
  await has("REQ-308 Razor: nel codice C#", "@code {\n    |\n}\n", "pu", "public");
  await none("REQ-308 Razor: non nel markup", "<p>|</p>\n", "pu");
  await has("REQ-308 Razor: dopo la @", "|\n", "@fo", "foreach");
  await open("a.html");
  await has("REQ-308 HTML: nello script", "<script>\n|\n</script>\n", "fu", "function");
  await none("REQ-308 HTML: non in un commento dello script", "<script>\nlet a = 1; // |\n</script>\n", "fu");
  await none("REQ-308 HTML: non in una stringa dello script", "<script>\nlet a = \"|\";\n</script>\n", "fu");
  await has("REQ-308 HTML: dopo un commento dello script", "<script>\n/* a */ |\n</script>\n", "fu", "function");
  await none("REQ-308 HTML: niente JavaScript in JSON", '<script type="application/json">|</script>\n', "fu");
  await none("REQ-308 HTML: non nel testo", "<p>|</p>\n", "fu");
  await open("a.css");
  await has("REQ-308 CSS: le proprietà", "a { | }\n", "backg", "background");

  // REQ-309.
  const same = () => js(`[...document.querySelectorAll("#editor .cm-selectionMatch:not(.cm-selectionMatch-main)")].map((e) => e.textContent)`);
  await open("parole.cs");
  check("REQ-309 aprendo un file le parole uguali non si evidenziano", (await same()).length === 0, JSON.stringify(await same()));
  await js(`cm().focus()`);
  await press("ArrowRight");
  await sleep(250);
  check("REQ-309 si evidenziano dopo il primo tasto", (await same()).length === 1, JSON.stringify(await same()));
  await open("a.py");
  await open("parole.cs");
  check("REQ-309 tornando alla scheda restano evidenziate", (await same()).length === 1, JSON.stringify(await same()));
  // Scorrendo le righe nuove sono già colorate: si salta a più punti e si guarda dopo due fotogrammi.
  const tinted = await js(`(async () => {
    const out = [], v = cm(), frame = () => new Promise((r) => requestAnimationFrame(() => r()));
    for (const f of [0.2, 0.4, 0.6, 0.8, 1]) {
      v.scrollDOM.scrollTop = v.scrollDOM.scrollHeight * f;
      await frame(); await frame(); await new Promise((r) => setTimeout(r, 30));
      const l = [...document.querySelectorAll("#editor .cm-line")].filter((l) => l.textContent.startsWith("//"));
      out.push([l.length, l.filter((l) => !!l.querySelector("span")).length]);
    }
    return out;
  })()`);
  check("REQ-187 scorrendo il testo è già colorato", tinted.every(([n, c]) => n > 10 && c === n), JSON.stringify(tinted));
  await open("a.cs");
  await js(`cm().focus()`);
  await press("ArrowRight");
  await js(`put("cassa| Cassa cassa cassaforte cassa\\n")`);
  await sleep(250);
  check("REQ-309 parole uguali alla parola del cursore", JSON.stringify(await same()) === JSON.stringify(["cassa", "cassa"]), JSON.stringify(await same()));
  await js(`put("<<cassa>> Cassa cassa cassaforte\\n")`);
  await sleep(250);
  check("REQ-309 anche con la parola selezionata", JSON.stringify(await same()) === JSON.stringify(["cassa"]), JSON.stringify(await same()));
  await js(`put("cassa  |  cassa\\n")`);
  await sleep(250);
  check("REQ-309 fuori dalla parola non c'è nulla", (await same()).length === 0);

  // REQ-11: il menu non resta fermo mentre il testo scorre.
  await js(`put("a\\n".repeat(300) + "|"); cm().scrollDOM.scrollTop = 0`);
  await js(`qs("#editor .cm-content").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 600, clientY: 200 }))`);
  const shown = await js(`!!qs("#menu:popover-open")`);
  await cdp("Input.dispatchMouseEvent", { type: "mouseWheel", x: 600, y: 600, deltaX: 0, deltaY: 200 });
  await until(`!qs("#menu:popover-open")`).catch(() => {});
  check("REQ-11 scorrendo il testo il menu si chiude", shown && !(await js(`!!qs("#menu:popover-open")`)));
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));
});

await sleep(300);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
