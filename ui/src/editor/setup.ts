// Parti comuni a tutti gli editor: linguaggi, colori e tema.
import { Compartment, EditorState, type Extension, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, drawSelection, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars, lineNumbers, rectangularSelection } from "@codemirror/view";
import { HighlightStyle, Language, StreamLanguage, foldGutter, syntaxHighlighting } from "@codemirror/language";
import { css } from "@codemirror/legacy-modes/mode/css";
import { javascript, json, typescript } from "@codemirror/legacy-modes/mode/javascript";
import { html, xml } from "@codemirror/legacy-modes/mode/xml";
import { powerShell } from "@codemirror/legacy-modes/mode/powershell";
import { python } from "@codemirror/legacy-modes/mode/python";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { yaml } from "@codemirror/legacy-modes/mode/yaml";
import { tags as t } from "@lezer/highlight";
import { boxSelection } from "./box";
import { csharp } from "./csharp";
import { razor } from "./razor";

const XML = ["xml", "csproj", "props", "targets", "config", "resx", "xaml", "svg"];
/** Un solo linguaggio per tipo di file, condiviso da tutte le schede. */
const languages = new Map<string, Extension>();

function create(ext: string): Extension {
  if (ext === "razor" || ext === "cshtml") return razor;
  if (ext === "cs") return csharp;
  if (ext === "css") return StreamLanguage.define(css);
  if (ext === "js" || ext === "mjs" || ext === "cjs") return StreamLanguage.define(javascript);
  if (ext === "ts") return StreamLanguage.define(typescript);
  if (ext === "py") return StreamLanguage.define(python);
  if (ext === "md") return lazy(ext, () => import("../markdown/language").then((m) => m.markdown));
  if (ext === "json") return StreamLanguage.define(json);
  if (ext === "html") return StreamLanguage.define(html);
  if (ext === "ps1") return StreamLanguage.define(powerShell);
  if (ext === "yml" || ext === "yaml") return StreamLanguage.define(yaml);
  if (XML.includes(ext)) return StreamLanguage.define(xml);
  return [];
}

export function language(path: string): Extension {
  const ext = path.slice(path.lastIndexOf(".") + 1).toLowerCase();
  let l = languages.get(ext);
  if (!l) {
    l = create(ext);
    if (!Array.isArray(l) || l.length) languages.set(ext, l);
  }
  return l;
}

/** Linguaggio caricato solo quando serve: fino ad allora il testo resta senza colori. */
function lazy(ext: string, load: () => Promise<Extension>): Extension {
  const slot = new Compartment();
  return [slot.of([]), ViewPlugin.define((view) => {
    let alive = true;
    void load().then((l) => {
      languages.set(ext, l);
      if (alive) view.dispatch({ effects: slot.reconfigure(l) });
    });
    return { destroy: () => { alive = false; } };
  })];
}

/** Nomi dei blocchi di codice Markdown (REQ-115) che non coincidono con l'estensione dei file. */
const ALIASES: Record<string, string> = {
  csharp: "cs", "c#": "cs", cshtml: "razor", javascript: "js", mjs: "js", jsx: "js", typescript: "ts", tsx: "ts", python: "py",
  powershell: "ps1", ps: "ps1", pwsh: "ps1", yml: "yaml", htm: "html", bash: "sh", shell: "sh", zsh: "sh",
};
let sh: Language | undefined;

