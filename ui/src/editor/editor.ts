// L'unico editor montato: mostra la scheda attiva; le altre tengono solo testo, cronologia e posizione.
import { Annotation, ChangeSet, Compartment, EditorSelection, EditorState, type EditorStateConfig, type Extension, type StateEffect, type Text, Transaction } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyField, redo, undo } from "@codemirror/commands";
import { searchKeymap } from "@codemirror/search";
import { unifiedMergeView } from "@codemirror/merge";
import { el } from "../api";
import { type InfoSide, InfoView } from "../files/info";
import { common, goTo, multiCursor, theme, type TextPosition } from "./setup";
import { completion } from "./complete";
import { find, openFind } from "./find";
import { type Sides, Split, lf, patch } from "./split";
import { awake, writing } from "./writing";

/** Stato del testo di una scheda non montata. */
export interface Stash { doc: Text; selection: EditorSelection; history?: unknown; awake?: boolean }

/** Estensioni che altre funzioni (anteprima Markdown, blame) aggiungono a ogni file mostrato in una scheda. */
const fileExtensions: ((path: string) => Extension)[] = [];
export function addFileExtension(make: (path: string) => Extension): void {
  fileExtensions.push(make);
}

/** Cambio arrivato dal disco, non dalla tastiera. */
export const external = Annotation.define<boolean>();
/** Scorciatoie di CodeMirror che in Rider fanno altro (REQ-7): per esempio Ctrl+Shift+K è Push, non cancella la riga.
 * Mod-g porta con sé Shift+Mod-g; Ctrl+F è della ricerca nel file di Fantino. */
const FOREIGN = ["Mod-f", "Mod-d", "Mod-g", "Mod-Alt-g", "Shift-Mod-k", "Ctrl-m"];
// Annulla e ripeti come in Rider su tutti i sistemi: Ctrl+Z e Ctrl+Shift+Z.
const keys = keymap.of([
  { key: "Mod-z", run: undo, preventDefault: true },
  { key: "Mod-Shift-z", run: redo, preventDefault: true },
  ...[...defaultKeymap, ...searchKeymap].filter((k) => !FOREIGN.includes(k.key!)),
]);

/** Testo che si modifica in un confronto. */
export interface Editable { stash: Stash; readonly: boolean }

/** Punto mostrato; un numero per il confronto affiancato. */
export type Scroll = StateEffect<unknown> | number;

export class Editor {
  readonly view: EditorView;
  private readonly lock = new Compartment();
  private readonly split: Split;
  /** Informazioni al posto del testo, per i file che non si mostrano come testo. */
  readonly info: InfoView;

  constructor(parent: HTMLElement, private typed: () => void, private blocked: () => void, status: (text: string) => void) {
    this.view = new EditorView({ parent });
    const box = document.createElement("div");
    box.id = "split";
    const pane = document.createElement("div");
    pane.id = "infopane";
    parent.parentElement!.append(box, pane);
    this.split = new Split(box, (path) => [common(path), keys, find, multiCursor]);
    this.info = new InfoView(pane, status);
    this.clear();
  }

  /** Testo su cui lavorano ricerca, copia e stato attivo: nel confronto affiancato il lato usato per ultimo. */
  get current(): EditorView {
    return this.split.view ?? this.view;
  }

  /** Testo che si modifica: nel confronto affiancato quello di dopo. */
  private get text(): EditorView {
    return this.split.after ?? this.view;
  }

  get doc(): Text {
    return this.text.state.doc;
  }

  /** Cronologia, scrittura e avviso a ogni modifica, per il testo di un file. */
  private writable(path: string, { stash, readonly }: Editable): EditorStateConfig {
    return {
      doc: stash.doc,
      selection: stash.selection,
      extensions: [
        history(), stash.history ? historyField.init(() => stash.history as never) : [], completion(path), writing(path, stash.awake),
        this.lock.of(EditorState.readOnly.of(readonly)),
        EditorView.updateListener.of((u) => {
          if (u.docChanged && !u.transactions.some((tr) => tr.annotation(external))) this.typed();
        }),
        EditorView.domEventHandlers({
          beforeinput: (_, v) => { if (v.state.readOnly) this.blocked(); return false; },
          paste: (_, v) => { if (v.state.readOnly) this.blocked(); return false; },
        }),
      ],
    };
  }

