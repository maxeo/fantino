// L'unico editor montato: mostra la scheda attiva; le altre tengono solo testo, cronologia e posizione.
import { Annotation, ChangeSet, Compartment, EditorSelection, EditorState, type Extension, type StateEffect, type Text, Transaction } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyField, redo, undo } from "@codemirror/commands";
import { searchKeymap } from "@codemirror/search";
import { unifiedMergeView } from "@codemirror/merge";
import { common, goTo, multiCursor, theme } from "./setup";
import { find, openFind } from "./find";

/** Stato del testo di una scheda non montata. */
export interface Stash { doc: Text; selection: EditorSelection; history?: unknown }

/** Estensioni che altre funzioni (anteprima Markdown, blame) aggiungono a ogni file mostrato in una scheda. */
const fileExtensions: ((path: string) => Extension)[] = [];
export function addFileExtension(make: (path: string) => Extension): void {
  fileExtensions.push(make);
}

/** Cambio arrivato dal disco, non dalla tastiera. */
const external = Annotation.define<boolean>();
/** Scorciatoie di CodeMirror che in Rider fanno altro (REQ-7): per esempio Ctrl+Shift+K è Push, non cancella la riga.
 * Mod-g porta con sé Shift+Mod-g; Ctrl+F è della ricerca nel file di Fantino. */
const FOREIGN = ["Mod-f", "Mod-d", "Mod-g", "Mod-Alt-g", "Shift-Mod-k", "Ctrl-m"];
// Annulla e ripeti come in Rider su tutti i sistemi: Ctrl+Z e Ctrl+Shift+Z.
const keys = keymap.of([
  { key: "Mod-z", run: undo, preventDefault: true },
  { key: "Mod-Shift-z", run: redo, preventDefault: true },
  ...[...defaultKeymap, ...searchKeymap].filter((k) => !FOREIGN.includes(k.key!)),
]);

export type Scroll = StateEffect<unknown>;

export class Editor {
  readonly view: EditorView;
  private readonly lock = new Compartment();

  constructor(parent: HTMLElement, private typed: () => void, private blocked: () => void) {
    this.view = new EditorView({ parent });
    this.clear();
  }

  get doc(): Text {
    return this.view.state.doc;
  }

  /** Monta il testo di una scheda del file, con la sua cronologia. */
  showFile(path: string, stash: Stash, readonly: boolean, scroll?: Scroll): void {
    this.view.setState(EditorState.create({
      doc: stash.doc,
      selection: stash.selection,
      extensions: [
        common(path), history(), stash.history ? historyField.init(() => stash.history as never) : [], keys, find, multiCursor,
        this.lock.of(EditorState.readOnly.of(readonly)),
        EditorView.updateListener.of((u) => {
          if (u.docChanged && !u.transactions.some((tr) => tr.annotation(external))) this.typed();
        }),
        EditorView.domEventHandlers({
          beforeinput: (_, v) => { if (v.state.readOnly) this.blocked(); return false; },
          paste: (_, v) => { if (v.state.readOnly) this.blocked(); return false; },
        }),
        fileExtensions.map((make) => make(path)),
      ],
    }));
    this.restore(scroll);
  }

  /** Confronto in sola lettura con il testo dell'ultimo commit. */
  showDiff(path: string, text: string, original: string, scroll?: Scroll): void {
    this.view.setState(EditorState.create({
      doc: text,
      extensions: [
        common(path), keys, find, multiCursor, EditorState.readOnly.of(true),
        unifiedMergeView({ original: original.replace(/\r\n?/g, "\n"), mergeControls: false, collapseUnchanged: { margin: 4, minSize: 8 } }),
      ],
    }));
    this.restore(scroll);
  }

  /** Stato da conservare quando la scheda non è più quella mostrata. */
  stash(): Stash {
    const s = this.view.state;
    return { doc: s.doc, selection: s.selection, history: s.field(historyField, false) };
  }

  /** Punto mostrato, da ridare a `showFile` o `showDiff`. Vale la riga in alto e non i pixel: rimontando il testo le altezze sono ancora stimate. */
  get scroll(): Scroll {
    return this.view.scrollSnapshot();
  }

  setReadonly(readonly: boolean): void {
    if (this.view.state.readOnly !== readonly) this.view.dispatch({ effects: this.lock.reconfigure(EditorState.readOnly.of(readonly)) });
  }

  /** Testo nuovo dal disco: cambia solo la parte diversa, così riga del cursore, scorrimento e cronologia restano. */
  replace(text: string): void {
    const doc = this.view.state.doc;
    const next = doc.toString();
    const fresh = text.replace(/\r\n?/g, "\n");
    if (next === fresh) return;
    let start = 0;
    while (start < next.length && start < fresh.length && next.charCodeAt(start) === fresh.charCodeAt(start)) start++;
    let end = 0;
    while (end < next.length - start && end < fresh.length - start && next.charCodeAt(next.length - 1 - end) === fresh.charCodeAt(fresh.length - 1 - end)) end++;
    // Termina il ripristino della scheda prima di leggere le coordinate (REQ-98).
    this.view.lineBlockAtHeight(0);
    const top = this.view.scrollDOM.scrollTop;
    const left = this.view.scrollDOM.scrollLeft;
    const line = doc.lineAt(this.view.state.selection.main.head).number;
    const changes = ChangeSet.of({ from: start, to: next.length - end, insert: fresh.slice(start, fresh.length - end) }, doc.length);
    const after = changes.apply(doc);
    this.view.dispatch({
      changes, selection: { anchor: after.line(Math.min(line, after.lines)).from },
      annotations: [external.of(true), Transaction.addToHistory.of(false)],
    });
    // CodeMirror riallinea il testo alla parte cambiata durante la misura.
    this.view.lineBlockAtHeight(0);
    this.view.scrollDOM.scrollTo(left, top);
  }

  clear(): void {
    this.view.setState(EditorState.create({ extensions: [theme, EditorView.editable.of(false), EditorState.readOnly.of(true)] }));
  }

  goTo(line: number, endLine = line): void {
    goTo(this.view, line, endLine);
  }

  find(replace: boolean): void {
    openFind(this.view, replace);
  }

  selectedText(): string {
    const { from, to } = this.view.state.selection.main;
    return this.view.state.sliceDoc(from, to);
  }

  focus(): void {
    if (this.view.dom.parentElement?.hidden) document.getElementById("mdpreview")?.focus({ preventScroll: true });
    else this.view.focus();
  }

  private restore(scroll?: Scroll): void {
    if (scroll) this.view.dispatch({ effects: scroll });
    else this.view.requestMeasure({ read: () => 0, write: () => { this.view.scrollDOM.scrollTo(0, 0); } });
  }
}

/** Testo letto dal disco come documento dell'editor, con le righe separate da `\n`. */
export function toStash(text: string): Stash {
  const doc = EditorState.create({ doc: text }).doc;
  return { doc, selection: EditorSelection.single(0) };
}
