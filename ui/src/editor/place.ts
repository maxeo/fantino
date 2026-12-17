// Dove si trova il cursore: linguaggio di quel punto e se è in un commento o in una stringa (REQ-306 - REQ-308).
import { syntaxTree } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import type { SyntaxNode } from "@lezer/common";
import { codeKind, fileKind } from "./languages";
import { razorPlace } from "./razor";

/** Linguaggio di una parte di file. `markup` è ciò che in Razor e HTML non è codice. */
export interface Place { kind: string | undefined; markup?: boolean }

/** Ultimo `<script>` o `<style>` aperto prima di `pos`. */
function embedded(state: EditorState, pos: number): string | undefined {
  const before = state.sliceDoc(0, pos);
  const open = [...before.matchAll(/<(script|style)\b([^>]*)>/gi)].pop();
  if (!open || new RegExp(`</${open[1]}`, "i").test(before.slice(open.index))) return undefined;
  const lang = /\b(?:lang|type)\s*=\s*["']?(?:text\/)?([\w+#-]+)/i.exec(open[2])?.[1];
  if (open[1].toLowerCase() === "style") return lang && ["scss", "less", "sass"].includes(lang) ? lang : "css";
  if (lang && /json/i.test(lang)) return "json";
  return lang && /^(ts|tsx|typescript)$/i.test(lang) ? "typescript" : "javascript";
}

export function placeAt(state: EditorState, path: string, pos: number): Place {
  const kind = fileKind(path);
  if (kind === "razor") return razorPlace(state.doc, pos) === "code" ? { kind: "csharp" } : { kind, markup: true };
  if (kind === "html") {
    const inner = embedded(state, pos);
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
export function textAt(state: EditorState, pos: number, side: -1 | 1): "comment" | "string" | "code" {
  const node = syntaxTree(state).resolveInner(pos, side);
  for (const n of [node, node.parent]) {
    if (!n || n.type.isTop || /interpolation/i.test(n.name)) break;
    if (/comment/i.test(n.name)) return "comment";
    if (/string|regexp|JSXText|heredoc/i.test(n.name)) return "string";
  }
  return "code";
}
