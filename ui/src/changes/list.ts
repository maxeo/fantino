import { type Change, type Recent, type Status, copyPath, el, showInFolder, span } from "../api";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { type MenuItem, addMenu } from "../menu/context";
import { FILE_ROW, LABEL, counts } from "./filerow";
import { type Folder, grouped, nameOf } from "./folders";
import type { OtherProjects, Section } from "./others";

/** Scelta di «Raggruppa per cartella», uguale per tutti i progetti (REQ-303). */
const GROUP = "modifiche-per-cartella";
/** Rientro di ogni livello. */
const STEP = 16;

/** Un altro progetto, aperto in una scheda o solo recente, con il suo stato Git. */
export interface Other { project: Recent; status: Status }

/** Suggerimento del segno di REQ-215. */
export const PREPARED = "Un altro programma ha preparato per il commit una versione diversa da quella su disco";

type Line =
  | { kind: "text"; text: string; className: string }
  | { kind: "head" }
  | { kind: "file"; root: string; change: Change; other?: Other; depth?: number }
  | { kind: "folder"; root: string; folder: Folder; other?: Other; depth: number; open: boolean }
  | { kind: "project"; other: Other; open: boolean }
  /** Intestazione di «Altri progetti» o di «Progetti recenti», che si apre e si chiude. */
  | { kind: "others"; section: Section; open: boolean };

export interface ChangesEvents {
  open: (root: string, c: Change) => void;
  switchTo: (p: Recent) => void;
  status: (text: string) => void;
  /** REQ-223: scarta le modifiche di un file del progetto attivo; `discardBlock` dice perché ora non si può. */
  discard: (c: Change) => void;
  discardBlock: () => string | undefined;
  /** Voce «Mostra cronologia» di un file o di una cartella del progetto attivo. */
  history: (path: string, folder: boolean) => MenuItem;
  /** Cambiano i file scelti per il commit. */
  picked: () => void;
  /** Sezioni «Altri progetti» e «Progetti recenti»: aperte o chiuse, e se si stanno leggendo. */
  others: OtherProjects;
}

/** Somma delle righe aggiunte e tolte. */
function sums(changes: Change[]): HTMLElement[] {
  const total = (k: "added" | "removed") => changes.reduce((n, c) => n + (c[k] ?? 0), 0);
  return counts(total("added"), total("removed"));
}

export function totals(changes: Change[]): HTMLElement[] {
  return changes.length ? [span("badge", String(changes.length)), ...sums(changes)] : [];
}

