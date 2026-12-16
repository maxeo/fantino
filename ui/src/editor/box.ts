// Selezione a rettangolo da tastiera, come in Visual Studio: Alt+Maiusc e le frecce.
import { EditorSelection, type EditorState, type Extension, Prec, StateEffect, StateField, countColumn, findClusterBreak, findColumn } from "@codemirror/state";
import { type Command, keymap } from "@codemirror/view";

/** Angolo del rettangolo: riga e colonna visibile, anche oltre la fine di una riga corta. */
interface Corner { line: number; col: number }
interface Box { anchor: Corner; head: Corner }

const setBox = StateEffect.define<Box>();
/** Rettangolo in corso; si dimentica appena cambia il testo o la selezione. */
const box = StateField.define<Box | null>({
  create: () => null,
  update(value, tr) {
    for (const e of tr.effects) if (e.is(setBox)) return e.value;
    return tr.docChanged || tr.selection ? null : value;
  },
});

function corner(state: EditorState, pos: number): Corner {
  const line = state.doc.lineAt(pos);
  return { line: line.number, col: countColumn(line.text, state.tabSize, pos - line.from) };
}

/** Si parte dalla selezione che c'è, anche da un rettangolo fatto con il mouse. */
function current(state: EditorState): Box {
  const { ranges } = state.selection;
  return state.field(box) ?? { anchor: corner(state, ranges[0].anchor), head: corner(state, ranges[ranges.length - 1].head) };
}

/** Una selezione per riga; nelle righe più corte del rettangolo il cursore va alla fine. */
function select(state: EditorState, { anchor, head }: Box): EditorSelection {
  const from = Math.min(anchor.line, head.line);
  const to = Math.max(anchor.line, head.line);
  const ranges = [];
  for (let n = from; n <= to; n++) {
    const line = state.doc.line(n);
    const at = (col: number) => line.from + findColumn(line.text, col, state.tabSize);
    ranges.push(EditorSelection.range(at(anchor.col), at(head.col)));
  }
  return EditorSelection.create(ranges, head.line - from);
}

const extend = (lines: number, cols: number): Command => (view) => {
  const { state } = view;
  const { anchor, head } = current(state);
  const line = Math.min(Math.max(head.line + lines, 1), state.doc.lines);
  let col = head.col;
  if (cols) {
    // Non oltre la riga più lunga del rettangolo; un tab si attraversa in un passo.
    let widest = 0;
    let text = "";
    for (let n = Math.min(anchor.line, line); n <= Math.max(anchor.line, line); n++) {
      const t = state.doc.line(n).text;
      const width = countColumn(t, state.tabSize);
      if (width > widest) [widest, text] = [width, t];
    }
    const own = state.doc.line(line).text;
    if (countColumn(own, state.tabSize) >= col + Math.max(cols, 0)) text = own;
    const at = findClusterBreak(text, findColumn(text, col, state.tabSize), cols > 0);
    col = countColumn(text, state.tabSize, at);
  }
  const next = { anchor, head: { line, col } };
  view.dispatch({ selection: select(state, next), effects: setBox.of(next), scrollIntoView: true, userEvent: "select" });
  return true;
};

/** Prima delle scorciatoie predefinite, che con gli stessi tasti duplicano la riga. */
export const boxSelection: Extension = [box, Prec.high(keymap.of([
  { key: "Shift-Alt-ArrowUp", run: extend(-1, 0), preventDefault: true },
  { key: "Shift-Alt-ArrowDown", run: extend(1, 0), preventDefault: true },
  { key: "Shift-Alt-ArrowLeft", run: extend(0, -1), preventDefault: true },
  { key: "Shift-Alt-ArrowRight", run: extend(0, 1), preventDefault: true },
]))];
