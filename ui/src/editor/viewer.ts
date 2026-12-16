import { EditorState, type Extension, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, drawSelection, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars, keymap, lineNumbers } from "@codemirror/view";
import { HighlightStyle, StreamLanguage, foldGutter, syntaxHighlighting } from "@codemirror/language";
import { defaultKeymap } from "@codemirror/commands";
import { search, searchKeymap } from "@codemirror/search";
import { unifiedMergeView } from "@codemirror/merge";
import { css } from "@codemirror/legacy-modes/mode/css";
import { javascript, json } from "@codemirror/legacy-modes/mode/javascript";
import { html, xml } from "@codemirror/legacy-modes/mode/xml";
import { powerShell } from "@codemirror/legacy-modes/mode/powershell";
import { yaml } from "@codemirror/legacy-modes/mode/yaml";
import { tags as t } from "@lezer/highlight";
import { csharp } from "./csharp";
import { razor } from "./razor";

const XML = ["xml", "csproj", "props", "targets", "config", "resx", "xaml", "svg"];

function language(path: string): Extension {
  const ext = path.slice(path.lastIndexOf(".") + 1).toLowerCase();
  if (ext === "razor" || ext === "cshtml") return razor;
  if (ext === "cs") return csharp;
  if (ext === "css") return StreamLanguage.define(css);
  if (ext === "js" || ext === "ts") return StreamLanguage.define(javascript);
  if (ext === "json") return StreamLanguage.define(json);
  if (ext === "html") return StreamLanguage.define(html);
  if (ext === "ps1") return StreamLanguage.define(powerShell);
  if (ext === "yml" || ext === "yaml") return StreamLanguage.define(yaml);
  if (XML.includes(ext)) return StreamLanguage.define(xml);
  return [];
}

// Colori dell'editor di Darcula Solid; dove il tema non li ridefinisce valgono quelli di Darcula.
const colors = HighlightStyle.define([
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
]);

const theme = EditorView.theme({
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

export class Viewer {
  private view: EditorView;
  private current = { path: "", text: "", original: undefined as string | undefined };

  constructor(parent: HTMLElement) {
    this.view = new EditorView({ parent });
  }

  /** `original`: se presente, mostra le differenze rispetto a quel testo. */
  show(path: string, text: string, line?: number, endLine = line, original?: string): void {
    this.current = { path, text, original };
    this.view.setState(EditorState.create({
      doc: text,
      extensions: [
        lineNumbers(), foldGutter(), highlightSpecialChars(), drawSelection({ cursorBlinkRate: 0 }), highlightActiveLine(), highlightActiveLineGutter(),
        EditorState.readOnly.of(true), EditorState.phrases.of({ "$ unchanged lines": "$ righe invariate" }), search({ top: true }), keymap.of([...defaultKeymap, ...searchKeymap]),
        language(path), syntaxHighlighting(colors), theme, target,
        original === undefined ? [] : unifiedMergeView({ original: original.replace(/\r\n?/g, "\n"), mergeControls: false, collapseUnchanged: { margin: 4, minSize: 8 } }),
      ],
    }));
    if (line) this.goTo(line, endLine);
  }

  /** Stesso file con il contenuto riletto dal disco, senza perdere la posizione. */
  refresh(text: string, original?: string): void {
    if (text === this.current.text && original === this.current.original) return;
    const top = this.view.scrollDOM.scrollTop;
    const line = this.view.state.doc.lineAt(this.view.state.selection.main.head).number;
    this.show(this.current.path, text, undefined, undefined, original);
    const doc = this.view.state.doc;
    this.view.dispatch({ selection: { anchor: doc.line(Math.min(line, doc.lines)).from } });
    this.view.requestMeasure({ read: () => 0, write: () => { this.view.scrollDOM.scrollTop = top; } });
  }

  clear(): void {
    this.current = { path: "", text: "", original: undefined };
    this.view.setState(EditorState.create({ extensions: [theme, EditorView.editable.of(false)] }));
  }

  destroy(): void {
    this.view.destroy();
  }

  goTo(line: number, endLine = line): void {
    const doc = this.view.state.doc;
    const clamp = (n: number) => Math.min(Math.max(n, 1), doc.lines);
    const starts: number[] = [];
    for (let n = clamp(line); n <= clamp(endLine); n++) starts.push(doc.line(n).from);
    const at = starts[0];
    this.view.dispatch({ selection: { anchor: at }, effects: [EditorView.scrollIntoView(at, { y: "center" }), setTarget.of(starts)] });
  }

  selectedText(): string {
    const { from, to } = this.view.state.selection.main;
    return this.view.state.sliceDoc(from, to);
  }

  focus(): void {
    this.view.focus();
  }
}
