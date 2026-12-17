// Completamento delle parole chiave del linguaggio mentre si scrive (REQ-308).
import {
  type CompletionContext, type CompletionResult, acceptCompletion, autocompletion, closeCompletion, completionStatus, moveCompletionSelection, selectedCompletion, startCompletion,
} from "@codemirror/autocomplete";
import { type Extension, Prec } from "@codemirror/state";
import { type Command, type EditorView, keymap } from "@codemirror/view";
import { placeAt, textAt } from "./place";

/** Lettere prima dell'elenco automatico. */
const FROM = 2;

/** Parola prima del cursore, con i segni che alcuni linguaggi usano nelle parole chiave. */
function typedWord(text: string, kind: string): string {
  const word = kind === "clojure" || kind === "lisp" || /^(css|scss|less|sass)$/.test(kind) ? /[\w-]*$/ : kind.startsWith("objective") ? /@?\w*$/ : /\w*$/;
  return word.exec(text)![0];
}

const source = (path: string) => async (c: CompletionContext): Promise<CompletionResult | null> => {
  const { state, pos } = c;
  const line = state.doc.lineAt(pos);
  const text = line.text.slice(Math.max(0, pos - line.from - 100), pos - line.from);
  // Prima le prove che costano poco: in Razor il punto si trova rileggendo il file.
  if (!c.explicit && !/[\w-]{2}$|@\w$/.test(text)) return null;
  if (state.readOnly || textAt(state, path, pos, -1) !== "code") return null;
  const { kind, markup } = placeAt(state, path, pos);
  if (!kind) return null;
  const typed = typedWord(text, kind);
  const before = text.slice(0, text.length - typed.length).slice(-1);
  if (!c.explicit && (typed.length < FROM || /^\d/.test(typed))) return null;
  // Dopo un punto c'è il nome di un membro; nel markup di Razor il codice comincia con una @.
  if (before === "." || (markup && before !== "@")) return null;
  const { keywords } = await import("./keywords");
  const found = keywords(kind, typed);
  if (c.aborted || !found.length || (found.length === 1 && found[0] === typed)) return null;
  return { from: pos - typed.length, options: found.map((label) => ({ label })), filter: false };
};

/** Con la parola già scritta per intero Invio va a capo, come senza elenco. */
const enter: Command = (view) => {
  const chosen = completionStatus(view.state) === "active" ? selectedCompletion(view.state) : null;
  if (!chosen) return false;
  if (writtenBefore(view, chosen.label)) {
    closeCompletion(view);
    return false;
  }
  return acceptCompletion(view);
};

function writtenBefore(view: EditorView, label: string): boolean {
  const { head } = view.state.selection.main;
  return view.state.sliceDoc(Math.max(0, head - label.length), head) === label && !/\w/.test(view.state.sliceDoc(Math.max(0, head - label.length - 1), head - label.length));
}

export function completion(path: string): Extension {
  return [
    autocompletion({ override: [source(path)], icons: false, defaultKeymap: false, interactionDelay: 0, tooltipClass: () => "keywords" }),
    Prec.highest(keymap.of([
      { key: "Ctrl-Space", run: startCompletion, preventDefault: true },
      { key: "Escape", run: closeCompletion },
      { key: "ArrowDown", run: moveCompletionSelection(true) },
      { key: "ArrowUp", run: moveCompletionSelection(false) },
      { key: "PageDown", run: moveCompletionSelection(true, "page") },
      { key: "PageUp", run: moveCompletionSelection(false, "page") },
      { key: "Enter", run: enter },
      { key: "Tab", run: acceptCompletion },
    ])),
  ];
}