  /** Monta il testo di una scheda del file, con la sua cronologia. */
  showFile(path: string, stash: Stash, readonly: boolean, scroll?: Scroll): void {
    this.single();
    const text = this.writable(path, { stash, readonly });
    this.view.setState(EditorState.create({
      ...text,
      extensions: [common(path), text.extensions!, keys, find, multiCursor, fileExtensions.map((make) => make(path))],
    }));
    this.restore(scroll);
  }

  /** Confronto in un unico testo o affiancato; senza `edit` è in sola lettura. */
  showDiff(s: Sides, split: boolean, scroll?: Scroll, edit?: Editable): void {
    this.hideInfo();
    const text = edit && this.writable(s.path, edit);
    if (split) {
      if (!this.split.view) this.clear();
      el("content").classList.add("split");
      this.split.show(s, typeof scroll === "number" ? scroll : 0, text);
      return;
    }
    this.single();
    this.view.setState(EditorState.create({
      ...(text ?? { doc: s.after.text ?? "" }),
      extensions: [
        common(s.path), text?.extensions ?? EditorState.readOnly.of(true), keys, find, multiCursor,
        unifiedMergeView({ original: lf(s.before.text ?? ""), mergeControls: false, collapseUnchanged: { margin: 4, minSize: 8 } }),
      ],
    }));
    this.restore(scroll);
  }

  /** Stato da conservare quando la scheda non è più quella mostrata. */
  stash(): Stash {
    const s = this.text.state;
    return { doc: s.doc, selection: s.selection, history: s.field(historyField, false), awake: awake(s) };
  }

  /** Punto mostrato, da ridare a `showFile` o `showDiff`. Vale la riga in alto e non i pixel: rimontando il testo le altezze sono ancora stimate. */
  get scroll(): Scroll {
    return this.split.view ? this.split.top : this.view.scrollSnapshot();
  }

  setReadonly(readonly: boolean): void {
    if (this.text.state.readOnly !== readonly) this.text.dispatch({ effects: this.lock.reconfigure(EditorState.readOnly.of(readonly)) });
  }

  /** Testo nuovo dal disco: cambia solo la parte diversa, così riga del cursore, scorrimento e cronologia restano. */
  replace(text: string): void {
    const view = this.text;
    const doc = view.state.doc;
    const next = doc.toString();
    const part = patch(next, lf(text));
    if (!part) return;
    // Termina il ripristino della scheda prima di leggere le coordinate (REQ-98).
    view.lineBlockAtHeight(0);
    const top = view.scrollDOM.scrollTop;
    const left = view.scrollDOM.scrollLeft;
    const line = doc.lineAt(view.state.selection.main.head).number;
    const changes = ChangeSet.of(part, doc.length);
    const after = changes.apply(doc);
    view.dispatch({
      changes, selection: { anchor: after.line(Math.min(line, after.lines)).from },
      annotations: [external.of(true), Transaction.addToHistory.of(false)],
    });
    // CodeMirror riallinea il testo alla parte cambiata durante la misura.
    view.lineBlockAtHeight(0);
    view.scrollDOM.scrollTo(left, top);
  }

  clear(): void {
    this.single();
    this.view.setState(EditorState.create({ extensions: [theme, EditorView.editable.of(false), EditorState.readOnly.of(true)] }));
  }

  goTo(line: number | TextPosition, endLine?: number): void {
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

  /** Informazioni del file, o delle sue due versioni, al posto del testo; l'editor resta vuoto. */
  showInfo(sides: InfoSide[]): void {
    this.clear();
    el("content").classList.add("info");
    void this.info.show(sides);
  }

  private hideInfo(): void {
    el("content").classList.remove("info");
    this.info.clear();
  }

  /** Torna il testo unico. */
  private single(): void {
    this.hideInfo();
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