/** Progetto di una riga: due soluzioni nella stessa cartella hanno la stessa root ma non le stesse righe. */
const owner = (l: { root: string; other?: Other }) => (l.other ? `other:${l.other.project.path}` : l.root);
const id = (l: Line) => (l.kind === "file" ? `${owner(l)}|${l.change.path}` : l.kind === "folder" ? `folder:${owner(l)}|${l.folder.path}` : l.kind === "project" ? `project:${l.other.project.path}` : l.kind === "others" ? `others:${l.section}` : l.kind === "head" ? l.kind : "");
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
  /** «Raggruppa per cartella». */
  private group = localStorage.getItem(GROUP) !== "0";
  /** Cartelle chiuse, per root: le altre sono aperte, anche quelle appena comparse (REQ-304). */
  private closed = new Map<string, Set<string>>();
  /** Con il filtro altri progetti e cartelle sono aperti, tranne quelli chiusi a mano. */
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
    this.rows = new Rows(host, FILE_ROW, (l) => this.row(l));
    // Se l'utente scorre mentre gli altri progetti si leggono, la posizione da ripristinare non vale più.
    for (const e of ["wheel", "pointerdown", "keydown"]) host.addEventListener(e, () => { this.restoreTop = undefined; });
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
    const button = el("btn-group");
    button.classList.toggle("on", this.group);
    button.onclick = () => {
      this.group = button.classList.toggle("on");
      localStorage.setItem(GROUP, this.group ? "1" : "0");
      this.paint();
    };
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

  private matching(changes: Change[]): Change[] {
    const f = this.filter.toLowerCase();
    return f ? changes.filter((c) => nameOf(c.path).toLowerCase().includes(f)) : changes;
  }

  /** Con il filtro aperto «Seleziona tutti» riguarda solo i file visibili (REQ-208). */
  private visible(): Change[] {
    return this.matching(this.changes);
  }

  private otherOpen(o: Other): boolean {
    return this.filter ? !this.closedInFilter.has(o.project.path) : this.expanded.has(o.project.path);
  }

  /** Casella di più file insieme: tutto il progetto o una cartella. */
  private state(changes: Change[]): "on" | "off" | "mixed" {
    const off = this.off.get(this.root);
    const files = changes.filter(pickable);
    const n = files.filter((c) => !off?.has(c.path)).length;
    return n && n === files.length ? "on" : n ? "mixed" : "off";
  }

  /** Spazio o clic sulla casella: un file, o tutti dalla riga del progetto o di una cartella. */
  private flip(l: Line): void {
    let off = this.off.get(this.root);
    if (!off) this.off.set(this.root, (off = new Set()));
    if (l.kind === "head" || (l.kind === "folder" && !l.other)) {
      // Con il filtro le cartelle contengono solo i file trovati.
      const files = l.kind === "head" ? this.visible() : l.folder.files;
      const all = this.state(files) === "on";
      for (const c of files.filter(pickable)) {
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

  /** Una catena è chiusa se lo è una sua cartella: così resta chiusa anche se la catena si allunga. Con il filtro vale
   * ciò che si chiude a mano finché il filtro non cambia. */
  private isOpen(root: string, f: Folder): boolean {
    if (this.filter) return !f.chain.some((p) => this.closedInFilter.has(`${root}|${p}`));
    const closed = this.closed.get(root);
    return !closed || !f.chain.some((p) => closed.has(p));
  }

  private setFolder(root: string, f: Folder, open: boolean): void {
    let set = this.closedInFilter;
    let key = (p: string) => `${root}|${p}`;
    if (!this.filter) {
      set = this.closed.get(root) ?? new Set();
      this.closed.set(root, set);
      key = (p) => p;
    }
    if (open) for (const p of f.chain) set.delete(key(p));
    else set.add(key(f.path));
  }

  /** «Espandi tutto» e «Comprimi tutto»: le cartelle e gli elenchi dei file degli altri progetti. Con `known` riguarda
   * solo gli altri progetti arrivati dopo il comando, così non annulla ciò che intanto si è aperto o chiuso a mano. */
  expandAll(open: boolean, known?: Set<string>): void {
    const others = this.others.filter((o) => !known?.has(o.project.path));
    if (this.group) {
      const folders = (root: string, changes: Change[]) => {
        for (const i of grouped(this.matching(changes), () => true)) if ("folder" in i) this.setFolder(root, i.folder, open);
      };
      if (!known) folders(this.root, this.changes);
      // Comprimendo, un progetto già chiuso resta com'era.
      for (const o of others) if (open || this.otherOpen(o)) folders(o.project.root, o.status.changes);
    }
    for (const o of others) {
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
    const usable = (j: number) => ["file", "folder", "project", "head", "others"].includes(this.rows.item(j)?.kind ?? "");
    const step = (d: number) => {
      for (let j = i < 0 ? (d > 0 ? 0 : this.rows.length - 1) : i + d; j >= 0 && j < this.rows.length; j += d) if (usable(j)) return this.select(j);
    };
    if (key === "ArrowDown") step(1);
    else if (key === "ArrowUp") step(-1);
    else if (key === "Home" || key === "End") {
      const all = Array.from({ length: this.rows.length }, (_, j) => j).filter(usable);
      if (all.length) this.select(all[key === "Home" ? 0 : all.length - 1]);
    } else if (!l) return key === "ArrowRight" || key === "ArrowLeft" || key === "Enter";
    else if (key === "ArrowRight") {
      if (l.kind === "project" && !l.open) this.toggle(l.other);
      else if (l.kind === "others" && !l.open) this.toggleOthers(l.section);
      else if (l.kind === "folder" && !l.open) this.toggleFolder(l);
      else if (l.kind === "project" || l.kind === "folder") this.select(i + 1);
      else step(1);
    } else if (key === "ArrowLeft") {
      if (l.kind === "project" && l.open) this.toggle(l.other);
      else if (l.kind === "others" && l.open) this.toggleOthers(l.section);
      else if (l.kind === "folder" && l.open) this.toggleFolder(l);
      else if (l.kind === "file" || l.kind === "folder") this.selectParent(i, l);
    } else if (key === "Enter") this.choose(l);
    else if (key === " ") this.flip(l);
    else return false;
    return true;
  }

  /** Riga che contiene la `i`: la cartella o, al primo livello, l'altro progetto. */
  private selectParent(i: number, l: Line & { kind: "file" | "folder" }): void {
    const depth = l.depth ?? 0;
    for (let j = i - 1; depth && j >= 0; j--) {
      const up = this.rows.item(j)!;
      if (up.kind === "folder" && up.depth < depth) return this.select(j);
    }
    if (l.other) this.select(this.find(`project:${l.other.project.path}`));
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
    const f = this.filter;
    const lines: Line[] = [];
    const add = (root: string, changes: Change[], other?: Other) => {
      if (!this.group) for (const change of changes) lines.push({ kind: "file", root, change, other });
      else for (const i of grouped(changes, (d) => this.isOpen(root, d))) lines.push("folder" in i ? { kind: "folder", root, other, ...i } : { kind: "file", root, other, ...i });
    };
    const mine = this.visible();
    if (mine.length) lines.push({ kind: "head" });
    add(this.root, mine);
    const shown = this.on.others;
    let found = 0;
    const section = (s: Section, empty: string) => {
      const open = shown.expanded[s];
      const ours = this.others.filter((o) => shown.opens(o.project.path) === (s === "open") && o.status.changes.length);
      const changed = open ? ours.filter((o) => this.matching(o.status.changes).length) : [];
      found += changed.length;
      lines.push({ kind: "others", section: s, open });
      const text = shown.loading(s) ? "Lettura dei progetti..." : f && ours.length ? `Nessun file contiene "${f}"` : empty;
      if (open && !changed.length) lines.push({ kind: "text", text, className: "empty" });
      for (const other of changed) {
        const open = this.otherOpen(other);
        lines.push({ kind: "project", other, open });
        if (open) add(other.project.root, this.matching(other.status.changes), other);
      }
    };
    // «Altri progetti» c'è solo se nelle schede ce ne sono altri aperti.
    if (shown.openCount) section("open", "Nessun altro progetto aperto con modifiche");
    section("recent", "Nessun progetto recente con modifiche");
    let message: string | undefined;
    if (f && !mine.length && !found && !shown.reading) message = `Nessun file contiene "${this.filter}"`;
    else if (!mine.length && !f) message = this.problem ?? "Nessuna modifica nel progetto corrente";
    if (message) lines.unshift({ kind: "text", text: message, className: "empty" });
    this.rows.set(lines, top);
  }

  private choose(l: Line): void {
    if (l.kind === "text" || l.kind === "head") return;
    this.restoreTop = undefined;
    this.selected = id(l);
    this.rows.redraw();
    if (l.kind === "others") this.toggleOthers(l.section);
    else if (l.kind === "file") this.on.open(l.root, l.change);
    else if (l.kind === "folder") this.toggleFolder(l);
    else this.toggle(l.other);
  }

  /** REQ-169: le sezioni degli altri progetti si aprono e si chiudono; chiuse non leggono nulla. */
  private toggleOthers(s: Section): void {
    this.on.others.toggle(s);
    this.paint();
  }

  private toggleFolder(l: Line & { kind: "folder" }): void {
    this.setFolder(l.root, l.folder, !l.open);
    this.paint();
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
      row.append(check(this.state(this.visible())), span("name", this.name));
      return row;
    }
    if (l.kind === "others") {
      row.className = `change othershead${sel}`;
      const opened = l.section === "open";
      row.title = l.open ? "Chiudi la sezione" : opened ? "Mostra le modifiche degli altri progetti aperti" : "Mostra le modifiche dei progetti recenti non aperti";
      row.append(Object.assign(document.createElement("i"), { className: l.open ? "open" : "closed" }), span("name", opened ? "Altri progetti" : "Progetti recenti"));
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
    const indent = (l.other ? 26 : 10) + (l.depth ?? 0) * STEP;
    if (l.kind === "folder") {
      const { path, name, files } = l.folder;
      row.className = `change folder${sel}`;
      row.style.paddingLeft = `${indent}px`;
      row.title = path;
      const arrow = document.createElement("i");
      arrow.className = l.open ? "open" : "closed";
      row.append(arrow);
      if (!l.other) row.append(check(this.state(files), !files.some(pickable)));
      row.append(icon("folder"), span("name", name), span("dir", `${files.length} file`), ...sums(files));
      return row;
    }
    const c = l.change;
    const at = c.path.lastIndexOf("/");
    row.className = `change ${c.kind}${sel}`;
    row.style.paddingLeft = `${indent}px`;
    // Nell'albero il posto della freccia resta vuoto: file e cartelle dello stesso livello sono allineati.
    if (l.depth !== undefined) row.append(document.createElement("i"));
    row.title = `${LABEL[c.kind]}: ${c.oldPath ? `${c.oldPath} → ` : ""}${c.path}`;
    // REQ-206: solo i file del progetto attivo hanno la casella.
    if (!l.other) row.append(check(this.off.get(this.root)?.has(c.path) || !pickable(c) ? "off" : "on", !pickable(c)));
    row.append(icon("file", c.path), this.label(c.path.slice(at + 1)));
    if (c.prepared && !l.other) {
      const mark = span("prepared", "");
      mark.title = PREPARED;
      row.append(mark);
    }
    row.append(span("dir", l.depth === undefined ? c.path.slice(0, Math.max(at, 0)) : ""), ...counts(c.added, c.removed));
    return row;
  }

  /** REQ-176, REQ-304: menu sulle righe dei file e delle cartelle; per un file eliminato «Mostra nella cartella» è disattivata. */
  private menu(target: Element): MenuItem[] | undefined {
    const l = this.host.contains(target) ? this.lineAt(target) : undefined;
    if (l?.kind !== "file" && l?.kind !== "folder") return undefined;
    const { root } = l;
    const failed = (e: unknown) => this.on.status(String(e));
    if (l.kind === "folder") {
      const { path } = l.folder;
      return [
        { label: "Copia percorso", run: () => void copyPath(root, path).catch(failed) },
        { label: "Mostra nella cartella", run: () => void showInFolder(root, path).catch(failed) },
        ...(l.other ? [] : [this.on.history(path, true)]),
      ];
    }
    const { change } = l;
    const why = this.on.discardBlock();
    return [
      ...(l.other ? [] : [{ label: "Scarta modifiche...", keys: "Ctrl+Alt+Z", disabled: !!why, title: why, run: () => this.on.discard(change) }]),
      { label: "Copia percorso", separator: !l.other, run: () => void copyPath(root, change.path).catch(failed) },
      { label: "Mostra nella cartella", disabled: change.kind === "deleted", run: () => void showInFolder(root, change.path).catch(failed) },
      ...(l.other ? [] : [this.on.history(change.path, false)]),
    ];
  }
}
