// Elenco dei commit: righe chieste al motore a blocchi, solo attorno a quelle visibili (REQ-263, REQ-264, REQ-270).
import { span } from "../api";
import { dayTime } from "../blame/column";
import { Rows } from "../explorer/rows";
import { marked } from "../marked";
import { type CommitRow, type Progress, type Query, historyClose, historyFind, historyOpen, historyRows, short } from "./api";

const ROW = 24;
const BLOCK = 100;
/** Blocchi tenuti in memoria. */
const KEPT = 20;

let lists = 0;

export class Commits {
  private rows: Rows<undefined>;
  /** Elenco mostrato e, aggiornando, quello che lo sostituirà. */
  private id = 0;
  private next = 0;
  private count = 0;
  private blocks = new Map<number, CommitRow[]>();
  private asked = new Set<number>();
  private words: string[] = [];
  private path: string | null = null;
  private at = -1;
  /** Codice del commit selezionato. */
  selected = "";

  /** `chosen`: il commit è scelto dall'utente; senza commit la scelta non vale più. */
  constructor(readonly host: HTMLElement, private chosen: (c?: CommitRow) => void) {
    this.rows = new Rows<undefined>(host, ROW, (_, i) => this.row(i));
    host.addEventListener("click", (e) => {
      const row = (e.target as Element).closest<HTMLElement>(".commit-line");
      if (row) void this.choose(Number(row.dataset.at), true);
    });
  }

  /** Rilascia l'elenco e la sua memoria. */
  close(): void {
    for (const id of new Set([this.id, this.next])) if (id) void historyClose(id);
    this.id = this.next = 0;
    this.reset(0);
    this.rows.set([], 0);
  }

  /** Legge l'elenco da capo. `keep`: quello di prima resta mostrato finché il nuovo non è completo, poi si ritrovano
   * commit selezionato e punto di scorrimento. */
  open(root: string, query: Query, keep: boolean): void {
    if (this.next && this.next !== this.id) void historyClose(this.next);
    const id = (this.next = ++lists);
    const words = query.text.toLowerCase().split(/\s+/).filter(Boolean);
    let shown = false;
    const show = () => {
      shown = true;
      if (this.id) void historyClose(this.id);
      this.id = id;
      this.words = words;
      this.path = query.folder ? null : query.path;
    };
    if (!keep || !this.count) {
      this.reset(0);
      this.rows.set([], 0, span("empty", "Caricamento..."));
      show();
    }
    void historyOpen(id, root, query, (p) => {
      if (this.next !== id) return;
      if (p.done && !shown) return void this.swap(id, p, show);
      if (!shown) return;
      if (p.count && !this.count) this.rows.set([], 0);
      this.grow(p.count);
      if (!p.done) return;
      if (!p.count) this.rows.set([], 0, span("empty", p.error ?? (words.length ? "Nessun commit trovato" : "Nessun commit")));
      void this.settle(id);
    }).catch((e) => {
      if (this.next === id) this.rows.set([], 0, span("empty", String(e)));
    });
  }

  /** Il nuovo elenco prende il posto del vecchio (REQ-270). */
  private async swap(id: number, { count, error }: Progress, show: () => void): Promise<void> {
    const top = this.host.scrollTop;
    const first = Math.floor(top / ROW);
    const anchor = top > 0 ? this.get(first)?.hash ?? "" : "";
    const [at, anchored] = await historyFind(id, [this.selected, anchor]);
    const to = anchored == null ? top : anchored * ROW + (top % ROW);
    // Con le righe da mostrare già pronte l'elenco non lampeggia.
    const ready = [...new Set([to, to + this.host.clientHeight].map((y) => Math.floor(y / ROW / BLOCK)))];
    const blocks = await Promise.all(ready.map((b) => historyRows(id, b * BLOCK, (b + 1) * BLOCK)));
    if (this.next !== id) return;
    show();
    this.reset(count);
    ready.forEach((b, i) => this.blocks.set(b, blocks[i]));
    this.at = at ?? -1;
    this.rows.set(new Array(count), to, count ? undefined : span("empty", error ?? "Nessun commit"));
    if (this.selected && at === null) this.lose();
  }

