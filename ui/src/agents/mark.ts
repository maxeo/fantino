// Righe evidenziate da un agente (REQ-388) o da una tappa di un percorso (REQ-396): una per progetto, attaccate alle
// loro righe mentre si scrive. Spariscono con Esc nel testo, con la × della nota o con un'altra evidenziazione.
import { type Extension, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, WidgetType, keymap } from "@codemirror/view";
import { addFileExtension } from "../editor/editor";

/** Righe da `from` a `to` del file `path` del progetto con cartella `root`; `note` solo per `evidenzia`. */
export interface Mark { root: string; path: string; from: number; to: number; note?: string }

/** Evidenziazione di ogni progetto, per cartella. */
const marks = new Map<string, Mark>();
/** Cartella del progetto dei file che si montano. */
let currentRoot = (): string | undefined => undefined;
/** Vista del file mostrato. */
let currentView = (): EditorView | undefined => undefined;

/** Posizioni dell'inizio della prima e dell'ultima riga, che seguono il testo scritto. */
interface Lines { start: number; end: number; note?: string }
const setLines = StateEffect.define<Lines | null>();

class Note extends WidgetType {
  constructor(readonly text: string) { super(); }
  eq(other: Note): boolean { return other.text === this.text; }
  toDOM(view: EditorView): HTMLElement {
    const box = document.createElement("div");
    box.className = "agent-note";
    const who = Object.assign(document.createElement("span"), { className: "who", textContent: "Agente" });
    const text = Object.assign(document.createElement("span"), { className: "text", textContent: this.text });
    const close = Object.assign(document.createElement("button"), { className: "close", textContent: "×", title: "Chiudi la nota" });
    close.onmousedown = (e) => e.preventDefault();
    close.onclick = () => clear(view);
    box.append(who, text, close);
    return box;
  }
  ignoreEvent(): boolean { return true; }
}

const line = Decoration.line({ class: "cm-agent-line" });

function decorate(view: EditorView["state"], l: Lines): DecorationSet {
  const doc = view.doc;
  const first = doc.lineAt(Math.min(l.start, doc.length)).number;
  const last = Math.max(first, doc.lineAt(Math.min(l.end, doc.length)).number);
  const ranges = [];
  if (l.note) ranges.push(Decoration.widget({ widget: new Note(l.note), block: true, side: -1 }).range(doc.line(first).from));
  for (let n = first; n <= last; n++) ranges.push(line.range(doc.line(n).from));
  return Decoration.set(ranges, true);
}

/** Posizioni delle righe di `m` nel testo `doc`; una riga oltre la fine vale l'ultima. */
function linesOf(doc: EditorView["state"]["doc"], m: Mark): Lines {
  const at = (n: number) => doc.line(Math.min(Math.max(n, 1), doc.lines)).from;
  return { start: at(m.from), end: at(m.to), note: m.note };
}

function field(path: string): Extension {
  const state = StateField.define<{ lines: Lines; deco: DecorationSet } | null>({
    create: (s) => {
      const root = currentRoot();
      const m = root === undefined ? undefined : marks.get(root);
      if (!m || m.path !== path) return null;
      const lines = linesOf(s.doc, m);
      return { lines, deco: decorate(s, lines) };
    },
    update: (value, tr) => {
      for (const e of tr.effects) if (e.is(setLines)) return e.value && { lines: e.value, deco: decorate(tr.state, e.value) };
      if (!value || !tr.docChanged) return value;
      const lines = { ...value.lines, start: tr.changes.mapPos(value.lines.start, 1), end: tr.changes.mapPos(value.lines.end, 1) };
      return { lines, deco: decorate(tr.state, lines) };
    },
    provide: (f) => EditorView.decorations.from(f, (v) => v?.deco ?? Decoration.none),
  });
  return [
    state,
    // Le righe che si spostano mentre si scrive restano quelle dell'evidenziazione anche tornando al file.
    EditorView.updateListener.of((u) => {
      const v = u.state.field(state);
      const root = currentRoot();
      const m = root === undefined ? undefined : marks.get(root);
      if (!u.docChanged || !v || !m || m.path !== path) return;
      m.from = u.state.doc.lineAt(v.lines.start).number;
      m.to = u.state.doc.lineAt(v.lines.end).number;
    }),
    keymap.of([{ key: "Escape", run: (view) => (view.state.field(state) ? (clear(view), true) : false) }]),
  ];
}

/** Toglie l'evidenziazione del progetto del file mostrato. */
function clear(view: EditorView): void {
  const root = currentRoot();
  if (root !== undefined) marks.delete(root);
  view.dispatch({ effects: setLines.of(null) });
}

// L'estensione si registra quando si carica il modulo, prima che si ripristinino le schede dell'avvio.
addFileExtension(field);

/** `root`: cartella del progetto attivo; `view`: testo del file mostrato. */
export function setupMarks(root: () => string | undefined, view: () => EditorView | undefined): void {
  currentRoot = root;
  currentView = view;
}

/** Nuova evidenziazione nel progetto: sostituisce la precedente. Il file deve essere già quello mostrato. */
export function mark(m: Mark): void {
  marks.set(m.root, m);
  const v = currentView();
  if (v) v.dispatch({ effects: setLines.of(linesOf(v.state.doc, m)) });
}
