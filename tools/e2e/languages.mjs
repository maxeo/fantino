// Prova dal vivo i colori dei linguaggi (REQ-113 - REQ-115, REQ-186) e il loro caricamento al primo uso (REQ-187):
// file per estensione e per nome, confronto «(modifiche)», confronto di un commit del blame, anteprima della ricerca,
// blocchi di codice Markdown nell'editor e nell'anteprima, linguaggio che non si carica. Solo Windows, su un progetto
// finto in una cartella temporanea. Le schermate restano in FANTINO_SHOTS o in una cartella temporanea.
// Uso: npm run build, poi cargo build, poi FANTINO_EXE=<exe appena compilato> node tools/e2e/languages.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const O = "rgb(204, 120, 50)", G = "rgb(142, 167, 101)", C = "rgb(138, 138, 138)", B = "rgb(104, 151, 187)", Y = "rgb(255, 198, 109)";
const P = "rgb(167, 130, 187)", T = "rgb(232, 191, 106)", A = "rgb(186, 186, 186)", M = "rgb(187, 181, 41)", ADD = "rgb(115, 167, 99)", DEL = "rgb(209, 96, 92)";
const XML = '<Project Sdk="Prova">\n  <!-- commento -->\n  <Nome>valore</Nome>\n</Project>\n';
const SH = '# commento\nif [ -f "$file" ]; then echo "ciao"; fi\n';
// Per ogni file: testo e parole che devono avere quel colore. `chunk`: pezzo del linguaggio scaricato all'apertura.
const SAMPLES = [
  ["esempio.rs", '// commento\nfn main() { let x: u32 = 42; println!("ciao"); }\n', { fn: O, "// commento": C, '"ciao"': G, 42: B, "println!": Y }, "rust"],
  ["esempio.toml", '# commento\n[pacchetto]\nnome = "fantino"\nversione = 1\n', { "[pacchetto]": O, nome: P, '"fantino"': G, "# commento": C }, "toml"],
  ["esempio.go", '// commento\npackage main\nfunc main() { x := 42; fmt.Println("ciao") }\n', { func: O, '"ciao"': G, 42: B }, "go"],
  ["esempio.c", '/* commento */\n#include <stdio.h>\nint main(void) { return printf("ciao", 42); }\n', { int: O, '"ciao"': G, "#include <stdio.h>": M }],
  ["esempio.h", "#define MAX 10\nint somma(int a, int b);\n", { int: O }],
  ["esempio.cpp", '// commento\nclass Punto { public: int x = 42; };\nstd::string s = "ciao";\n', { class: O, '"ciao"': G }],
  ["esempio.hpp", "class Punto;\n", { class: O }],
  ["esempio.m", "// commento\n@interface Punto : NSObject\n@end\n", { "@interface": O }],
  ["esempio.java", '// commento\npublic class Punto { private int x = 42; String s = "ciao"; }\n', { class: O, '"ciao"': G }],
  ["esempio.kt", '// commento\nfun main() { val x: Int = 42; println("ciao") }\n', { fun: O, '"ciao"': G }],
  ["esempio.scala", "// commento\nobject Main { val x = 42 }\n", { object: O, 42: B }],
  ["esempio.dart", "// commento\nvoid main() { final x = 42; print('ciao'); }\n", { final: O, "'ciao'": G }],
  ["esempio.swift", '// commento\nfunc saluta() -> String { return "ciao" }\n', { func: O, '"ciao"': G }, "swift"],
  ["esempio.rb", '# commento\ndef saluta(nome)\n  puts "ciao"\nend\n', { def: O, "# commento": C }, "ruby"],
  ["esempio.php", '<?php\n// commento\nfunction saluta($nome) { return "ciao " . 42; }\n', { function: O, saluta: Y, '"ciao "': G }],
  ["esempio.sql", "-- commento\nSELECT TOP 10 Nome FROM Clienti WHERE Citta = N'Roma';\n", { SELECT: O, "'Roma'": G, "-- commento": C }, "sql"],
  ["esempio.sh", SH, { if: O, '"ciao"': G, "# commento": C }, "shell"],
  ["esempio.bash", SH, { if: O }],
  ["esempio.zsh", SH, { if: O }],
  ["esempio.vb", '\' commento\nPublic Function Somma() As Integer\n  Dim s As String = "ciao"\nEnd Function\n', { Function: O, '"ciao"': G }, "vb"],
  ["esempio.fs", '// commento\nlet somma a b = a + b\nlet s = "ciao"\n', { let: O, '"ciao"': G }, "mllike"],
  ["esempio.lua", '-- commento\nlocal function saluta(n) return "ciao" end\n', { local: O, '"ciao"': G }, "lua"],
  ["esempio.pl", '# commento\nmy $x = 42;\nsub saluta { print "ciao"; }\n', { sub: O, 42: B }, "perl"],
  ["esempio.r", '# commento\nsomma <- function(a, b) { a + b + 42 }\nprint("ciao")\n', { function: O, '"ciao"': G }, "r"],
  ["esempio.jl", '# commento\nfunction somma(a, b)\n  return a + b\nend\nprintln("ciao")\n', { function: O, '"ciao"': G }, "julia"],
  ["esempio.hs", '-- commento\nmodule Main where\nmain = putStrLn "ciao"\n', { module: O, '"ciao"': G }, "haskell"],
  ["esempio.erl", '% commento\n-module(prova).\nsaluta() -> io:format("ciao").\n', { '"ciao"': G, "% commento": C }, "erlang"],
  ["esempio.clj", '; commento\n(defn somma [a b] (+ a b 42))\n(println "ciao")\n', { defn: O, '"ciao"': G }, "clojure"],
  ["esempio.lisp", '; commento\n(defun somma (a b) (+ a b 42))\n(print "ciao")\n', { defun: O, '"ciao"': G }, "commonlisp"],
  ["esempio.groovy", '// commento\ndef somma(a, b) { return a + b }\nprintln "ciao"\n', { def: O, '"ciao"': G }, "groovy"],
  ["build.gradle", "// commento\nplugins { id 'java' }\n", { "'java'": G, "// commento": C }],
  ["esempio.pas", "{ commento }\nprogram Prova;\nbegin\n  WriteLn('ciao', 42);\nend.\n", { program: O, "'ciao'": G }, "pascal"],
  ["esempio.scss", "// commento\n$colore: #333;\n.a { color: $colore; width: 42px; }\n", { "// commento": C, "42px": B }],
  ["esempio.less", "// commento\n@colore: #333;\n.a { width: 42px; }\n", { "// commento": C, "42px": B }],
  ["esempio.sass", "// commento\n.a\n  color: red\n", { "// commento": C }, "sass"],
  ["esempio.cmake", '# commento\nproject(prova)\nset(NOME "ciao")\n', { "# commento": C, '"ciao"': G }, "cmake"],
  ["app.dockerfile", '# commento\nFROM alpine:3.20\nRUN echo "ciao"\n', { FROM: O, "# commento": C }, "dockerfile"],
  ["esempio.patch", "--- a/x.rs\n+++ b/x.rs\n@@ -1 +1 @@\n-vecchia riga\n+nuova riga\n", { "-vecchia riga": DEL, "+nuova riga": ADD }, "diff"],
  ["esempio.diff", "@@ -1 +1 @@\n-tolta\n+messa\n", { "-tolta": DEL, "+messa": ADD }],
  ["esempio.proto", '// commento\nsyntax = "proto3";\nmessage Punto { int32 x = 42; }\n', { message: O, '"proto3"': G }, "protobuf"],
  ["esempio.ini", "; commento\n[sezione]\nnome = valore\n", { "; commento": C, nome: P }, "properties"],
  ["esempio.properties", "# commento\nchiave=valore\n", { "# commento": C, chiave: P }],
  ["esempio.tex", "% commento\n\\documentclass{article}\n", { "% commento": C, "\\documentclass": T }, "stex"],
  ["esempio.vhdl", "-- commento\nentity prova is\nend prova;\n", { entity: O, "-- commento": C }, "vhdl"],
  ["esempio.v", "// commento\nmodule prova(input a);\nendmodule\n", { module: O }, "verilog"],
  ["esempio.jsx", '// commento\nconst App = () => <div className="ciao">{42}</div>;\n', { const: O, div: T, className: A, '"ciao"': G }],
  ["esempio.tsx", '// commento\ninterface P { n: number }\nlet v = calcola(true);\nconst App = (p: P) => <b title="ciao">{p.n}</b>;\n', { interface: O, calcola: Y, b: T }],
  ["esempio.htm", '<div class="ciao"><!-- commento --></div>\n', { div: T }],
  ["esempio.vue", '<template><div class="ciao"></div></template>\n', { div: T }],
  ["esempio.svelte", '<div class="ciao"></div>\n', { div: T }],
  ...["slnx", "fsproj", "vbproj", "vcxproj", "nuspec", "xsd", "xsl", "xslt", "axaml", "plist"].map((e) => [`esempio.${e}`, XML, { Project: T }]),
  ["esempio.mts", "interface A { n: number }\n", { interface: O }],
  ["esempio.cts", "interface A { n: number }\n", { interface: O }],
  ["esempio.jsonc", '{ "a": 42 }\n', { 42: B }],
  ["esempio.psm1", "# commento\nfunction Get-Ciao { }\n", { function: O }, "powershell"],
  ["esempio.psd1", "# commento\nfunction Get-Ciao { }\n", { function: O }],
  ["esempio.py", "# commento\ndef somma(a, b):\n    return a + b\n", { def: O }, "python"],
  ["esempio.yaml", "# commento\nchiave: valore\n", { "# commento": C }, "yaml"],
  // REQ-186: riconosciuti dal nome intero.
  ["Dockerfile", "FROM alpine\n", { FROM: O }], ["Containerfile", "FROM alpine\n", { FROM: O }], ["Dockerfile.dev", "FROM alpine\n", { FROM: O }],
  ["CMakeLists.txt", "# commento\nproject(prova)\n", { "# commento": C }],
  ["Cargo.lock", '[[package]]\nname = "fantino"\n', { name: P }], ["Pipfile", "[packages]\n", { "[packages]": O }],
  ["Gemfile", "source 'x'\ndef a; end\n", { def: O }], ["Jenkinsfile", "def a = 1\n", { def: O }],
  [".bashrc", SH, { if: O }], [".zshrc", SH, { if: O }], [".editorconfig", "root = true\n[*.cs]\n", { root: P }], [".gitconfig", "[user]\n  name = Prova\n", { name: P }],
];
const NOTE = [["rust", 'fn main() { println!("ciao"); }'], ["fsproj", "<Project />"], ["go", "func f() {}"], ["kotlin", "fun f() {}"], ["c++", "class A {};"], ["ruby", "def f; end"],
  ["php", 'echo "php";'], ["sql", "SELECT 1;"], ["dockerfile", "FROM alpine"], ["diff", "+messa"], ["toml", 'a = "b"'], ["ini", "a = b"], ["bash", 'echo "ciao"'], ["tsx", "const a = <b>x</b>;"]];
