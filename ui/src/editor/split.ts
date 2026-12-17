// Confronto affiancato (REQ-228 - REQ-231): prima a sinistra, dopo a destra. I due testi scorrono insieme
// perché a scorrere è il riquadro che li contiene.
import { EditorState, type EditorStateConfig, type Extension } from "@codemirror/state";
import { type EditorView, placeholder } from "@codemirror/view";
import { MergeView } from "@codemirror/merge";
import { span } from "../api";

/** Testi e intestazioni di un confronto. `null`: da quel lato il file non c'è. */
export interface Sides {
  path: string;
  before: { title: string; text: string | null };
  after: { title: string; text: string | null };
}

/** Solo la parte diversa tra due testi, così ciò che sta intorno non si muove. */
export function patch(old: string, now: string): { from: number; to: number; insert: string } | undefined {
  if (old === now) return undefined;
  let start = 0;
  while (start < old.length && start < now.length && old.charCodeAt(start) === now.charCodeAt(start)) start++;
  let end = 0;
  while (end < old.length - start && end < now.length - start && old.charCodeAt(old.length - 1 - end) === now.charCodeAt(now.length - 1 - end)) end++;
  return { from: start, to: old.length - end, insert: now.slice(start, now.length - end) };
}

export const lf = (text: string) => text.replace(/\r\n?/g, "\n");

export class Split {
  private merge?: MergeView;
  private heads = document.createElement("div");
  /** Barra orizzontale unica: quella di ogni testo starebbe in fondo, fuori vista. */
  private bar = document.createElement("div");
  private width = document.createElement("div");
  private sizes = new ResizeObserver(() => this.measure());
  private last?: EditorView;
  private shown?: Sides;
  private editable = false;

  constructor(private host: HTMLElement, private extensions: (path: string) => Extension) {
    this.heads.className = "heads";
    this.bar.className = "hbar";
    this.bar.append(this.width);
    this.bar.onscroll = () => {
      for (const v of this.sides) v.scrollDOM.scrollLeft = this.bar.scrollLeft;
    };
    this.sizes.observe(host);
  }

  /** `text`: il testo di dopo che si modifica, con le sue estensioni; senza, anche quel lato è in sola lettura. */
  show(s: Sides, top = 0, text?: EditorStateConfig): void {
    // Lo stesso confronto con testi nuovi: parti riaperte, selezione e punto mostrato restano (REQ-168).
    const was = this.shown;
    if (this.merge && was?.path === s.path && this.editable === !!text && (!text || this.merge.b.state.doc === text.doc) && (["before", "after"] as const).every((k) => was[k].title === s[k].title && (was[k].text === null) === (s[k].text === null))) {
      for (const [v, t] of [[this.merge.a, s.before.text], [this.merge.b, text ? undefined : s.after.text]] as const) {
        const changes = t !== undefined && patch(v.state.doc.toString(), lf(t ?? ""));
        if (changes) v.dispatch({ changes });
      }
      this.shown = s;
      this.measure();
      return;
    }
    this.clear();
    this.shown = s;
    this.editable = !!text;
    const side = (text: string | null, missing: string) => ({
      doc: lf(text ?? ""),
      extensions: [this.extensions(s.path), EditorState.readOnly.of(true), text === null ? placeholder(missing) : []],
    });
    this.heads.replaceChildren(span("", s.before.title), span("", s.after.title));
    this.host.replaceChildren(this.heads);
    const m = new MergeView({
      a: side(s.before.text, "File nuovo"), b: text ? { ...text, extensions: [text.extensions ?? [], this.extensions(s.path)] } : side(s.after.text, "File eliminato"), parent: this.host,
      highlightChanges: false, gutter: false, collapseUnchanged: { margin: 4, minSize: 8 },
    });
    this.merge = m;
    this.host.append(this.bar);
    m.a.dom.classList.toggle("blank", s.before.text === null);
    m.b.dom.classList.toggle("blank", !text && s.after.text === null);
    this.last = m.b;
    for (const v of this.sides) {
      v.dom.addEventListener("focusin", () => { this.last = v; });
      v.scrollDOM.addEventListener("scroll", () => {
        // Il lato più corto si ferma prima: quello non sposta l'altro.
        const { scrollLeft, scrollWidth, clientWidth } = v.scrollDOM;
        if (Math.abs(scrollLeft - Math.min(this.bar.scrollLeft, scrollWidth - clientWidth)) > 1) this.bar.scrollLeft = scrollLeft;
      });
      this.sizes.observe(v.contentDOM);
      this.sizes.observe(v.scrollDOM);
    }
    m.dom.scrollTop = top;
    // Le altezze sono stimate finché il testo non si misura: allora il punto può non essere ancora raggiungibile.
    if (top) requestAnimationFrame(() => { if (this.merge === m && m.dom.scrollTop < top) m.dom.scrollTop = top; });
  }

  private get sides(): EditorView[] {
    return this.merge ? [this.merge.a, this.merge.b] : [];
  }

  private measure(): void {
    const over = Math.max(0, ...this.sides.map(({ scrollDOM: d }) => d.scrollWidth - d.clientWidth));
    this.bar.hidden = !over;
    this.width.style.width = `${this.bar.clientWidth + over}px`;
  }

  /** Lato usato per ultimo: ricerca, copia e stato attivo valgono per quello. */
  get view(): EditorView | undefined {
    return this.last;
  }

  /** Testo di dopo. */
  get after(): EditorView | undefined {
    return this.merge?.b;
  }

  get top(): number {
    return this.merge?.dom.scrollTop ?? 0;
  }

  clear(): void {
    for (const v of this.sides) {
      this.sizes.unobserve(v.contentDOM);
      this.sizes.unobserve(v.scrollDOM);
    }
    this.merge?.destroy();
    this.bar.scrollLeft = 0;
    this.merge = this.last = this.shown = undefined;
    this.host.replaceChildren();
  }
}
