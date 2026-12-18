// Parti comuni a tutti gli editor: linguaggi, colori e tema.
import { ChangeSet, Compartment, EditorState, type Extension, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, drawSelection, highlightActiveLine, highlightActiveLineGutter, highlightSpecialChars, lineNumbers, rectangularSelection } from "@codemirror/view";
import { HighlightStyle, type Language, foldGutter, foldedRanges, forceParsing, language as parser, syntaxHighlighting, syntaxTreeAvailable, unfoldEffect } from "@codemirror/language";
import { getChunks, getOriginalDoc, updateOriginalDoc } from "@codemirror/merge";
import { tags as t } from "@lezer/highlight";
import { boxSelection } from "./box";
import { codeKind, fileKind, load } from "./languages";

/** Un solo linguaggio per tipo di file, condiviso da tutte le schede. */
const languages = new Map<string, Extension>();

export function language(path: string): Extension {
  const kind = fileKind(path);
  if (!kind) return [];
  let l = languages.get(kind);
  if (!l) {
    const found = load(kind);
    l = found instanceof Promise ? lazy(kind, found) : found ?? [];
    languages.set(kind, l);
  }
  return l;
}

/** Linguaggio caricato solo quando serve (REQ-187): fino ad allora il testo resta senza colori. */
function lazy(kind: string, loading: Promise<Language | undefined>): Extension {
  const slot = new Compartment();
  return [slot.of([]), ViewPlugin.define((view) => {
    let alive = true;
    void loading.then((l) => {
      languages.set(kind, l ?? []);
      if (!alive || !l) return;
      const effects: StateEffect<unknown>[] = [slot.reconfigure(l)];
      // Il confronto unificato disegna le righe tolte una volta sola: si ricalcola perché prendano i colori.
      if (getChunks(view.state) && !view.dom.closest(".cm-mergeView")) {
        const doc = getOriginalDoc(view.state);
        effects.push(updateOriginalDoc.of({ doc, changes: ChangeSet.of({ from: 0, to: doc.length, insert: doc }, doc.length) }));
      }
      view.dispatch({ effects });
    });
    return { destroy: () => { alive = false; } };
  })];
}

/** Testo analizzato oltre la parte visibile perché scorrendo compaia già colorato. */
const AHEAD = 30_000;
/** Distanza entro cui conviene analizzare fino alle righe visibili invece di lasciarle saltare a CodeMirror, che salta
 * oltre i 100.000 caratteri. */
const NEAR = 90_000;

/** Analisi del testo durante lo scorrimento: quella di CodeMirror aspetta che il programma sia libero, cioè la fine dello
 * scorrimento, e intanto le righe nuove restano senza colori. */
const parseAhead = ViewPlugin.define((view) => {
  let frame = 0;
  /** Fotogrammi rimasti per la lettura dopo l'ultimo spostamento: non continua all'infinito su file enormi. */
  let left = 0;
  const step = () => {
    frame = 0;
    if (!view.state.facet(parser) || left-- <= 0) return;
    const { from, to } = view.viewport;
    const upto = Math.min(view.state.doc.length, to + AHEAD + (to - from));
    if (!syntaxTreeAvailable(view.state, to)) {
      // Dopo un salto lontano l'analisi forzata ripartirebbe dall'inizio del file: CodeMirror invece salta alle righe
      // visibili e le colora per prime.
      if (!syntaxTreeAvailable(view.state, Math.max(0, from - NEAR))) return;
      forceParsing(view, to, 50);
    } else if (!syntaxTreeAvailable(view.state, upto)) forceParsing(view, upto, 15);
    else return;
    if (left > 0) frame = requestAnimationFrame(step);
  };
  return {
    update(u) {
      if (!u.viewportChanged) return;
      left = 60;
      if (!frame) frame = requestAnimationFrame(step);
    },
    destroy: () => cancelAnimationFrame(frame),
  };
});

/** Linguaggio di un blocco di codice dal testo dopo i tre apici (REQ-115): subito se è pronto, altrimenti la promessa
 * del suo arrivo; `undefined` se non è riconosciuto. */
export function codeLanguage(info: string): Language | Promise<Language | undefined> | undefined {
  const kind = codeKind(info);
  return kind ? load(kind) : undefined;
}

