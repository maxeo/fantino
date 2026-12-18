// Output di un pannello in basso: testo da selezionare, copiare e cercare (REQ-329), con le ultime righe (REQ-330), lo
// scorrimento che segue le righe nuove (REQ-331) e i collegamenti a file e siti (REQ-332).
import { selectAll, standardKeymap } from "@codemirror/commands";
import { type ChangeSpec, EditorState, RangeSetBuilder, StateEffect } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, drawSelection, keymap } from "@codemirror/view";
import { filesExist } from "../api";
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

/** `<file>(<riga>,<colonna>)`, anche con spazi nel percorso. */
const PLACE = /([A-Za-z]:[\\/][^\r\n"*?<>|:(]*?|\/[^\r\n"*?<>|:(]*?|[^\s"*?<>|:()]+)\((\d+)(?:,(\d+))?(?:[,-]\d+)*\)/g;
/** `<file>:line <riga>` delle eccezioni e `<file>:<riga>`. */
const COLON = /((?:[A-Za-z]:)?[^\s"*?<>|:()]+):(?:line )?(\d+)/g;
const URL = /https?:\/\/[^\s"'<>()[\]{}]+[^\s"'<>()[\]{}.,;:!?]/g;

/** Percorso relativo alla cartella del progetto, se il file è dentro; su Windows senza badare alle maiuscole. */
export function inProject(root: string, path: string): string | undefined {
  const norm = (s: string) => s.replaceAll("\\", "/").replace(/\/+$/, "");
  const [r, f] = [norm(root), norm(path)];
  if (!/^([A-Za-z]:)?\//.test(f)) return f.split("/").includes("..") ? undefined : f.replace(/^\.\//, "") || undefined;
  const windows = /^[A-Za-z]:/.test(r);
  const [a, b] = windows ? [r.toLowerCase(), f.toLowerCase()] : [r, f];
  const rest = b.startsWith(a + "/") ? f.slice(r.length + 1) : "";
  return rest && !rest.split("/").includes("..") ? rest : undefined;
}

export class OutputView {
  readonly view: EditorView;
  private count = 0;
  private trimmed = 0;
  /** Esistenza dei file citati, per non chiederla a ogni ridisegno. */
  private known = new Map<string, boolean>();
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
    this.view = new EditorView({
      parent: host,
      state: EditorState.create({
        extensions: [
          EditorState.readOnly.of(true), drawSelection({ cursorBlinkRate: 0 }), keymap.of(standardKeymap), find, theme, links,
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

  /** Sostituisce tutto il testo. */
  set(lines: string[], trimmed: number): void {
    this.known.clear();
    this.count = 0;
    this.trimmed = 0;
    this.view.dispatch({ changes: { from: 0, to: this.view.state.doc.length, insert: "" } });
    this.append(lines, trimmed);
  }

  /** Righe nuove in fondo; oltre il massimo quelle più vecchie lasciano il posto a «Righe precedenti tolte». */
  append(lines: string[], trimmed: number): void {
    if (!lines.length) return;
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

  /** Collegamenti nelle righe visibili; dei file non ancora controllati si chiede se esistono, poi si ridisegna. */
  private links(view: EditorView): DecorationSet {
    const root = this.on.root();
    const marks: { from: number; to: number; link: Link }[] = [];
    const ask = new Set<string>();
    for (const { from, to } of view.visibleRanges) {
      for (let pos = from; pos <= to;) {
        const line = view.state.doc.lineAt(pos);
        const taken: [number, number][] = [];
        const add = (at: number, length: number, link: Link) => {
          if (taken.some(([a, b]) => at < b && at + length > a)) return;
          taken.push([at, at + length]);
          marks.push({ from: line.from + at, to: line.from + at + length, link });
        };
        for (const m of line.text.matchAll(URL)) add(m.index, m[0].length, { url: m[0] });
        for (const re of [PLACE, COLON]) {
          for (const m of line.text.matchAll(re)) {
            const path = root ? inProject(root, m[1].trim()) : undefined;
            if (!path) continue;
            const known = this.known.get(path);
            if (known === undefined) ask.add(path);
            if (!known) continue;
            const start = m.index + m[0].indexOf(m[1].trim());
            add(start, m[0].length - (start - m.index), { path, line: Number(m[2]), column: m[3] ? Number(m[3]) : undefined });
          }
        }
        pos = line.to + 1;
      }
    }
    if (ask.size && root) {
      const paths = [...ask];
      for (const p of paths) this.known.set(p, false);
      void filesExist(root, paths).then((found) => {
        paths.forEach((p, i) => this.known.set(p, found[i]));
        if (found.some(Boolean) && root === this.on.root()) this.view.dispatch({ effects: recheck.of(null) });
      }, () => {});
    }
    marks.sort((a, b) => a.from - b.from);
    const b = new RangeSetBuilder<Decoration>();
    for (const m of marks) b.add(m.from, m.to, Decoration.mark({ class: "cm-link", link: m.link, attributes: "url" in m.link ? { title: m.link.url } : undefined }));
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
