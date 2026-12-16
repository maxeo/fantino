// Controlla il colorante Razor su tutti i file di una repo: le righe con una dichiarazione C#
// devono iniziare con una parola chiave, quelle che aprono un tag devono contenere il nome del tag.
// Uso: node tools/verifica-razor.mjs <repo>
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { highlightTree, tagHighlighter, tags as t } from "@lezer/highlight";
import { createServer } from "vite";

const repo = process.argv[2];
const vite = await createServer({ server: { middlewareMode: true }, logLevel: "error", appType: "custom", optimizeDeps: { noDiscovery: true } });
const { razor } = await vite.ssrLoadModule("/src/editor/razor.ts");
const hl = tagHighlighter([{ tag: t.keyword, class: "k" }, { tag: t.typeName, class: "k" }, { tag: t.tagName, class: "t" }]);
const files = execFileSync("git", ["-C", repo, "-c", "core.quotepath=off", "ls-files", "*.razor"], { encoding: "utf8" }).trim().split("\n");
const n = { cs: 0, csBad: 0, tag: 0, tagBad: 0 };
const bad = new Map();
const started = performance.now();
for (const f of files) {
  const text = readFileSync(join(repo, f), "utf8").replace(/^\uFEFF/, "").replace(/\r\n/g, "\n");
  const at = new Map();
  highlightTree(razor.parser.parse(text), hl, (from, _to, c) => at.set(from, c));
  let pos = 0, comment = false, row = 0;
  for (const line of text.split("\n")) {
    row++;
    if (/@\*|<!--|\/\*/.test(line)) comment = true;
    const cs = /^(\s*)(private|public|protected|internal) /.exec(line), tag = /^(\s*<)[A-Za-z]/.exec(line);
    const miss = () => { if (!bad.has(f)) bad.set(f, []); bad.get(f).push(`${row}: ${line.trim().slice(0, 90)}`); };
    if (!comment && cs) { n.cs++; if (at.get(pos + cs[1].length) !== "k") { n.csBad++; miss(); } }
    if (!comment && tag) { n.tag++; if (at.get(pos + tag[1].length) !== "t") { n.tagBad++; miss(); } }
    if (/\*@|-->|\*\//.test(line)) comment = false;
    pos += line.length + 1;
  }
}
console.log(`${files.length} file in ${Math.round(performance.now() - started)} ms`);
console.log(`dichiarazioni C#: ${n.cs}, sbagliate ${n.csBad}; tag: ${n.tag}, sbagliati ${n.tagBad}; file con errori: ${bad.size}`);
for (const [f, l] of [...bad].sort((a, b) => b[1].length - a[1].length).slice(0, 12)) console.log(`${l.length} ${f}\n     ${l[0]}`);
await vite.close();