/** Pezzi già scaricati dai passi prima della tabella: confronto, Markdown, ricerca e blame. */
const EARLIER = ["rust", "go", "ruby", "sql", "dockerfile", "diff", "toml", "properties", "shell", "julia", "haskell"];

const base = mkdtempSync(join(tmpdir(), "fantino-linguaggi-"));
const shots = process.env.FANTINO_SHOTS ?? mkdtempSync(join(tmpdir(), "fantino-linguaggi-schermate-"));
const repo = join(base, "Esempio");
mkdirSync(repo);
const git = (...args) => execFileSync("git", ["-C", repo, "-c", "user.name=Prova", "-c", "user.email=prova@example.invalid", ...args]);
const write = (name, text) => writeFileSync(join(repo, name), text);
for (const [name, text] of SAMPLES) write(name, text);
write("note.md", NOTE.map(([l, c]) => "```" + l + "\n" + c + "\n```").join("\n\n") + "\n");
write("ricerca.jl", "# commento\nfunction cercami(a)\n  return 42\nend\n");
write("modifica.rs", "// commento\nfn vecchia() -> u32 { 1 }\nfn resta() {}\n");
write("storia.txt", "prima\n");
write("compagno.hs", "-- commento\nmodule Vecchio where\nx = 1\n");
git("init", "-q");
git("add", ".");
git("commit", "-q", "-m", "iniziale");
write("storia.txt", "seconda\n");
write("compagno.hs", "-- commento\nmodule Nuovo where\nx = 2\n");
git("commit", "-q", "-am", "cambiati due file");
write("modifica.rs", "// commento\nfn nuova() -> u32 { 2 }\nfn resta() {}\n" + Array.from({ length: 300 }, (_, i) => `// aggiunta ${i}\n`).join(""));
// Pezzi caricati dalla pagina all'avvio, come scritti nella build che l'eseguibile incorpora.
const startup = [...readFileSync("dist/index.html", "utf8").matchAll(/(?:src|href)="\.\/assets\/([^"]+\.js)"/g)].map((m) => m[1]);

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}
const mb = (s) => Number(/([\d.,]+) MB privati/.exec(s)?.[1].replace(/[.,]/g, "") ?? NaN);

