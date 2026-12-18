// Taglia, Copia, Incolla e Seleziona tutto nel testo dei file e nelle caselle di testo.
import { EditorSelection, type EditorState, type TransactionSpec } from "@codemirror/state";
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

async function write(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
const read = () => navigator.clipboard?.readText().catch(() => "") ?? Promise.resolve("");

/** Come Ctrl+V: con tante righe quanti sono i cursori, ogni cursore riceve la sua. */
function pasted(s: EditorState, t: string): TransactionSpec {
  const text = s.toText(t);
  if (s.selection.ranges.length === 1 || text.lines !== s.selection.ranges.length) return s.replaceSelection(text);
  let n = 1;
  return s.changeByRange((r) => {
    const insert = text.line(n++).text;
    return { changes: { from: r.from, to: r.to, insert }, range: EditorSelection.cursor(r.from + insert.length) };
  });
}

function editor(view: EditorView): MenuItem[] {
  const s = view.state;
  const current = () => view.dom.isConnected && !view.dom.closest("[hidden]") && view.state.doc === s.doc && view.state.selection.eq(s.selection) && !view.state.readOnly && !document.body.inert;
  const text = () => s.selection.ranges.map((r) => s.sliceDoc(r.from, r.to)).join(s.lineBreak);
  return items({
    selected: s.selection.ranges.some((r) => !r.empty),
    editable: !s.readOnly,
    copy: () => write(text()),
    cut: async () => {
      if (!(await write(text())) || !current()) return;
      view.dispatch(view.state.replaceSelection(""), { userEvent: "delete.cut", scrollIntoView: true });
    },
    paste: () => void read().then((t) => {
      if (!current()) return;
      if (t) view.dispatch(pasted(view.state, t), { userEvent: "input.paste", scrollIntoView: true });
      view.focus();
    }),
    all: () => { selectAll(view); view.focus(); },
  });
}

let more: (view: EditorView) => MenuItem[] = () => [];
let leading: (view: EditorView, e: MouseEvent) => MenuItem[] = () => [];

export function setTextLeadingItems(items: typeof leading): void {
  leading = items;
}

/** Altre voci, dopo quelle degli appunti, nel menu del testo di un file. */
export function setTextItems(items: typeof more): void {
  more = items;
}

/** Le stesse voci per il file aperto, nel menu «Modifica»; disattivate se non c'è un testo. */
export function clipboardItems(view: EditorView | undefined): MenuItem[] {
  const none = () => {};
  return view ? editor(view) : items({ selected: false, editable: false, cut: none, copy: none, paste: none, all: none }).map((i) => ({ ...i, disabled: true }));
}

function field(f: Field): MenuItem[] {
  const [start, end] = [f.selectionStart ?? 0, f.selectionEnd ?? 0];
  const value = f.value;
  const selected = () => value.slice(start, end);
  // Con execCommand la modifica entra nella cronologia della casella, come digitandola.
  const insert = (t: string) => {
    if (!f.isConnected || f.value !== value || document.body.inert) return;
    f.focus();
    f.setSelectionRange(start, end);
    document.execCommand("insertText", false, t);
  };
  return items({
    selected: end > start,
    editable: !f.readOnly && !f.disabled,
    copy: () => write(selected()),
    cut: async () => { if (await write(selected())) insert(""); },
    paste: () => void read().then((t) => { if (t) insert(t); }),
    all: () => { f.focus(); f.select(); },
  });
}

/** Anteprima Markdown (REQ-129): il testo si seleziona e si copia, ma non si modifica. */
function preview(body: Element): MenuItem[] {
  const sel = getSelection();
  const text = sel && !sel.isCollapsed && body.contains(sel.anchorNode) ? sel.toString() : "";
  return items({ selected: !!text, editable: false, copy: () => write(text), cut: () => {}, paste: () => {}, all: () => getSelection()?.selectAllChildren(body) });
}

addMenu((target, e) => {
  const md = target.closest("#mdpreview");
  if (md) return preview(md.querySelector(".md-body") ?? md);
  const content = target.closest(".cm-content");
  // L'output dei pannelli in basso ha il suo menu (REQ-329).
  if (content && !content.closest(".output")) {
    const view = EditorView.findFromDOM(content.closest<HTMLElement>(".cm-editor")!);
    if (!view) return undefined;
    const first = leading(view, e);
    const clip = editor(view);
    if (first.length) clip[0].separator = true;
    return [...first, ...clip, ...more(view)];
  }
  const f = target.closest("textarea, input");
  if (f instanceof HTMLTextAreaElement || (f instanceof HTMLInputElement && !["checkbox", "radio", "button"].includes(f.type))) return field(f);
  return undefined;
});
