// L'unico editor montato: mostra la scheda attiva; le altre tengono solo testo, cronologia e posizione.
import { Annotation, ChangeSet, Compartment, EditorSelection, EditorState, type Extension, type StateEffect, type Text, Transaction } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyField, redo, undo } from "@codemirror/commands";
import { searchKeymap } from "@codemirror/search";
import { unifiedMergeView } from "@codemirror/merge";
import { el } from "../api";
import { common, goTo, multiCursor, theme } from "./setup";
import { completion } from "./complete";
import { find, openFind } from "./find";
import { type Sides, Split, lf, patch } from "./split";
import { writing } from "./writing";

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

/** Punto mostrato; un numero per il confronto affiancato. */
export type Scroll = StateEffect<unknown> | number;

export class Editor {
  readonly view: EditorView;
  private readonly lock = new Compartment();
  private readonly split: Split;

  constructor(parent: HTMLElement, private typed: () => void, private blocked: () => void) {
    this.view = new EditorView({ parent });
    const box = document.createElement("div");
    box.id = "split";
    parent.parentElement!.append(box);
    this.split = new Split(box, (path) => [common(path), keys, find, multiCursor]);
    this.clear();
  }

  /** Testo su cui lavorano ricerca, copia e stato attivo: nel confronto affiancato il lato usato per ultimo. */
  get current(): EditorView {
    return this.split.view ?? this.view;
  }

  get doc(): Text {
    return this.view.state.doc;
  }

  /** Monta il testo di una scheda del file, con la sua cronologia. */
  showFile(path: string, stash: Stash, readonly: boolean, scroll?: Scroll): void {
    this.single();
    this.view.setState(EditorState.create({
      doc: stash.doc,
      selection: stash.selection,
      extensions: [
        common(path), history(), stash.history ? historyField.init(() => stash.history as never) : [], completion(path), writing(path), keys, find, multiCursor,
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

  /** Confronto in sola lettura, in un unico testo o affiancato. */
  showDiff(s: Sides, split: boolean, scroll?: Scroll): void {
    if (split) {
      if (!this.split.view) this.clear();
      el("content").classList.add("split");
      this.split.show(s, typeof scroll === "number" ? scroll : 0);
      return;
    }
    this.single();
    this.view.setState(EditorState.create({
      doc: s.after.text ?? "",
      extensions: [
        common(s.path), keys, find, multiCursor, EditorState.readOnly.of(true),
        unifiedMergeView({ original: lf(s.before.text ?? ""), mergeControls: false, collapseUnchanged: { margin: 4, minSize: 8 } }),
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
    return this.split.view ? this.split.top : this.view.scrollSnapshot();
  }

  setReadonly(readonly: boolean): void {
    if (this.view.state.readOnly !== readonly) this.view.dispatch({ effects: this.lock.reconfigure(EditorState.readOnly.of(readonly)) });
  }

  /** Testo nuovo dal disco: cambia solo la parte diversa, così riga del cursore, scorrimento e cronologia restano. */
  replace(text: string): void {
    const doc = this.view.state.doc;
    const next = doc.toString();
    const part = patch(next, lf(text));
    if (!part) return;
    // Termina il ripristino della scheda prima di leggere le coordinate (REQ-98).
    this.view.lineBlockAtHeight(0);
    const top = this.view.scrollDOM.scrollTop;
    const left = this.view.scrollDOM.scrollLeft;
    const line = doc.lineAt(this.view.state.selection.main.head).number;
    const changes = ChangeSet.of(part, doc.length);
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
    this.single();
    this.view.setState(EditorState.create({ extensions: [theme, EditorView.editable.of(false), EditorState.readOnly.of(true)] }));
  }

  goTo(line: number, endLine = line): void {
    goTo(this.split.after ?? this.view, line, endLine);
  }

  find(replace: boolean): void {
    openFind(this.current, replace);
  }

  selectedText(): string {
    const { state } = this.current;
    return state.sliceDoc(state.selection.main.from, state.selection.main.to);
  }

  focus(): void {
    if (this.split.view) this.split.view.focus();
    else if (this.view.dom.parentElement?.hidden) document.getElementById("mdpreview")?.focus({ preventScroll: true });
    else this.view.focus();
  }

  /** Torna il testo unico. */
  private single(): void {
    el("content").classList.remove("split");
    this.split.clear();
  }

  private restore(scroll?: Scroll): void {
    if (scroll && typeof scroll !== "number") this.view.dispatch({ effects: scroll });
    else this.view.requestMeasure({ read: () => 0, write: () => { this.view.scrollDOM.scrollTo(0, 0); } });
  }
}

/** Testo letto dal disco come documento dell'editor, con le righe separate da `\n`. */
export function toStash(text: string): Stash {
  const doc = EditorState.create({ doc: text }).doc;
  return { doc, selection: EditorSelection.single(0) };
}
