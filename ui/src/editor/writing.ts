// Scrittura nel testo di un file: indentazione, parentesi, comandi di riga e commenti come in Rider (REQ-305 - REQ-307,
// REQ-309).
import { closeBrackets, deleteBracketPair } from "@codemirror/autocomplete";
import { deleteLine, moveLineDown, moveLineUp, toggleBlockComment, toggleComment } from "@codemirror/commands";
import { bracketMatching } from "@codemirror/language";
import { highlightSelectionMatches } from "@codemirror/search";
import { type ChangeSpec, Compartment, EditorSelection, EditorState, type Extension, type Line, Prec, type SelectionRange, type StateCommand, type Text } from "@codemirror/state";
import { EditorView, type KeyBinding, keymap } from "@codemirror/view";
import { fileKind } from "./languages";
import { placeAt, textAt } from "./place";

/** Colonne di un tab. */
const TAB = 4;
/** Righe guardate per capire come è indentato un file. */
const SAMPLE = 5000;
const OPEN = "([{";
const CLOSE = ")]}";

const leading = (text: string) => /^[ \t]*/.exec(text)![0];
const isMake = (path: string) => /(^|[\\/])(gnu)?makefile$|\.mk$/i.test(path);

/** Un livello di indentazione: quello che il file usa già (REQ-305). */
export function levelOf(doc: Text, path: string): string {
  let tabs = 0, spaces = 0, before = 0;
  const steps = new Map<number, number>();
  for (let n = 1; n <= Math.min(doc.lines, SAMPLE); n++) {
    const { text } = doc.line(n);
    const pad = leading(text);
    // Le righe vuote e quelle di un commento a blocco non dicono nulla.
    if (pad.length === text.length || text[pad.length] === "*") continue;
    if (pad[0] === "\t") tabs++;
    else if (pad) spaces++;
    const step = pad.length - before;
    if (pad[0] !== "\t" && step > 0) steps.set(step, (steps.get(step) ?? 0) + 1);
    before = pad[0] === "\t" ? 0 : pad.length;
  }
  if (tabs > spaces || (!tabs && !spaces && (fileKind(path) === "go" || isMake(path)))) return "\t";
  const [size] = [...steps].sort(([a, m], [b, n]) => n - m || a - b)[0] ?? [4];
  return " ".repeat(size);
}

/** Righe toccate dalle selezioni; una selezione che finisce a inizio riga non comprende quella riga. */
function linesOf(state: EditorState): Line[] {
  const lines = new Map<number, Line>();
  for (const r of state.selection.ranges) {
    for (let pos = r.from; ; ) {
      const line = state.doc.lineAt(pos);
      if (line.from < r.to || r.empty || line.from === r.from) lines.set(line.number, line);
      pos = line.to + 1;
      if (pos > r.to || pos > state.doc.length) break;
    }
  }
  return [...lines.values()];
}

function shift(path: string, out: boolean): StateCommand {
  return ({ state, dispatch }) => {
    // Tab non porta mai fuori dal testo, nemmeno in sola lettura.
    if (state.readOnly) return true;
    const level = levelOf(state.doc, path);
    if (!out && state.selection.ranges.every((r) => r.empty)) {
      dispatch(state.update(state.changeByRange((r) => {
        const col = r.head - state.doc.lineAt(r.head).from;
        // In mezzo a un livello si arriva al successivo.
        const text = level === "\t" ? level : " ".repeat(level.length - (col % level.length));
        return { changes: { from: r.head, insert: text }, range: EditorSelection.cursor(r.head + text.length) };
      }), { userEvent: "input.indent", scrollIntoView: true }));
      return true;
    }
    const changes: ChangeSpec[] = [];
    for (const line of linesOf(state)) {
      if (!out) {
        if (line.text.trim()) changes.push({ from: line.from, insert: level });
        continue;
      }
      const pad = leading(line.text);
      const spaces = /^ */.exec(pad)![0].length;
      const n = pad[0] === "\t" ? 1 : Math.min(spaces, level === "\t" ? TAB : level.length);
      if (n) changes.push({ from: line.from, to: line.from + n });
    }
    if (changes.length) dispatch(state.update({ changes, userEvent: out ? "delete.dedent" : "input.indent", scrollIntoView: true }));
    return true;
  };
}

