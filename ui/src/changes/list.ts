import { type Change, type Recent, type Status, copyPath, showInFolder, span } from "../api";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { type MenuItem, addMenu } from "../menu/context";

export const LABEL = { modified: "Modificato", added: "Nuovo", deleted: "Eliminato", renamed: "Rinominato", conflict: "In conflitto" };
/** Altezza di una riga, come in style.css. */
const ROW = 26;

/** Un altro progetto recente con il suo stato Git. */
export interface Other { project: Recent; status: Status }

/** Suggerimento del segno di REQ-215. */
export const PREPARED = "Un altro programma ha preparato per il commit una versione diversa da quella su disco";

type Line =
  | { kind: "text"; text: string; className: string }
  | { kind: "head" }
  | { kind: "file"; root: string; change: Change; other?: Other }
  | { kind: "project"; other: Other; open: boolean };

export interface ChangesEvents {
  open: (root: string, c: Change) => void;
  switchTo: (p: Recent) => void;
  status: (text: string) => void;
  /** REQ-223: scarta le modifiche di un file del progetto attivo; `discardBlock` dice perché ora non si può. */
  discard: (c: Change) => void;
  discardBlock: () => string | undefined;
  /** Cambiano i file scelti per il commit. */
  picked: () => void;
}

/** Righe aggiunte e tolte, o «binario»: uguali nella vista Modifiche e nell'albero. */
export const counts = (added: number | null, removed: number | null) =>
  added === null ? [span("dir", "binario")] : [span("plus", `+${added}`), span("minus", `-${removed}`)];

export function totals(changes: Change[]): HTMLElement[] {
  const total = (k: "added" | "removed") => changes.reduce((n, c) => n + (c[k] ?? 0), 0);
  return changes.length ? [span("badge", String(changes.length)), ...counts(total("added"), total("removed"))] : [];
}

const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
const id = (l: Line) => (l.kind === "file" ? `${l.root}|${l.change.path}` : l.kind === "project" ? `project:${l.other.project.path}` : l.kind === "head" ? "head" : "");
/** File del progetto attivo che si possono scegliere per il commit: non quelli in conflitto (REQ-221). */
const pickable = (c: Change) => c.kind !== "conflict";

/** Casella per il commit: piena, vuota, con un trattino o disattivata. */
function check(state: "on" | "off" | "mixed", disabled = false): HTMLElement {
  const c = span(`check ${state}${disabled ? " dis" : ""}`, "");
  if (disabled) c.title = "File in conflitto";
  return c;
}

export interface ChangesState { selected: string; expanded: string[]; top: number }

export class ChangesList {
  private restoreTop?: number;
  private selected = "";
  private expanded = new Set<string>();
  private filter = "";
  /** Con il filtro gli altri progetti sono aperti, tranne quelli chiusi a mano. */
  private closedInFilter = new Set<string>();
  private root = "";
  private name = "";
  private changes: Change[] = [];
  /** File tolti dal commit, per progetto: tutti gli altri sono scelti (REQ-207). */
  private off = new Map<string, Set<string>>();
  private others: Other[] = [];
  /** Messaggio al posto delle modifiche: progetto non sotto Git, Git che non si trova. */
  private problem?: string;
  private rows: Rows<Line>;
  private lineOf = new WeakMap<Element, Line>();

  constructor(private host: HTMLElement, private on: ChangesEvents) {
    this.rows = new Rows(host, ROW, (l) => this.row(l));
    host.addEventListener("click", (e) => {
      const l = this.lineAt(e.target);
      if (!l || (e.target as Element).closest("button")) return;
      host.focus({ preventScroll: true });
      // REQ-208: la casella cambia la scelta senza aprire il confronto.
      if ((e.target as Element).closest(".check")) {
        this.select(this.find(id(l)));
        this.flip(l);
      } else this.choose(l);
    });
    addMenu((target) => this.menu(target));
  }

  /** Anche una riga scelta con le frecce determina l'ambito prima di aprire il confronto. */
  get selection(): string {
    const row = this.rows.item(this.index());
    return row?.kind === "file" && !row.other ? `file:${row.change.path}` : "";
  }

  snapshot(): ChangesState {
    return { selected: this.selected, expanded: [...this.expanded], top: this.restoreTop ?? this.rows.top };
  }

  restore(state?: ChangesState): void {
    this.selected = state?.selected ?? "";
    this.expanded = new Set(state?.expanded);
    this.restoreTop = state?.top ?? 0;
  }

  /** Modifiche del progetto corrente e, sotto, gli altri progetti che ne hanno. */
  show(root: string, name: string, changes: Change[], others: Other[], problem?: string, pending = false): void {
    const top = this.restoreTop ?? this.rows.top;
    Object.assign(this, { root, name, changes, others, problem });
    this.paint(top);
    // L'elenco parziale può essere troppo corto per ripristinare lo scorrimento.
    if (!pending || this.rows.top === top) this.restoreTop = undefined;
  }