// Colori dell'editor di Darcula Solid; dove il tema non li ridefinisce valgono quelli di Darcula.
export const colors = HighlightStyle.define([
  { tag: t.keyword, color: "#cc7832", fontWeight: "bold" },
  { tag: [t.typeName, t.standard(t.typeName), t.atom, t.bool], color: "#cc7832", fontWeight: "bold" },
  { tag: [t.string, t.special(t.string), t.regexp], color: "#8ea765" },
  { tag: t.comment, color: "#8a8a8a", fontStyle: "italic" },
  { tag: t.number, color: "#6897bb" },
  { tag: [t.function(t.variableName), t.macroName], color: "#ffc66d" },
  { tag: [t.propertyName, t.special(t.variableName)], color: "#a782bb" },
  { tag: t.special(t.separator), color: "#cc7832" },
  { tag: [t.tagName, t.angleBracket], color: "#e8bf6a" },
  { tag: t.attributeName, color: "#bababa" },
  { tag: t.meta, color: "#bbb529" },
  // Righe aggiunte e tolte dei diff, come nella vista Modifiche.
  { tag: t.inserted, color: "#73a763" },
  { tag: t.deleted, color: "#d1605c" },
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
  // Fondi trasparenti: la selezione sta sotto il testo e deve vedersi anche sulle righe cambiate.
  ".cm-changedLine, &.cm-merge-b .cm-changedLine": { backgroundColor: "#4e996233" },
  "&.cm-merge-a .cm-changedLine": { backgroundColor: "#a0545840" },
  ".cm-deletedChunk": { backgroundColor: "#3d2a2b" },
  "&.cm-merge-b .cm-changedText, .cm-changedText": { background: "#69b7774d" },
  ".cm-deletedChunk .cm-deletedText": { background: "#6b3a3c" },
  ".cm-collapsedLines": { background: "#252526", color: "#9192a3" },
  ".cm-target": { backgroundColor: "#3a3826" },
  ".cm-nav-target": { animation: "nav-target 1s ease-out both" },
  ".cm-searchMatch": { backgroundColor: "#32593d", outline: "1px solid #3d7a4d" },
  ".cm-searchMatch-selected": { backgroundColor: "#155221" },
  ".cm-matchingBracket, &.cm-focused .cm-matchingBracket": { backgroundColor: "#3b514d", outline: "1px solid #5c7f79" },
  ".cm-nonmatchingBracket, &.cm-focused .cm-nonmatchingBracket": { backgroundColor: "#7a2f31" },
  ".cm-selectionMatch": { backgroundColor: "#3a4048" },
  ".cm-selectionMatch-main": { backgroundColor: "transparent" },
  ".cm-tooltip": { backgroundColor: "#2b2b2d", color: "#cfd2d5", border: "1px solid #4a4b4e", borderRadius: "5px" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": { fontFamily: "var(--mono)", maxHeight: "13em" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": { padding: "2px 10px" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": { backgroundColor: "#176081", color: "#fff" },
  ".cm-completionMatchedText": { textDecoration: "none", fontWeight: "bold" },
  ".cm-panels": { backgroundColor: "#252526", color: "#cfd2d5" },
  ".cm-panels-top": { borderBottom: "1px solid #3d3e40" },
  "&.cm-focused": { outline: "none" },
}, { dark: true });

const setTarget = StateEffect.define<{ lines: number[]; name?: [number, number] }>();
const target = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    for (const e of tr.effects) if (e.is(setTarget)) {
      if (e.value.name) return Decoration.set([Decoration.mark({ class: "cm-nav-target" }).range(...e.value.name)]);
      return Decoration.set(e.value.lines.map((at) => Decoration.line({ class: "cm-target" }).range(at)));
    }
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
  Completions: "Parole chiave",
});

/** Aspetto comune: numeri di riga, ripiegamento, riga del cursore, colori. */
export function common(path: string): Extension {
  return [
    lineNumbers(), foldGutter(), highlightSpecialChars(), drawSelection({ cursorBlinkRate: 0 }), highlightActiveLine(), highlightActiveLineGutter(),
    phrases, language(path), parseAhead, syntaxHighlighting(colors), theme, target,
  ];
}

/** Più cursori: Alt e trascinamento o Alt+Maiusc+frecce per un rettangolo, Alt+Maiusc+clic per aggiungerne uno. */
export const multiCursor: Extension = [
  EditorState.allowMultipleSelections.of(true), rectangularSelection(), boxSelection,
  EditorView.clickAddsSelectionRange.of((e) => e.altKey && e.shiftKey),
];

export interface TextPosition { line: number; column: number; len?: number }

/** Porta il cursore a una riga di ricerca o alla posizione precisa di un salto. */
export function goTo(view: EditorView, where: number | TextPosition, endLine?: number): void {
  const doc = view.state.doc;
  const clamp = (n: number) => Math.min(Math.max(n, 1), doc.lines);
  if (typeof where !== "number") {
    const line = doc.line(clamp(where.line));
    const from = Math.min(line.from + Math.max(0, where.column - 1), line.to);
    const to = Math.min(from + (where.len ?? 0), line.to);
    const shown = view.lineBlockAt(from);
    const rect = view.scrollDOM.getBoundingClientRect();
    const top = view.documentTop + shown.top;
    const scroll = top < rect.top || view.documentTop + shown.bottom > rect.bottom;
    const unfold: StateEffect<unknown>[] = [];
    foldedRanges(view.state).between(from, from, (from, to) => { unfold.push(unfoldEffect.of({ from, to })); });
    view.dispatch({
      selection: { anchor: to, head: from },
      effects: [
        ...unfold,
        EditorView.scrollIntoView(from, { y: scroll ? "center" : "nearest" }),
        setTarget.of({ lines: [], name: to > from ? [from, to] : undefined }),
      ],
    });
    return;
  }
  const starts: number[] = [];
  for (let n = clamp(where); n <= clamp(endLine ?? where); n++) starts.push(doc.line(n).from);
  const at = starts[0];
  view.dispatch({ selection: { anchor: at }, effects: [EditorView.scrollIntoView(at, { y: "center" }), setTarget.of({ lines: starts })] });
}