  /** A lettura finita: la posizione del commit selezionato, che può non essere in questo elenco. */
  private async settle(id: number): Promise<void> {
    if (!this.selected) return;
    const [at] = await historyFind(id, [this.selected]);
    if (this.id !== id) return;
    this.at = at ?? -1;
    if (at === null) this.lose();
    this.rows.redraw();
  }

  private lose(): void {
    this.selected = "";
    this.chosen();
  }

  private reset(count: number): void {
    this.count = count;
    this.at = -1;
    this.blocks.clear();
    this.asked.clear();
  }

  private grow(count: number): void {
    if (count === this.count) return;
    // L'ultimo blocco letto poteva essere incompleto.
    const last = Math.floor(this.count / BLOCK);
    this.count = count;
    this.rows.resize(count);
    if (this.blocks.has(last) || this.asked.has(last)) void this.load(last);
  }

  private get(i: number): CommitRow | undefined {
    return this.blocks.get(Math.floor(i / BLOCK))?.[i % BLOCK];
  }

  private async load(block: number): Promise<void> {
    const id = this.id;
    this.asked.add(block);
    const rows = await historyRows(id, block * BLOCK, (block + 1) * BLOCK);
    if (id !== this.id) return;
    this.asked.delete(block);
    // Due letture dello stesso blocco possono arrivare in ordine inverso.
    if (rows.length >= (this.blocks.get(block)?.length ?? 0)) this.blocks.set(block, rows);
    if (this.blocks.size > KEPT) {
      const here = this.host.scrollTop / ROW / BLOCK;
      const far = [...this.blocks.keys()].sort((a, b) => Math.abs(b - here) - Math.abs(a - here))[0];
      this.blocks.delete(far);
    }
    this.rows.redraw();
  }

  private row(i: number): HTMLElement {
    const row = document.createElement("div");
    const block = Math.floor(i / BLOCK);
    const c = this.get(i);
    const selected = this.at < 0 ? !!c && c.hash === this.selected : i === this.at;
    row.className = `commit-line${selected ? " sel" : ""}`;
    row.dataset.at = String(i);
    if (!c) {
      if (!this.asked.has(block)) void this.load(block);
      return row;
    }
    const { words } = this;
    row.append(marked("subject", c.subject, words));
    if (this.path && c.path && c.path !== this.path) row.append(span("was", `(come ${c.path})`));
    for (const l of c.labels) {
      const label = span(`label ${l.kind}`, l.name);
      label.title = `${{ local: "Branch", remote: "Branch remoto", tag: "Tag" }[l.kind]} ${l.name}`;
      row.append(label);
    }
    row.append(marked("author", c.author, words), span("when", dayTime(c)), marked("hash", short(c.hash), words));
    row.title = c.subject;
    return row;
  }

  /** Commit della riga cliccata. */
  commitAt(target: Element): CommitRow | undefined {
    const row = this.host.contains(target) ? target.closest<HTMLElement>(".commit-line") : null;
    return row ? this.get(Number(row.dataset.at)) : undefined;
  }

  private async choose(i: number, again = false): Promise<void> {
    if (i < 0 || i >= this.count) return;
    this.at = i;
    this.rows.reveal(i, false);
    this.rows.redraw();
    const id = this.id;
    const c = this.get(i) ?? (await historyRows(id, i, i + 1))[0];
    // Con i tasti tenuti premuti conta solo l'ultimo.
    if (!c || id !== this.id || this.at !== i || (this.selected === c.hash && !again)) return;
    this.selected = c.hash;
    this.chosen(c);
  }

  /** Sceglie il commit per codice; falso se non è nell'elenco. */
  async select(hash: string): Promise<boolean> {
    const [at] = await historyFind(this.id, [hash]);
    if (at === null) return false;
    await this.choose(at);
    return true;
  }

  key(key: string): boolean {
    const page = Math.max(1, Math.floor(this.host.clientHeight / ROW) - 1);
    const to = { ArrowDown: this.at + 1, ArrowUp: this.at < 0 ? 0 : this.at - 1, PageDown: this.at + page, PageUp: this.at - page, Home: 0, End: this.count - 1 }[key];
    if (to === undefined) return false;
    void this.choose(Math.max(0, Math.min(to, this.count - 1)));
    return true;
  }
}