  /** REQ-207: un file uscito dall'elenco, se ricompare, torna scelto. Solo con lo stato letto da Git. */
  prune(root: string, changes: Change[]): void {
    const off = this.off.get(root);
    if (!off) return;
    const now = new Set(changes.map((c) => c.path));
    for (const p of off) if (!now.has(p)) off.delete(p);
  }

  /** File scelti per il commit, visibili o no. */
  picked(): Change[] {
    const off = this.off.get(this.root);
    return this.changes.filter((c) => pickable(c) && !off?.has(c.path));
  }

  /** REQ-209: scelti, totali e scelti nascosti dal filtro. */
  counts(): { picked: number; total: number; hidden: number } {
    const picked = this.picked();
    const shown = new Set(this.visible().map((c) => c.path));
    return { picked: picked.length, total: this.changes.length, hidden: picked.filter((c) => !shown.has(c.path)).length };
  }

  /** Con il filtro aperto «Seleziona tutti» riguarda solo i file visibili (REQ-208). */
  private visible(): Change[] {
    const f = this.filter.toLowerCase();
    return f ? this.changes.filter((c) => nameOf(c.path).toLowerCase().includes(f)) : this.changes;
  }

  private headState(): "on" | "off" | "mixed" {
    const off = this.off.get(this.root);
    const files = this.visible().filter(pickable);
    const n = files.filter((c) => !off?.has(c.path)).length;
    return n && n === files.length ? "on" : n ? "mixed" : "off";
  }

  /** Spazio o clic sulla casella: un file, o tutti dalla riga del progetto. */
  private flip(l: Line): void {
    let off = this.off.get(this.root);
    if (!off) this.off.set(this.root, (off = new Set()));
    if (l.kind === "head") {
      const all = this.headState() === "on";
      for (const c of this.visible().filter(pickable)) {
        if (all) off.add(c.path);
        else off.delete(c.path);
      }
    } else if (l.kind === "file" && !l.other && pickable(l.change)) {
      if (!off.delete(l.change.path)) off.add(l.change.path);
    } else return;
    this.rows.redraw();
    this.on.picked();
  }

  setFilter(text: string): void {
    this.filter = text;
    this.closedInFilter.clear();
  }

  /** «Espandi tutto» e «Comprimi tutto»: gli elenchi dei file degli altri progetti. */
  expandAll(open: boolean): void {
    for (const o of this.others) {
      const path = o.project.path;
      if (this.filter) {
        if (open) this.closedInFilter.delete(path);
        else this.closedInFilter.add(path);
      } else if (open) this.expanded.add(path);
      else this.expanded.delete(path);
    }
    this.paint();
  }

  /** Tastiera nell'elenco; vero se il tasto è stato usato. */
  key(key: string): boolean {
    const i = this.index();
    const l = this.rows.item(i);
    const usable = (j: number) => ["file", "project", "head"].includes(this.rows.item(j)?.kind ?? "");
    const step = (d: number) => {
      for (let j = i < 0 ? (d > 0 ? 0 : this.rows.length - 1) : i + d; j >= 0 && j < this.rows.length; j += d) if (usable(j)) return this.select(j);
    };
    if (key === "ArrowDown") step(1);
    else if (key === "ArrowUp") step(-1);
    else if (!l) return key === "ArrowRight" || key === "ArrowLeft" || key === "Enter";
    else if (key === "ArrowRight") {
      if (l.kind === "project" && !l.open) this.toggle(l.other);
      else if (l.kind === "project" && this.rows.item(i + 1)?.kind === "file") this.select(i + 1);
    } else if (key === "ArrowLeft") {
      if (l.kind === "project" && l.open) this.toggle(l.other);
      else if (l.kind === "file" && l.other) this.select(this.find(`project:${l.other.project.path}`));
    } else if (key === "Enter") this.choose(l);
    else if (key === " ") this.flip(l);
    else return false;
    return true;
  }

  /** Ctrl+Alt+Z sulla riga attiva. */
  discardSelected(): void {
    const l = this.rows.item(this.index());
    if (l?.kind !== "file" || l.other) return;
    const why = this.on.discardBlock();
    if (why) this.on.status(why);
    else this.on.discard(l.change);
  }

  private paint(top = this.rows.top): void {
    const f = this.filter.toLowerCase();
    const keep = (c: Change) => !f || nameOf(c.path).toLowerCase().includes(f);
    const lines: Line[] = [];
    const mine = this.changes.filter(keep);
    if (mine.length) lines.push({ kind: "head" });
    for (const change of mine) lines.push({ kind: "file", root: this.root, change });
    const changed = this.others.filter((o) => o.status.changes.some(keep));
    if (changed.length) lines.push({ kind: "text", text: "Altri progetti", className: "section" });
    for (const other of changed) {
      const path = other.project.path;
      const open = f ? !this.closedInFilter.has(path) : this.expanded.has(path);
      lines.push({ kind: "project", other, open });
      if (open) for (const change of other.status.changes.filter(keep)) lines.push({ kind: "file", root: other.project.root, change, other });
    }
    let message: string | undefined;
    if (f && !mine.length && !changed.length) message = `Nessun file contiene "${this.filter}"`;
    else if (!mine.length && !f) message = this.problem ?? "Nessuna modifica nel progetto corrente";
    if (message) lines.unshift({ kind: "text", text: message, className: "empty" });
    this.rows.set(lines, top);
  }

