// Dove si trova il cursore: linguaggio di quel punto e se è in un commento o in una stringa (REQ-306 - REQ-308).
import { syntaxTree } from "@codemirror/language";
import type { EditorState, Text } from "@codemirror/state";
import type { SyntaxNode } from "@lezer/common";
import { codeKind, fileKind } from "./languages";
import { razorPlace } from "./razor";

/** Linguaggio di una parte di file. `markup` è ciò che in Razor e HTML non è codice. */
export interface Place { kind: string | undefined; markup?: boolean }

/** Contenuto di uno `<script>` o `<style>`, con i suoi commenti e le sue stringhe. */
interface Block { from: number; to: number; kind: string; marks: { from: number; to: number; comment: boolean }[] }

const blocksOf = new WeakMap<Text, Block[]>();

function blockKind(tag: string, attributes: string): string {
  const lang = /\b(?:lang|type)\s*=\s*["']?(?:(?:text|application)\/)?([\w+#-]+)/i.exec(attributes)?.[1].toLowerCase();
  if (tag === "style") return lang && ["scss", "less", "sass"].includes(lang) ? lang : "css";
  if (lang?.includes("json")) return "json";
  return lang && ["ts", "tsx", "typescript"].includes(lang) ? "typescript" : "javascript";
}

/** Blocchi di un file HTML, letti una volta per ogni versione del testo: il colorante non guarda dentro. */
function blocks(doc: Text): Block[] {
  let found = blocksOf.get(doc);
  if (found) return found;
  found = [];
  const text = doc.toString();
  const open = /<(script|style)\b([^>]*)>/gi;
  for (let m; (m = open.exec(text)); ) {
    const tag = m[1].toLowerCase();
    const from = open.lastIndex;
    const length = text.slice(from).search(tag === "script" ? /<\/script/i : /<\/style/i);
    const to = length < 0 ? text.length : from + length;
    const kind = blockKind(tag, m[2]);
    // In CSS «//» sta negli indirizzi e non apre un commento.
    const marks = kind === "css" ? /\/\*[^]*?(?:\*\/|$)|"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?/g
      : /\/\*[^]*?(?:\*\/|$)|\/\/.*|"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?|`(?:\\[^]|[^`\\])*`?/g;
    found.push({ from, to, kind, marks: [...text.slice(from, to).matchAll(marks)].map((x) => ({ from: from + x.index, to: from + x.index + x[0].length, comment: x[0][0] === "/" })) });
    open.lastIndex = to;
  }
  blocksOf.set(doc, found);
  return found;
}

const blockAt = (state: EditorState, pos: number) => blocks(state.doc).find((b) => b.from <= pos && pos <= b.to);

export function placeAt(state: EditorState, path: string, pos: number): Place {
  const kind = fileKind(path);
  if (kind === "razor") return razorPlace(state.doc, pos) === "code" ? { kind: "csharp" } : { kind, markup: true };
  if (kind === "html") {
    const inner = blockAt(state, pos)?.kind;
    return inner ? { kind: inner } : { kind, markup: true };
  }
  if (kind !== "markdown") return { kind };
  for (let n: SyntaxNode | null = syntaxTree(state).resolve(pos, -1); n; n = n.parent) {
    if (n.name !== "FencedCode") continue;
    // Le righe con gli apici non sono codice.
    const line = state.doc.lineAt(pos);
    if (line.from <= n.from || /^\s*(`{3,}|~{3,})\s*$/.test(line.text)) break;
    const info = n.getChild("CodeInfo");
    return { kind: info ? codeKind(state.sliceDoc(info.from, info.to)) : undefined };
  }
  return { kind };
}

/** Che cosa c'è in `pos`, guardando il carattere prima (`side` -1) o dopo (1). */
export function textAt(state: EditorState, path: string, pos: number, side: -1 | 1): "comment" | "string" | "code" {
  const block = fileKind(path) === "html" ? blockAt(state, pos) : undefined;
  if (block) {
    const at = side < 0 ? pos - 1 : pos;
    const mark = block.marks.find((m) => m.from <= at && at < m.to);
    return !mark ? "code" : mark.comment ? "comment" : "string";
  }
  const node = syntaxTree(state).resolveInner(pos, side);
  for (const n of [node, node.parent]) {
    if (!n || n.type.isTop || /interpolation/i.test(n.name)) break;
    if (/comment/i.test(n.name)) return "comment";
    if (/string|regexp|JSXText|heredoc/i.test(n.name)) return "string";
  }
  return "code";
}