/** Linguaggio di un blocco di codice dal testo dopo i tre apici; `undefined` se non è riconosciuto. */
export function codeLanguage(info: string): Language | undefined {
  const name = info.trim().split(/[\s{,]/)[0].toLowerCase();
  const ext = Object.hasOwn(ALIASES, name) ? ALIASES[name] : name;
  // I file .sh restano senza colori: la shell serve solo nei blocchi di codice.
  if (ext === "sh") return (sh ??= StreamLanguage.define(shell));
  if (!ext || ext === "md") return undefined;
  const l = language(`x.${ext}`);
  return l instanceof Language ? l : undefined;
}

// Colori dell'editor di Darcula Solid; dove il tema non li ridefinisce valgono quelli di Darcula.
export const colors = HighlightStyle.define([
  { tag: t.keyword, color: "#cc7832", fontWeight: "bold" },
  { tag: [t.typeName, t.standard(t.typeName), t.atom, t.bool], color: "#cc7832", fontWeight: "bold" },
  { tag: [t.string, t.special(t.string)], color: "#8ea765" },
  { tag: t.comment, color: "#8a8a8a", fontStyle: "italic" },
  { tag: t.number, color: "#6897bb" },
  { tag: t.function(t.variableName), color: "#ffc66d" },
  { tag: [t.propertyName, t.special(t.variableName)], color: "#a782bb" },
  { tag: [t.tagName, t.angleBracket], color: "#e8bf6a" },
  { tag: t.attributeName, color: "#bababa" },
  { tag: t.meta, color: "#bbb529" },
  // Markdown
  { tag: t.heading, color: "#cc7832", fontWeight: "bold" },
  { tag: t.strong, fontWeight: "bold" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strikethrough, textDecoration: "line-through" },
  { tag: t.link, color: "#589df6" },
  { tag: t.url, color: "#589df6", textDecoration: "underline" },
  { tag: t.monospace, color: "#d6bf55" },
  { tag: t.quote, color: "#a8a8a8", fontStyle: "italic" },
  { tag: [t.processingInstruction, t.contentSeparator], color: "#cc7832" },
  { tag: t.labelName, color: "#a782bb" },
]);

export const theme = EditorView.theme({
  "&": { backgroundColor: "#1c1c1c", color: "#cfd2d5", fontSize: "13px" },
  ".cm-scroller": { fontFamily: "var(--mono)", lineHeight: "1.45" },
  ".cm-gutters": { backgroundColor: "#1c1c1c", color: "#5e6063", border: "none" },
  ".cm-activeLine": { backgroundColor: "#32333580" },
  ".cm-activeLineGutter": { backgroundColor: "#323335" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground": { background: "#176081" },
  ".cm-cursor": { borderLeftColor: "#f7f7f7" },
  ".cm-changedLine, &.cm-merge-b .cm-changedLine": { backgroundColor: "#26352a" },
  ".cm-deletedChunk": { backgroundColor: "#3d2a2b" },
  "&.cm-merge-b .cm-changedText, .cm-changedText": { background: "#3a5c41" },
  ".cm-deletedChunk .cm-deletedText": { background: "#6b3a3c" },
  ".cm-collapsedLines": { background: "#252526", color: "#9192a3" },
  ".cm-target": { backgroundColor: "#3a3826" },
  ".cm-searchMatch": { backgroundColor: "#32593d", outline: "1px solid #3d7a4d" },
  ".cm-searchMatch-selected": { backgroundColor: "#155221" },
  ".cm-panels": { backgroundColor: "#252526", color: "#cfd2d5" },
  ".cm-panels-top": { borderBottom: "1px solid #3d3e40" },
  "&.cm-focused": { outline: "none" },
}, { dark: true });

const setTarget = StateEffect.define<number[]>();
const target = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    for (const e of tr.effects) if (e.is(setTarget)) return Decoration.set(e.value.map((at) => Decoration.line({ class: "cm-target" }).range(at)));
    return deco.map(tr.changes);
  },
  provide: (f) => EditorView.decorations.from(f),
});

/** Frasi di CodeMirror che compaiono nei suggerimenti o si leggono con un lettore dello schermo (REQ-6). */
const phrases = EditorState.phrases.of({
  "$ unchanged lines": "$ righe invariate",
  "Fold line": "Ripiega il blocco",
  "Unfold line": "Riapri il blocco",
  unfold: "riapri",
  "folded code": "codice ripiegato",
  "Folded lines": "Righe ripiegate",
  "Unfolded lines": "Righe riaperte",
  to: "-",
  "Control character": "Carattere di controllo",
  "current match": "corrispondenza attuale",
  "on line": "alla riga",
  "replaced match on line $": "sostituita la corrispondenza alla riga $",
  "replaced $ matches": "sostituite $ corrispondenze",
});

/** Aspetto comune: numeri di riga, ripiegamento, riga del cursore, colori. */
export function common(path: string): Extension {
  return [
    lineNumbers(), foldGutter(), highlightSpecialChars(), drawSelection({ cursorBlinkRate: 0 }), highlightActiveLine(), highlightActiveLineGutter(),
    phrases, language(path), syntaxHighlighting(colors), theme, target,
  ];
}

/** Più cursori: Alt e trascinamento o Alt+Maiusc+frecce per un rettangolo, Alt+Maiusc+clic per aggiungerne uno. */
export const multiCursor: Extension = [
  EditorState.allowMultipleSelections.of(true), rectangularSelection(), boxSelection,
  EditorView.clickAddsSelectionRange.of((e) => e.altKey && e.shiftKey),
];

/** Porta il cursore alla riga ed evidenzia le righe da `line` a `endLine`. */
export function goTo(view: EditorView, line: number, endLine = line): void {
  const doc = view.state.doc;
  const clamp = (n: number) => Math.min(Math.max(n, 1), doc.lines);
  const starts: number[] = [];
  for (let n = clamp(line); n <= clamp(endLine); n++) starts.push(doc.line(n).from);
  const at = starts[0];
  view.dispatch({ selection: { anchor: at }, effects: [EditorView.scrollIntoView(at, { y: "center" }), setTarget.of(starts)] });
}
