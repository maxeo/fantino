// Output di un pannello in basso: testo da selezionare, copiare e cercare (REQ-329), con le ultime righe (REQ-330), lo
// scorrimento che segue le righe nuove (REQ-331), i collegamenti a file e siti (REQ-332) e le righe in rosso (REQ-354).
// Le righe lunghe arrivano già spezzate dal programma; i collegamenti delle righe visibili li trova il programma, che
// controlla anche i file.
import { selectAll, standardKeymap } from "@codemirror/commands";
import { type ChangeSpec, EditorState, RangeSetBuilder, StateEffect } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, drawSelection, keymap } from "@codemirror/view";
import { type Span, buildLinks } from "./api";
import { find, openFind } from "../editor/find";
import { theme } from "../editor/setup";
import { type MenuItem, addMenu } from "../menu/context";

/** Righe tenute per pannello e progetto, come nel programma. */
const MAX = 50_000;

/** Un collegamento: un file del progetto con la posizione, o un sito. */
export type Link = { path: string; line: number; column?: number } | { url: string };

export interface OutputEvents {
  /** Progetto di cui si mostra l'output. */
  root: () => string | undefined;
  link: (l: Link) => void;
  clear: () => void;
}

const recheck = StateEffect.define<null>();
/** Righe di cui si ricordano i collegamenti; oltre, si ricomincia. */
const REMEMBERED = 20_000;
/** Classe delle righe per aspetto, come nel programma: 1 è un errore, 2 un messaggio per il debugger (REQ-366). */
const STYLES: Record<number, Decoration> = { 1: Decoration.line({ class: "out-error" }), 2: Decoration.line({ class: "out-debug" }) };

export class OutputView {
  readonly view: EditorView;
  private count = 0;
  private trimmed = 0;
  /** Righe arrivate dall'ultimo `set` e aspetto di quelle non normali, per numero d'arrivo. */
  private total = 0;
  private marks = new Map<number, number>();
  /** Collegamenti per testo della riga, per non chiederli a ogni ridisegno; `asking`: chiesti e non ancora arrivati. */
  private known = new Map<string, Span[]>();
  private asking = new Set<string>();
  private bottom: HTMLButtonElement;

  constructor(host: HTMLElement, private on: OutputEvents) {
    const self = this;
    const links = ViewPlugin.fromClass(class {
      decorations: DecorationSet;
      constructor(view: EditorView) { this.decorations = self.links(view); }
      update(u: ViewUpdate) {
        if (u.docChanged || u.viewportChanged || u.transactions.some((t) => t.effects.some((e) => e.is(recheck)))) this.decorations = self.links(u.view);
      }
    }, { decorations: (p) => p.decorations });
    const styles = ViewPlugin.fromClass(class {
      decorations: DecorationSet;
      constructor(view: EditorView) { this.decorations = self.styles(view); }
      update(u: ViewUpdate) { if (u.docChanged || u.viewportChanged) this.decorations = self.styles(u.view); }
    }, { decorations: (p) => p.decorations });
    this.view = new EditorView({
      parent: host,
      state: EditorState.create({
        extensions: [
          EditorState.readOnly.of(true), drawSelection({ cursorBlinkRate: 0 }), keymap.of(standardKeymap), find, theme, links, styles,
          EditorView.domEventHandlers({ click: (e, view) => this.click(e, view, links) }),
          EditorView.updateListener.of(() => this.paintBottom()),
        ],
      }),
    });
    this.bottom = document.createElement("button");
    this.bottom.className = "to-bottom";
    this.bottom.textContent = "Vai in fondo";
    this.bottom.hidden = true;
    this.bottom.onmousedown = (e) => e.preventDefault();
    this.bottom.onclick = () => this.toEnd();
    host.append(this.bottom);
    this.view.scrollDOM.addEventListener("scroll", () => this.paintBottom());
    addMenu((target) => (this.view.dom.contains(target) ? this.menu() : undefined));
  }

  get empty(): boolean {
    return this.count === 0 && this.trimmed === 0;
  }

  /** Sostituisce tutto il testo; con righe tolte la prima riga lo dice (REQ-330). `styles`: aspetto di ogni riga. */
  set(lines: string[], trimmed: number, styles?: number[]): void {
    this.known.clear();
    this.count = 0;
    this.trimmed = 0;
    this.total = 0;
    this.marks.clear();
    this.view.dispatch({ changes: { from: 0, to: this.view.state.doc.length, insert: "" } });
    if (trimmed > 0 && lines.length) {
      const kept = lines.slice(-MAX);
      this.mark(styles?.slice(-MAX), kept.length);
      this.count = kept.length;
      this.trimmed = trimmed;
      this.view.dispatch({ changes: { from: 0, insert: [`Righe precedenti tolte: ${trimmed}`, ...kept].join("\n") } });
      this.toEnd();
    } else this.append(lines, trimmed, styles);
  }

  /** Ricorda l'aspetto delle `n` righe in arrivo. */
  private mark(styles: number[] | undefined, n: number): void {
    styles?.forEach((s, i) => { if (s) this.marks.set(this.total + i, s); });
    this.total += n;
    // Si dimenticano le righe tolte dall'inizio.
    if (this.marks.size > MAX) for (const k of this.marks.keys()) if (k < this.total - MAX) this.marks.delete(k);
  }