/** Vero se prima di `pos` la riga ha una parentesi rimasta aperta. */
function leftOpen(state: EditorState, path: string, line: Line, pos: number): boolean {
  let open = 0;
  for (let i = Math.max(line.from, pos - 2000); i < pos; i++) {
    const c = line.text[i - line.from];
    if (!(OPEN + CLOSE).includes(c) || textAt(state, path, i, 1) !== "code") continue;
    open = OPEN.includes(c) ? open + 1 : Math.max(open - 1, 0);
  }
  return open > 0;
}

function enter(path: string): StateCommand {
  return ({ state, dispatch }) => {
    if (state.readOnly) return false;
    const level = levelOf(state.doc, path);
    dispatch(state.update(state.changeByRange((r) => {
      const line = state.doc.lineAt(r.from);
      const before = line.text.slice(0, r.from - line.from);
      const pad = leading(before);
      const { kind } = placeAt(state, path, r.from);
      const colon = (kind === "python" || kind === "yaml") && /:\s*$/.test(before) && textAt(state, path, line.from + before.trimEnd().length, -1) === "code";
      const inner = pad + (colon || leftOpen(state, path, line, r.from) ? level : "");
      const after = state.doc.lineAt(r.to);
      const rest = after.text.slice(r.to - after.from);
      const to = r.to + leading(rest).length;
      // Fra le due parentesi quella chiusa va su una riga sua.
      const pair = OPEN.indexOf(before.trimEnd().slice(-1) || " ");
      const tail = pair >= 0 && rest.trimStart()[0] === CLOSE[pair] ? `\n${pad}` : "";
      return { changes: { from: r.from, to, insert: state.toText(`\n${inner}${tail}`) }, range: EditorSelection.cursor(r.from + 1 + inner.length) };
    }), { userEvent: "input", scrollIntoView: true }));
    return true;
  };
}

/** Parentesi aperta che corrisponde a una chiusa scritta in `pos`. */
function opener(state: EditorState, path: string, pos: number, close: string): number {
  const open = OPEN[CLOSE.indexOf(close)];
  const from = Math.max(0, pos - 100_000);
  const text = state.sliceDoc(from, pos);
  let depth = 0;
  for (let i = text.length - 1; i >= 0; i--) {
    if ((text[i] !== open && text[i] !== close) || textAt(state, path, from + i, 1) !== "code") continue;
    if (text[i] === close) depth++;
    else if (!depth--) return from + i;
  }
  return -1;
}

/** Una parentesi chiusa all'inizio di una riga torna all'indentazione della riga con quella aperta. */
const align = (path: string) => EditorView.inputHandler.of((view, from, to, text) => {
  const { state } = view;
  const { main, ranges } = state.selection;
  if (text.length !== 1 || !CLOSE.includes(text) || state.readOnly || from !== main.from || to !== main.to) return false;
  const pads = new Map<SelectionRange, string>();
  for (const r of ranges) {
    const line = state.doc.lineAt(r.from);
    if (line.text.slice(0, r.from - line.from).trim()) continue;
    const at = opener(state, path, r.from, text);
    if (at < 0) continue;
    pads.set(r, leading(state.doc.lineAt(at).text));
  }
  if (!pads.size) return false;
  view.dispatch(state.update(state.changeByRange((r) => {
    const pad = pads.get(r);
    // Un cursore in mezzo a una riga scrive soltanto la parentesi.
    if (pad === undefined) return { changes: { from: r.from, to: r.to, insert: text }, range: EditorSelection.cursor(r.from + 1) };
    const start = state.doc.lineAt(r.from).from;
    const insert = pad + text;
    return { changes: { from: start, to: r.to, insert }, range: EditorSelection.cursor(start + insert.length) };
  }), { userEvent: "input.type", scrollIntoView: true }));
  return true;
});

