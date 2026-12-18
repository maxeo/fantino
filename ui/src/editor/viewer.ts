import { EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap } from "@codemirror/commands";
import { unifiedMergeView } from "@codemirror/merge";
import { common, goTo, multiCursor } from "./setup";

/** Editor in sola lettura per l'anteprima della ricerca e per i confronti dei commit. */
export class Viewer {
  private view: EditorView;

  constructor(parent: HTMLElement) {
    this.view = new EditorView({ parent });
  }

  show(path: string, text: string, line?: number, endLine = line, extra: Extension = []): void {
    this.view.setState(EditorState.create({ doc: text, extensions: [common(path), multiCursor, EditorState.readOnly.of(true), keymap.of(defaultKeymap), extra] }));
    if (line) goTo(this.view, line, endLine);
  }

  /** Confronto in un unico testo, come la scheda «(modifiche)». */
  diff(path: string, text: string, original: string): void {
    this.view.setState(EditorState.create({
      doc: text,
      extensions: [
        common(path), multiCursor, EditorState.readOnly.of(true), keymap.of(defaultKeymap),
        unifiedMergeView({ original: original.replace(/\r\n?/g, "\n"), mergeControls: false, collapseUnchanged: { margin: 4, minSize: 8 } }),
      ],
    }));
  }

  destroy(): void {
    this.view.destroy();
  }
}