/** Aiuti nella pagina e apertura di un file dalla ricerca per nome. */
async function prepare({ js, until, key, cdp }) {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.errors = []; addEventListener("error", (e) => errors.push(e.message)); addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));
    window.t = {
      scripts: () => performance.getEntriesByType("resource").map((r) => r.name.split("/").pop()).filter((n) => n.endsWith(".js")),
      loaded: (chunk) => t.scripts().some((n) => n.startsWith(chunk + "-")),
      /** Colore del testo \`word\`: prima un pezzo che è esattamente la parola, poi uno che la contiene. */
      color(word, root = "#editor .cm-content") {
        const w = document.createTreeWalker(qs(root), NodeFilter.SHOW_TEXT);
        let partial = "";
        for (let n; (n = w.nextNode()); ) {
          if (n.data.trim() === word) return getComputedStyle(n.parentElement).color;
          if (!partial && n.data.includes(word)) partial = getComputedStyle(n.parentElement).color;
        }
        return partial;
      },
      search(q) { const i = qs("#names-text"); i.value = q; i.dispatchEvent(new Event("input")); },
      row: (name) => [...document.querySelectorAll("#names-list .nrow")].find((r) => r.querySelector(".name").textContent === name),
      /** Apre il file con un doppio clic sulla sua riga e conta i fotogrammi in cui il testo è ancora senza colori. */
      open(name, row = t.row(name)) {
        row.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
        const started = performance.now();
        return new Promise((done) => {
          let plain = 0;
          const tick = () => {
            const shown = qs(".ftab.on .name")?.textContent === name && !!qs("#editor .cm-line");
            if (shown && qs("#editor .cm-line span")) return done({ plain, ms: Math.round(performance.now() - started) });
            if (shown) plain++;
            if (performance.now() - started > 4000) return done({ plain, ms: -1 });
            requestAnimationFrame(tick);
          };
          requestAnimationFrame(tick);
        });
      },
    };
  `);
  return async (name) => {
    // I file con il punto sono fuori indice (REQ-45): si aprono dall'albero con «Mostra tutti i file».
    if (name.startsWith(".")) {
      const row = `qs('#tree .row[data-path="${name}"]')`;
      await js(`qs('[data-view="folders"]').click(); if (!qs("#btn-all").classList.contains("on")) qs("#btn-all").click()`);
      await until(`!!${row}`);
      return js(`t.open(${JSON.stringify(name)}, ${row})`);
    }
    await key("n", { ctrl: true, shift: true });
    await until(`!qs("#names").hidden`);
    await js(`t.search(${JSON.stringify(name)})`);
    await until(`!!t.row(${JSON.stringify(name)})`);
    return js(`t.open(${JSON.stringify(name)})`);
  };
}

await launchApp({ repo, out: shots, data: join(base, "dati") }, async (p) => {
  const { js, until, key, cdp, shot, ram, text } = p;
  const open = await prepare(p);

  // REQ-187: all'avvio solo i pezzi della pagina, nessun linguaggio.
  await until(`!!document.querySelector("#tree .row")`);
  await sleep(500);
  const early = (await js(`t.scripts()`)).filter((n) => !startup.includes(n));
  check("REQ-187 all'avvio nessun pezzo di linguaggio caricato", early.length === 0 && startup.length > 0, early.join(", "));
  const before = await ram();
  console.log("     memoria all'avvio:", before);

  const spanColor = (sel, word) => `[...document.querySelectorAll(${JSON.stringify(sel)})].some((s) => s.textContent === ${JSON.stringify(word)} && getComputedStyle(s).color === ${JSON.stringify(O)})`;

  // REQ-187: confronto di un commit dal blame, su un file di un linguaggio non ancora caricato.
  check("REQ-187 Haskell non ancora caricato", !(await js(`t.loaded("haskell")`)));
  await open("storia.txt");
  await js(`(() => { const n = document.querySelectorAll("#editor .cm-lineNumbers .cm-gutterElement")[1]; const r = n.getBoundingClientRect(); n.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 })); })()`);
  await js(`[...document.querySelectorAll("#menu:popover-open button")].find((b) => b.textContent.startsWith("Mostra blame")).click()`);
  await until(`[...document.querySelectorAll("#editor .cm-blame .cm-gutterElement")].some((e) => e.textContent.endsWith("Prova"))`);
  for (const type of ["mousemove", "click"]) await js(`(() => { const line = qs("#editor .cm-line").getBoundingClientRect(); const g = qs("#editor .cm-blame").getBoundingClientRect(); document.elementFromPoint(g.left + 20, line.top + line.height / 2).dispatchEvent(new MouseEvent("${type}", { bubbles: true, cancelable: true, clientX: g.left + 20, clientY: line.top + line.height / 2 })); })()`);
  await until(`[...document.querySelectorAll("dialog.commit[open] .change .name")].some((n) => n.textContent === "compagno.hs")`);
  await js(`[...document.querySelectorAll("dialog.commit .change")].find((r) => r.querySelector(".name").textContent === "compagno.hs").click()`);
  await until(`!!qs("dialog.commit .diff .cm-deletedChunk")`);
  await until(`${spanColor("dialog.commit .diff .cm-line span", "module")} && ${spanColor("dialog.commit .diff .cm-deletedChunk span", "module")}`).catch(() => {});
  check("REQ-187 confronto del commit colorato, anche le righe tolte", await js(`${spanColor("dialog.commit .diff .cm-line span", "module")} && ${spanColor("dialog.commit .diff .cm-deletedChunk span", "module")}`));
  await key("Escape");
  await until(`!qs("dialog.commit[open]")`);

  // REQ-187: confronto «(modifiche)» di un .rs prima di aver aperto file Rust, anche le righe tolte si colorano.
  check("REQ-187 Rust non ancora caricato", !(await js(`t.loaded("rust")`)));
  await js(`qs('[data-view="changes"]').click()`);
  await until(`[...document.querySelectorAll(".change .name")].some((n) => n.textContent === "modifica.rs")`);
  await js(`[...document.querySelectorAll(".change")].find((r) => r.querySelector(".name").textContent === "modifica.rs").click()`);
  await until(`qs(".ftab.on .name")?.textContent === "modifica.rs (modifiche)" && !!qs("#editor .cm-deletedChunk")`);
  await until(`${spanColor("#editor .cm-line span", "fn")} && ${spanColor("#editor .cm-deletedChunk span", "fn")}`).catch(() => {});
  check("REQ-187 confronto di un .rs: righe nuove colorate", await js(spanColor("#editor .cm-line span", "fn")));
  check("REQ-187 confronto di un .rs: righe tolte colorate", await js(spanColor("#editor .cm-deletedChunk span", "fn")), await js(`qs("#editor .cm-deletedChunk").innerHTML.slice(0, 300)`));
  check("REQ-187 il pezzo di Rust si carica con il primo file Rust", await js(`t.loaded("rust")`));
  await shot("linguaggi-modifiche-rs");
  await js(`qs("#editor .cm-scroller").scrollTop = 1800`);
  await sleep(200);
  const first = `[...document.querySelectorAll("#editor .cm-line")].find((l) => l.getBoundingClientRect().bottom > qs("#editor .cm-scroller").getBoundingClientRect().top + 1)?.textContent`;
  const top = await js(first);
  await js(`qs(".ftab").click()`);
  await until(`!qs("#editor .cm-deletedChunk")`);
  await js(`[...document.querySelectorAll(".ftab")].find((t) => t.textContent.includes("(modifiche)")).click()`);
  await until(`!!qs("#editor .cm-merge-b")`);
  await sleep(250);
  check("REQ-83 scorrimento del confronto", top?.startsWith("// aggiunta") && (await js(first)) === top, `${top} -> ${await js(first)} a ${await js(`qs("#editor .cm-scroller").scrollTop`)} px`);

  // REQ-115, REQ-122, REQ-187: blocchi Markdown nell'editor e nell'anteprima, con linguaggi non ancora caricati.
  check("REQ-187 Go e Ruby non ancora caricati", !(await js(`t.loaded("go") || t.loaded("ruby")`)));
  await open("note.md");
  await until(`document.querySelectorAll("#mdpreview pre code").length === ${NOTE.length}`);
  const plainBlocks = `[...document.querySelectorAll("#mdpreview pre code")].filter((c) => !c.querySelector("span")).map((c) => c.textContent).join(" | ")`;
  const plainLines = `[...document.querySelectorAll("#editor .cm-line")].filter((l) => l.textContent && !l.textContent.startsWith("\\x60\\x60\\x60") && !l.querySelector("span")).map((l) => l.textContent).join(" | ")`;
  await until(`!(${plainBlocks}) && !(${plainLines})`).catch(() => {});
  check("REQ-122 blocchi colorati nell'anteprima, anche con il linguaggio arrivato dopo", (await js(plainBlocks)) === "", await js(plainBlocks));
  check("REQ-115 blocchi colorati nell'editor, anche con il linguaggio arrivato dopo", (await js(plainLines)) === "", await js(plainLines));
  check("REQ-115 blocco rust: «fn» arancio nell'editor e nell'anteprima", (await js(`t.color("fn")`)) === O && (await js(spanColor("#mdpreview pre code span", "fn"))));
  check("REQ-115 blocco php senza <?php colorato", (await js(`t.color('"php"', "#mdpreview")`)) === G, await js(`t.color('"php"', "#mdpreview")`));
  await shot("linguaggi-markdown");

  // REQ-187: anteprima della ricerca con un linguaggio non ancora caricato.
  check("REQ-187 Julia non ancora caricato", !(await js(`t.loaded("julia")`)));
  await js(`qs("#btn-search").click(); { const q = qs("#q"); q.value = "cercami"; q.dispatchEvent(new Event("input")); }`);
  await until(`!!qs("#preview .cm-editor") && qs("#preview").textContent.includes("cercami")`);
  await until(`t.color("function", "#preview .cm-content") === ${JSON.stringify(O)}`).catch(() => {});
  check("REQ-187 anteprima della ricerca colorata", (await js(`t.color("function", "#preview .cm-content")`)) === O, await js(`t.color("function", "#preview .cm-content")`));
  await js(`qs("#search").close()`);

  // REQ-186: ogni linguaggio della tabella, dall'estensione o dal nome.
  const frames = [];
  let middle = "";
  for (const [i, [name, , words, chunk]] of SAMPLES.entries()) {
    const first = chunk && !EARLIER.includes(chunk);
    if (first) check(`REQ-187 ${chunk} non caricato prima di ${name}`, !(await js(`t.loaded(${JSON.stringify(chunk)})`)));
    const r = await open(name);
    if (first) frames.push(`${name} ${r.ms} ms, ${r.plain} fotogrammi senza colori`);
    const wrong = [];
    for (const [w, c] of Object.entries(words)) {
      let got = "";
      for (let k = 0; k < 40 && (got = await js(`t.color(${JSON.stringify(w)})`)) !== c; k++) await sleep(25);
      if (got !== c) wrong.push(`${w}=${got || "assente"}`);
    }
    check(`REQ-186 ${name}`, r.ms >= 0 && wrong.length === 0, wrong.join(", ") || "testo senza colori");
    if (name === "esempio.rs") await shot("linguaggi-rust");
    if (name === "esempio.toml") await shot("linguaggi-toml");
    if (name === "esempio.tsx") await shot("linguaggi-tsx");
    if (i === 12) middle = await ram();
  }
  console.log("     tempi dei linguaggi scaricati al primo uso:\n       " + frames.join("\n       "));
  const after = await ram();
  console.log("     memoria dopo 13 file di linguaggi diversi:", middle);
  console.log(`     memoria dopo ${SAMPLES.length} file:`, after);
  check("REQ-173 memoria sotto 200 MB dopo aver aperto i linguaggi", mb(after) < 200, after);
  check("nessun errore nella pagina", (await js(`errors.length`)) === 0, await js(`errors.join()`));
  console.log("     barra di stato:", await text("#status"));
});

// REQ-187: un linguaggio che non arriva, in una seconda sessione perché resta senza colori fino alla chiusura.
write("guasto.md", "```vhdl\nentity prova is\n```\n");
write("guasto.vhd", "-- commento\nentity prova is\nend prova;\n");
await launchApp({ repo, out: shots, data: join(base, "dati-guasto") }, async (p) => {
  const { js, until, cdp, listen, cpu } = p;
  const open = await prepare(p);
  let blocked = 0;
  listen((e) => { if (e.method === "Network.loadingFailed" && e.params.blockedReason) blocked++; });
  await cdp("Network.enable");
  await cdp("Network.setBlockedURLs", { urls: ["*/assets/vhdl-*"] });
  await open("guasto.vhd");
  await sleep(800);
  check("REQ-187 linguaggio non caricato: testo senza colori", blocked > 0 && (await js(`!!qs("#editor .cm-line") && !qs("#editor .cm-line span") && qs("#editor .cm-content").textContent.includes("entity prova")`)), `richieste bloccate ${blocked}`);
  await open("guasto.md");
  await until(`!!qs("#mdpreview pre code")`);
  await sleep(800);
  check("REQ-187 linguaggio non caricato: blocco Markdown di un colore e nessun errore", await js(`!qs("#mdpreview pre code span") && errors.length === 0 && !/errore/i.test(qs("#status").textContent)`), await js(`errors.join() + " " + qs("#status").textContent`));
  const busy = (await cpu()).renderer;
  await sleep(2000);
  const spent = Math.round((await cpu()).renderer - busy);
  check("REQ-187 il blocco senza linguaggio non viene rianalizzato di continuo", spent < 300, `${spent} ms di CPU in 2 s`);
});

await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log("schermate in", shots);
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
