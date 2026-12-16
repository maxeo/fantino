// Taglia, Copia, Incolla e Seleziona tutto nel testo dei file e nelle caselle di testo.
import { EditorView } from "@codemirror/view";
import { selectAll } from "@codemirror/commands";
import { type MenuItem, addMenu } from "./context";

type Field = HTMLInputElement | HTMLTextAreaElement;

const items = (o: { selected: boolean; editable: boolean; cut: () => void; copy: () => void; paste: () => void; all: () => void }): MenuItem[] => [
  { label: "Taglia", keys: "Ctrl+X", disabled: !o.selected || !o.editable, run: o.cut },
  { label: "Copia", keys: "Ctrl+C", disabled: !o.selected, run: o.copy },
  { label: "Incolla", keys: "Ctrl+V", disabled: !o.editable, run: o.paste },
  { label: "Seleziona tutto", keys: "Ctrl+A", run: o.all },
];

const write = (text: string) => void navigator.clipboard.writeText(text).catch(() => undefined);
const read = () => navigator.clipboard.readText().catch(() => "");

function editor(view: EditorView): MenuItem[] {
  const s = view.state;
  const text = () => s.selection.ranges.map((r) => s.sliceDoc(r.from, r.to)).join(s.lineBreak);
  return items({
    selected: s.selection.ranges.some((r) => !r.empty),
    editable: !s.readOnly,
    copy: () => write(text()),
    cut: () => {
      write(text());
      view.dispatch(view.state.replaceSelection(""), { userEvent: "delete.cut", scrollIntoView: true });
    },
    paste: () => void read().then((t) => {
      if (t && !view.state.readOnly) view.dispatch(view.state.replaceSelection(t), { userEvent: "input.paste", scrollIntoView: true });
      view.focus();
    }),
    all: () => { selectAll(view); view.focus(); },
  });
}

function field(f: Field): MenuItem[] {
  const [start, end] = [f.selectionStart ?? 0, f.selectionEnd ?? 0];
  const selected = () => f.value.slice(start, end);
  // Con execCommand la modifica entra nella cronologia della casella, come digitandola.
  const insert = (t: string) => {
    f.focus();
    f.setSelectionRange(start, end);
    document.execCommand("insertText", false, t);
  };
  return items({
    selected: end > start,
    editable: !f.readOnly && !f.disabled,
    copy: () => write(selected()),
    cut: () => { write(selected()); insert(""); },
    paste: () => void read().then((t) => { if (t) insert(t); }),
    all: () => { f.focus(); f.select(); },
  });
}

addMenu((target) => {
  const content = target.closest(".cm-content");
  if (content) {
    const view = EditorView.findFromDOM(content.closest<HTMLElement>(".cm-editor")!);
    return view ? editor(view) : undefined;
  }
  const f = target.closest("textarea, input");
  if (f instanceof HTMLTextAreaElement || (f instanceof HTMLInputElement && !["checkbox", "radio", "button"].includes(f.type))) return field(f);
  return undefined;
});