  /** Righe nuove in fondo; oltre il massimo quelle più vecchie lasciano il posto a «Righe precedenti tolte». */
  append(lines: string[], trimmed: number, styles?: number[]): void {
    if (!lines.length) return;
    this.mark(styles, lines.length);
    const follow = this.atEnd();
    const { doc } = this.view.state;
    const remove = Math.max(0, this.count + lines.length - MAX);
    if (remove >= this.count && remove > 0) {
      const kept = lines.slice(-MAX);
      this.count = kept.length;
      this.trimmed = trimmed;
      this.view.dispatch({ changes: { from: 0, to: doc.length, insert: [`Righe precedenti tolte: ${trimmed}`, ...kept].join("\n") } });
    } else {
      const changes: ChangeSpec[] = [{ from: doc.length, insert: (this.empty ? "" : "\n") + lines.join("\n") }];
      if (remove > 0 || (this.trimmed && trimmed !== this.trimmed)) {
        // La prima riga di output tenuta, dopo quella che dice quante se ne sono tolte.
        const first = doc.line((this.trimmed ? 2 : 1) + remove).from;
        changes.push({ from: 0, to: first, insert: `Righe precedenti tolte: ${trimmed}\n` });
      }
      this.count += lines.length - remove;
      this.trimmed = remove > 0 || this.trimmed ? trimmed : 0;
      this.view.dispatch({ changes });
    }
    if (follow) this.toEnd();
  }

  find(): void {
    openFind(this.view, false);
  }

  focus(): void {
    this.view.focus();
  }

  private atEnd(): boolean {
    const s = this.view.scrollDOM;
    return s.scrollHeight - s.scrollTop - s.clientHeight < 4;
  }

  private toEnd(): void {
    this.view.dispatch({ effects: EditorView.scrollIntoView(this.view.state.doc.length, { y: "end" }) });
  }

  private paintBottom(): void {
    requestAnimationFrame(() => { this.bottom.hidden = this.empty || this.atEnd(); });
  }

  /** Righe visibili in rosso (REQ-354, REQ-360). */
  private styles(view: EditorView): DecorationSet {
    const b = new RangeSetBuilder<Decoration>();
    if (!this.marks.size) return b.finish();
    const first = this.total - this.count;
    const head = this.trimmed ? 2 : 1;
    for (const { from, to } of view.visibleRanges) {
      for (let pos = from; pos <= to;) {
        const line = view.state.doc.lineAt(pos);
        const style = line.number >= head ? STYLES[this.marks.get(first + line.number - head) ?? 0] : undefined;
        if (style) b.add(line.from, line.from, style);
        pos = line.to + 1;
      }
    }
    return b.finish();
  }

  /** Collegamenti nelle righe visibili; quelli delle righe nuove si chiedono al programma, poi si ridisegna. */
  private links(view: EditorView): DecorationSet {
    const root = this.on.root();
    const b = new RangeSetBuilder<Decoration>();
    const ask = new Set<string>();
    for (const { from, to } of view.visibleRanges) {
      for (let pos = from; pos <= to;) {
        const line = view.state.doc.lineAt(pos);
        const spans = this.known.get(line.text);
        if (!spans && line.text && !this.asking.has(line.text)) ask.add(line.text);
        for (const s of spans ?? []) {
          const link: Link = s.url ? { url: s.url } : { path: s.path!, line: s.line!, column: s.column ?? undefined };
          b.add(line.from + s.from, line.from + s.to, Decoration.mark({ class: "cm-link", link, attributes: s.url ? { title: s.url } : undefined }));
        }
        pos = line.to + 1;
      }
    }
    if (ask.size && root) {
      const texts = [...ask];
      for (const t of texts) this.asking.add(t);
      const done = (found: Span[][]) => {
        for (const t of texts) this.asking.delete(t);
        // Una risposta per un altro progetto non vale più.
        if (root !== this.on.root()) return;
        if (this.known.size > REMEMBERED) this.known.clear();
        texts.forEach((t, i) => this.known.set(t, found[i] ?? []));
        if (found.some((f) => f?.length)) this.view.dispatch({ effects: recheck.of(null) });
      };
      void buildLinks(root, texts).then(done, () => done([]));
    }
    return b.finish();
  }

  /** Un clic su un collegamento, non alla fine di una selezione, lo apre. */
  private click(e: MouseEvent, view: EditorView, plugin: ViewPlugin<{ decorations: DecorationSet }>): boolean {
    if (e.button !== 0 || e.shiftKey || e.ctrlKey || e.altKey || !view.state.selection.main.empty) return false;
    const pos = view.posAtCoords({ x: e.clientX, y: e.clientY }, false);
    let link: Link | undefined;
    view.plugin(plugin)?.decorations.between(pos, pos, (from, to, d) => { if (from <= pos && pos < to) link = d.spec.link; });
    if (!link) return false;
    this.on.link(link);
    return true;
  }

  private menu(): MenuItem[] {
    const { state } = this.view;
    const text = state.selection.ranges.map((r) => state.sliceDoc(r.from, r.to)).join("\n");
    return [
      { label: "Copia", keys: "Ctrl+C", disabled: !text, run: () => void navigator.clipboard.writeText(text).catch(() => {}) },
      { label: "Seleziona tutto", keys: "Ctrl+A", run: () => { selectAll(this.view); this.view.focus(); } },
      { label: "Pulisci", separator: true, disabled: this.empty, run: () => this.on.clear() },
    ];
  }
}