  private choose(l: Line): void {
    if (l.kind === "text" || l.kind === "head") return;
    this.restoreTop = undefined;
    this.selected = id(l);
    this.rows.redraw();
    if (l.kind === "file" && l.change.added === null) this.on.status(l.change.path + ": file binario");
    else if (l.kind === "file") this.on.open(l.root, l.change);
    else this.toggle(l.other);
  }

  private toggle(o: Other): void {
    const path = o.project.path;
    const set = this.filter ? this.closedInFilter : this.expanded;
    if (!set.delete(path)) set.add(path);
    this.paint();
  }

  private index(): number {
    return this.selected ? this.find(this.selected) : -1;
  }

  private find(key: string): number {
    for (let i = 0; i < this.rows.length; i++) if (id(this.rows.item(i)!) === key) return i;
    return -1;
  }

  private select(i: number): void {
    const l = this.rows.item(i);
    if (!l || l.kind === "text") return;
    this.restoreTop = undefined;
    this.selected = id(l);
    this.rows.reveal(i, false);
    this.rows.redraw();
  }

  private lineAt(target: EventTarget | null): Line | undefined {
    const row = target instanceof Element ? target.closest(".change") : null;
    return row ? this.lineOf.get(row) : undefined;
  }

  private label(name: string): HTMLElement {
    const s = span("name", name);
    const at = this.filter ? name.toLowerCase().indexOf(this.filter.toLowerCase()) : -1;
    if (at >= 0) {
      const mark = document.createElement("mark");
      mark.textContent = name.slice(at, at + this.filter.length);
      s.replaceChildren(name.slice(0, at), mark, name.slice(at + this.filter.length));
    }
    return s;
  }

  private row(l: Line): HTMLElement {
    if (l.kind === "text") return span(l.className, l.text);
    const row = document.createElement("div");
    this.lineOf.set(row, l);
    const sel = id(l) === this.selected ? " sel" : "";
    if (l.kind === "head") {
      row.className = `change head${sel}`;
      row.title = "Seleziona tutti";
      row.append(check(this.headState()), span("name", this.name));
      return row;
    }
    if (l.kind === "project") {
      const { project, status } = l.other;
      row.className = `change other${sel}`;
      row.title = project.path;
      const arrow = document.createElement("i");
      arrow.className = l.open ? "open" : "closed";
      const go = document.createElement("button");
      go.textContent = "Apri";
      go.onclick = () => this.on.switchTo(project);
      row.append(arrow, span("name", project.name), span("dir", status.branch), ...totals(status.changes).slice(1), go);
      return row;
    }
    const c = l.change;
    const at = c.path.lastIndexOf("/");
    row.className = `change ${c.kind}${sel}`;
    row.style.paddingLeft = `${l.other ? 26 : 10}px`;
    row.title = `${LABEL[c.kind]}: ${c.oldPath ? `${c.oldPath} → ` : ""}${c.path}`;
    // REQ-206: solo i file del progetto attivo hanno la casella.
    if (!l.other) row.append(check(this.off.get(this.root)?.has(c.path) || !pickable(c) ? "off" : "on", !pickable(c)));
    row.append(icon("file", c.path), this.label(c.path.slice(at + 1)));
    if (c.prepared && !l.other) {
      const mark = span("prepared", "");
      mark.title = PREPARED;
      row.append(mark);
    }
    row.append(span("dir", c.path.slice(0, Math.max(at, 0))), ...counts(c.added, c.removed));
    return row;
  }

  /** REQ-176: menu sulle righe dei file; per un file eliminato «Mostra nella cartella» è disattivata. */
  private menu(target: Element): MenuItem[] | undefined {
    const l = this.host.contains(target) ? this.lineAt(target) : undefined;
    if (l?.kind !== "file") return undefined;
    const { root, change } = l;
    const why = this.on.discardBlock();
    return [
      ...(l.other ? [] : [{ label: "Scarta modifiche...", keys: "Ctrl+Alt+Z", disabled: !!why, title: why, run: () => this.on.discard(change) }]),
      { label: "Copia percorso", separator: !l.other, run: () => void copyPath(root, change.path).catch((e) => this.on.status(String(e))) },
      { label: "Mostra nella cartella", disabled: change.kind === "deleted", run: () => void showInFolder(root, change.path).catch((e) => this.on.status(String(e))) },
    ];
  }
}
