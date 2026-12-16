import { EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap } from "@codemirror/commands";
import { common, goTo } from "./setup";

/** Editor in sola lettura per l'anteprima della ricerca. */
export class Viewer {
  private view: EditorView;

  constructor(parent: HTMLElement) {
    this.view = new EditorView({ parent });
  }

  show(path: string, text: string, line?: number, endLine = line): void {
    this.view.setState(EditorState.create({ doc: text, extensions: [common(path), EditorState.readOnly.of(true), keymap.of(defaultKeymap)] }));
    if (line) goTo(this.view, line, endLine);
  }

  destroy(): void {
    this.view.destroy();
  }
}
