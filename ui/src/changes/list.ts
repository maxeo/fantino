import { type Change, type Recent, type Status, copyPath, showInFolder, span } from "../api";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { type MenuItem, addMenu } from "../menu/context";

export const LABEL = { modified: "Modificato", added: "Nuovo", deleted: "Eliminato", renamed: "Rinominato", conflict: "In conflitto" };
/** Altezza di una riga, come in style.css. */
const ROW = 26;

/** Un altro progetto recente con il suo stato Git. */
export interface Other { project: Recent; status: Status }

type Line =
  | { kind: "text"; text: string; className: string }
  | { kind: "file"; root: string; change: Change; other?: Other }
  | { kind: "project"; other: Other; open: boolean };

export interface ChangesEvents {
  open: (root: string, c: Change) => void;
  switchTo: (p: Recent) => void;
  status: (text: string) => void;
}

/** Righe aggiunte e tolte, o «binario»: uguali nella vista Modifiche e nell'albero. */
export const counts = (added: number | null, removed: number | null) =>
  added === null ? [span("dir", "binario")] : [span("plus", `+${added}`), span("minus", `-${removed}`)];

export function totals(changes: Change[]): HTMLElement[] {
  const total = (k: "added" | "removed") => changes.reduce((n, c) => n + (c[k] ?? 0), 0);
  return changes.length ? [span("badge", String(changes.length)), ...counts(total("added"), total("removed"))] : [];
}

const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
const id = (l: Line) => (l.kind === "file" ? `${l.root}|${l.change.path}` : l.kind === "project" ? `project:${l.other.project.path}` : "");

export interface ChangesState { selected: string; expanded: string[]; top: number }

export class ChangesList {
  private restoreTop?: number;
  private selected = "";
  private expanded = new Set<string>();
  private filter = "";
  /** Con il filtro gli altri progetti sono aperti, tranne quelli chiusi a mano. */
  private closedInFilter = new Set<string>();
  private root = "";
  private changes: Change[] = [];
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
      this.choose(l);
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
  show(root: string, changes: Change[], others: Other[], problem?: string, pending = false): void {
    const top = this.restoreTop ?? this.rows.top;
    Object.assign(this, { root, changes, others, problem });
    this.paint(top);
    // L'elenco parziale può essere troppo corto per ripristinare lo scorrimento.
    if (!pending || this.rows.top === top) this.restoreTop = undefined;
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
    const usable = (j: number) => this.rows.item(j)?.kind === "file" || this.rows.item(j)?.kind === "project";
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
    else return false;
    return true;
  }

  private paint(top = this.rows.top): void {
    const f = this.filter.toLowerCase();
    const keep = (c: Change) => !f || nameOf(c.path).toLowerCase().includes(f);
    const lines: Line[] = [];
    const mine = this.changes.filter(keep);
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
    if (l.kind === "text") return;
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

  private name(name: string): HTMLElement {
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
    row.append(icon("file", c.path), this.name(c.path.slice(at + 1)), span("dir", c.path.slice(0, Math.max(at, 0))), ...counts(c.added, c.removed));
    return row;
  }

  /** REQ-176: menu sulle righe dei file; per un file eliminato «Mostra nella cartella» è disattivata. */
  private menu(target: Element): MenuItem[] | undefined {
    const l = this.host.contains(target) ? this.lineAt(target) : undefined;
    if (l?.kind !== "file") return undefined;
    const { root, change } = l;
    return [
      { label: "Copia percorso", run: () => void copyPath(root, change.path).catch((e) => this.on.status(String(e))) },
      { label: "Mostra nella cartella", disabled: change.kind === "deleted", run: () => void showInFolder(root, change.path).catch((e) => this.on.status(String(e))) },
    ];
  }
}