/** Virgolette di stringhe e caratteri; dove non c'è il linguaggio valgono quelle doppie e quelle semplici. */
const QUOTES: Record<string, string> = {
  markdown: "", diff: "", ini: "", latex: "", json: '"', vb: '"', clojure: '"', lisp: '"', julia: '"', cmake: '"', verilog: '"', pascal: "'",
  javascript: "\"'`", typescript: "\"'`", jsx: "\"'`", tsx: "\"'`", go: "\"'`", shell: "\"'`", perl: "\"'`", ruby: "\"'`", php: "\"'`",
};
/** Lettere che possono stare attaccate all'inizio di una stringa. */
const PREFIXES: Record<string, string[]> = {
  python: ["f", "r", "b", "u", "fr", "rf", "br", "rb", "F", "R", "B"], rust: ["b", "r", "br"], cpp: ["L", "u", "U", "u8", "R"], c: ["L", "u", "U", "u8"], sql: ["N"], r: ["r", "R"],
};
/** Commenti che il linguaggio di CodeMirror non dice, o che cambiano secondo il punto del file. */
const LINE_AND_BLOCK = { line: "//", block: { open: "/*", close: "*/" } };
const COMMENTS: Record<string, object> = {
  jsx: LINE_AND_BLOCK, tsx: LINE_AND_BLOCK, javascript: LINE_AND_BLOCK, typescript: LINE_AND_BLOCK, csharp: LINE_AND_BLOCK, php: LINE_AND_BLOCK, protobuf: LINE_AND_BLOCK,
  scss: LINE_AND_BLOCK, less: LINE_AND_BLOCK, cmake: { line: "#" }, ini: { line: "#" }, css: { block: { open: "/*", close: "*/" } },
  // Senza commenti: CodeMirror qui darebbe un errore e su Linux Ctrl+/ selezionerebbe tutto.
  json: {},
};
const MARKUP: Record<string, object> = { razor: { block: { open: "@*", close: "*@" } }, html: { block: { open: "<!--", close: "-->" } }, markdown: { block: { open: "<!--", close: "-->" } } };

