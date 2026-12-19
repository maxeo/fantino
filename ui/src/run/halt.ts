// Barra in cima al pannello «Avvio» quando l'app è ferma nel debugger (REQ-367 - REQ-369): il motivo, l'elenco delle
// chiamate di un'eccezione non gestita con i collegamenti ai file del progetto, «Apri riga», «Continua» e «Ferma».
// «Apri riga» evidenzia in rosso la riga nel file finché il cursore non si sposta.
import { StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView } from "@codemirror/view";
import { span } from "../api";
import { type Span, buildLinks } from "../build/api";
import type { Link } from "../build/output";
import type { Halt } from "./api";

export interface HaltEvents {
  root: () => string | undefined;
  link: (l: Link) => void;
  /** «Apri riga»: apre il file alla riga e la evidenzia. */
  open: (l: { path: string; line: number; column?: number }) => void;
  resume: () => void;
  stop: () => void;
}

export class HaltBar {
  readonly bar = document.createElement("div");
  private title = span("title", "");
  private stack = document.createElement("div");
  private openButton: HTMLButtonElement;
  private target?: { path: string; line: number; column?: number };
  private shown = 0;

  constructor(private on: HaltEvents) {
    this.bar.className = "halt";
    this.bar.hidden = true;
    this.stack.className = "stack";
    const buttons = span("buttons", "");
    this.openButton = this.button("Apri riga", () => { if (this.target) this.on.open(this.target); });
    buttons.append(this.openButton, this.button("Continua", () => this.on.resume()), this.button("Ferma", () => this.on.stop()));
    const head = document.createElement("div");
    head.className = "head";
    head.append(this.title, buttons);
    this.bar.append(head, this.stack);
  }

  private button(label: string, run: () => void): HTMLButtonElement {
    const b = document.createElement("button");
    b.textContent = label;
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = run;
    return b;
  }

  /** Mostra il motivo, o nasconde la barra senza. */
  show(h: Halt | null): void {
    const shown = ++this.shown;
    this.bar.hidden = !h;
    this.target = undefined;
    this.stack.replaceChildren();
    if (!h) return;
    this.title.textContent = h.title;
    this.title.title = h.title;
    // «Apri riga» c'è solo per un'eccezione (REQ-368, REQ-369).
    this.openButton.hidden = !h.exception;
    this.openButton.disabled = true;
    this.stack.hidden = !h.stack.length;
    const rows = h.stack.map((text) => {
      const row = document.createElement("div");
      row.textContent = text;
      this.stack.append(row);
      return row;
    });
    const root = this.on.root();
    if (!root || !h.stack.length) return;
    void buildLinks(root, h.stack).then((found) => {
      if (shown !== this.shown) return;
      found.forEach((spans, i) => this.linkRow(rows[i], h.stack[i], spans));
    }, () => {});
  }

  /** Righe con file e riga come i collegamenti dell'output (REQ-332); la prima apre «Apri riga». */
  private linkRow(row: HTMLElement, text: string, spans: Span[]): void {
    const files = spans.filter((s) => s.path && s.line);
    if (!files.length) return;
    row.replaceChildren();
    let at = 0;
    for (const s of files) {
      const l = { path: s.path!, line: s.line!, column: s.column ?? undefined };
      this.target ??= l;
      const a = span("link", text.slice(s.from, s.to));
      a.onclick = () => this.on.link(l);
      row.append(text.slice(at, s.from), a);
      at = s.to;
    }
    row.append(text.slice(at));
    this.openButton.disabled = false;
  }
}

const mark = StateEffect.define<number>();
const red = Decoration.line({ class: "halt-line" });
/** Riga evidenziata da «Apri riga»: sparisce quando il cursore si sposta o il testo cambia (REQ-368). */
const field = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, tr) {
    for (const e of tr.effects) if (e.is(mark)) return Decoration.set([red.range(tr.state.doc.line(e.value).from)]);
    return tr.selection || tr.docChanged ? Decoration.none : value;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/** Evidenzia in rosso la riga `line` del file mostrato in `view`. */
export function markLine(view: EditorView, line: number): void {
  if (!view.state.field(field, false)) view.dispatch({ effects: StateEffect.appendConfig.of(field) });
  view.dispatch({ effects: mark.of(Math.min(Math.max(line, 1), view.state.doc.lines)) });
}
