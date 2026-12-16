import { type Change, type Recent, type Status, span } from "../api";
import { icon } from "../explorer/icons";

const LABEL = { modified: "Modificato", added: "Nuovo", deleted: "Eliminato", renamed: "Rinominato", conflict: "In conflitto" };

/** Un altro progetto recente con il suo stato Git. */
export interface Other { project: Recent; status: Status }

const counts = (added: number | null, removed: number | null) =>
  added === null ? [span("dir", "binario")] : [span("plus", `+${added}`), span("minus", `-${removed}`)];

export function totals(changes: Change[]): HTMLElement[] {
  const total = (k: "added" | "removed") => changes.reduce((n, c) => n + (c[k] ?? 0), 0);
  return changes.length ? [span("badge", String(changes.length)), ...counts(total("added"), total("removed"))] : [];
}

export class ChangesList {
  private selected = "";
  private expanded = new Set<string>();

  constructor(
    private host: HTMLElement,
    private open: (root: string, c: Change) => void,
    private switchTo: (p: Recent) => void,
  ) {}

  /** Modifiche del progetto corrente e, sotto, gli altri progetti che ne hanno. */
  show(root: string, changes: Change[], others: Other[]): void {
    const top = this.host.scrollTop;
    const body = document.createElement("div");
    if (!changes.length) body.append(span("empty", "Nessuna modifica nel progetto corrente"));
    for (const c of changes) body.append(this.file(root, c, 0));
    const changed = others.filter((o) => o.status.changes.length);
    if (changed.length) body.append(span("section", "Altri progetti"));
    for (const o of changed) this.project(body, o);
    this.host.replaceChildren(body);
    this.host.scrollTop = top;
  }

  private file(root: string, c: Change, indent: number): HTMLElement {
    const row = document.createElement("div");
    const at = c.path.lastIndexOf("/");
    const id = `${root}|${c.path}`;
    row.className = `change ${c.kind}${id === this.selected ? " sel" : ""}`;
    row.style.paddingLeft = `${10 + indent}px`;
    row.title = `${LABEL[c.kind]}: ${c.oldPath ? `${c.oldPath} → ` : ""}${c.path}`;
    row.append(icon("file", c.path), span("name", c.path.slice(at + 1)), span("dir", c.path.slice(0, Math.max(at, 0))), ...counts(c.added, c.removed));
    row.onclick = () => {
      this.host.querySelector(".sel")?.classList.remove("sel");
      row.classList.add("sel");
      this.selected = id;
      this.open(root, c);
    };
    return row;
  }

  private project(parent: HTMLElement, { project, status }: Other): void {
    const row = document.createElement("div");
    row.className = "change other";
    row.title = project.path;
    const arrow = document.createElement("i");
    const go = document.createElement("button");
    go.textContent = "Apri";
    go.onclick = (e) => { e.stopPropagation(); this.switchTo(project); };
    row.append(arrow, span("name", project.name), span("dir", status.branch), ...totals(status.changes).slice(1), go);
    const body = document.createElement("div");
    const draw = () => {
      const open = this.expanded.has(project.path);
      arrow.className = open ? "open" : "closed";
      body.replaceChildren(...(open ? status.changes.map((c) => this.file(project.root, c, 16)) : []));
    };
    row.onclick = () => {
      if (!this.expanded.delete(project.path)) this.expanded.add(project.path);
      draw();
    };
    draw();
    parent.append(row, body);
  }
}