function brackets(state: EditorState, path: string, pos: number): object {
  // CodeMirror chiede le coppie a ogni tasto. Markup Razor e C# usano le stesse virgolette e gli stessi prefissi.
  const kind = fileKind(path) === "razor" ? "razor" : placeAt(state, path, pos).kind;
  const text = textAt(state, path, pos, -1);
  let quotes = kind === undefined ? "" : QUOTES[kind] ?? "\"'";
  if (text === "comment") quotes = "";
  // In una stringa conta solo la virgoletta che la chiude.
  else if (text === "string") {
    const own = /["'`]/.exec(state.sliceDoc(stringStart(state, path, pos), pos));
    if (own) quotes = quotes.includes(own[0]) ? own[0] : "";
  }
  // Una selezione si racchiude sempre.
  if (!state.selection.main.empty) quotes = "\"'`";
  return { brackets: [...OPEN, ...quotes], before: ")]}:;>,\"'`", stringPrefixes: PREFIXES[kind ?? ""] ?? [] };
}

/** Dati del linguaggio punto per punto. CodeMirror li chiede a ogni spostamento del cursore: si calcola solo ciò che serve. */
function data(path: string): Extension {
  const file = fileKind(path) ?? "";
  const parts = file === "razor" || file === "html";
  const ini = /\.ini$/i.test(path) ? { line: ";" } : undefined;
  const tokens = (state: EditorState, pos: number) => {
    const { kind, markup } = placeAt(state, path, pos);
    return markup || kind === "markdown" ? MARKUP[file] : ini ?? COMMENTS[kind ?? ""];
  };
  return EditorState.languageData.of((state, pos) => {
    const found = { get closeBrackets() { return brackets(state, path, pos); } };
    if (parts || Object.hasOwn(COMMENTS, file)) Object.defineProperty(found, "commentTokens", { get: () => tokens(state, pos) ?? {} });
    else if (file === "markdown" && tokens(state, pos)) Object.assign(found, { commentTokens: tokens(state, pos) });
    return [found];
  });
}

/** Inizio della stringa che contiene il carattere prima di `pos`. */
function stringStart(state: EditorState, path: string, pos: number): number {
  let at = pos;
  while (at > 0 && textAt(state, path, at, -1) === "string" && pos - at < 1000) at--;
  return at;
}

/** Ctrl+D: la riga sotto di sé o la selezione subito dopo. */
const duplicate: StateCommand = ({ state, dispatch }) => {
  if (state.readOnly) return true;
  const copied = new Set<number>();
  dispatch(state.update(state.changeByRange((r) => {
    if (r.empty) {
      const line = state.doc.lineAt(r.head);
      if (copied.has(line.number)) return { range: r };
      copied.add(line.number);
      return { changes: { from: line.from, insert: line.text + state.lineBreak }, range: EditorSelection.cursor(r.head + line.length + 1) };
    }
    const size = r.to - r.from;
    return { changes: { from: r.to, insert: state.doc.slice(r.from, r.to) }, range: EditorSelection.range(r.anchor + size, r.head + size) };
  }), { userEvent: "input.copyline", scrollIntoView: true }));
  return true;
};

/** Le parole uguali a quella sotto il cursore si evidenziano solo dopo il primo clic o tasto: aprendo un file il
 * cursore sta all'inizio senza che lo si sia messo lì. */
const matchSlot = new Compartment();
const matchesOn = highlightSelectionMatches({ highlightWordAroundCursor: true, wholeWords: true, maxMatches: 10_000 });

/** Se le parole uguali si evidenziano già: tornando alla scheda devono restare come erano. */
export const awake = (state: EditorState): boolean => matchSlot.get(state) === matchesOn;

function matches(on: boolean): Extension {
  const wake = (_: Event, view: EditorView) => {
    if (!awake(view.state)) view.dispatch({ effects: matchSlot.reconfigure(matchesOn) });
  };
  // Osservatori e non gestori: i tasti gestiti dalla tastiera dell'editor non arrivano ai gestori successivi.
  return [matchSlot.of(on ? matchesOn : []), EditorView.domEventObservers({ mousedown: wake, keydown: wake })];
}

export function writing(path: string, awake = false): Extension {
  const keys: KeyBinding[] = [
    { key: "Tab", run: shift(path, false), shift: shift(path, true), preventDefault: true },
    { key: "Enter", run: enter(path), shift: enter(path) },
    { key: "Backspace", run: deleteBracketPair },
    { key: "Mod-d", run: duplicate, preventDefault: true },
    { key: "Mod-y", run: deleteLine, preventDefault: true },
    { key: "Mod-Shift-ArrowUp", run: moveLineUp, preventDefault: true },
    { key: "Mod-Shift-ArrowDown", run: moveLineDown, preventDefault: true },
    { key: "Mod-/", run: toggleComment, preventDefault: true },
    { key: "Mod-Shift-/", run: toggleBlockComment, preventDefault: true },
  ];
  return [
    EditorState.tabSize.of(TAB), Prec.highest(data(path)), closeBrackets(), align(path), bracketMatching(),
    matches(awake),
    // Sulla tastiera italiana «/» si scrive con Maiusc: per il commento a blocco c'è il tasto del tastierino.
    Prec.high(EditorView.domEventHandlers({
      keydown: (e, view) => e.code === "NumpadDivide" && e.ctrlKey && e.shiftKey && !e.altKey && toggleBlockComment(view),
    })),
    Prec.high(keymap.of(keys)),
  ];
}
