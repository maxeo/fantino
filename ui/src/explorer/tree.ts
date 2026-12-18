// Albero delle viste Soluzione e Cartelle: righe visibili, cartelle aperte, filtro, tastiera e menu del clic destro.
import { type Change, type Repo, copyPath, filesExist, showInFolder, span } from "../api";
import { counts } from "../changes/filerow";
import { type MenuItem, addMenu } from "../menu/context";
import { type Move, movedPath } from "./entryapi";
import { icon, setMains } from "./icons";
import { parentOf } from "./names";
import { type Node, Nodes } from "./nodes";
import { Picks } from "./picks";
import { Rows } from "./rows";

/** Altezza di una riga, come in style.css. */
const ROW = 22;

/** File eliminati e binari non entrano nelle somme (REQ-182). */
const counted = (c: Change) => c.kind !== "deleted" && c.added !== null && c.removed !== null;

interface Line { node: Node; depth: number; open: boolean }

export interface TreeState { expanded: string[]; selected: string; top: number }

/** Elemento su disco di una riga, per le operazioni sui file. */
export interface Entry {
  key: string;
  path: string;
  dir: boolean;
  /** Cartella in cui nascono i file nuovi (REQ-274). */
  folder: string;
  /** Radice o progetto .NET: non si rinomina, non si sposta e non si elimina da qui. */
  fixed: boolean;
  /** File collegati, solo nella vista Soluzione. */
  group: string[];
}

export interface TreeEvents {
  open: (path: string) => void;
  /** Voci del menu per creare, rinominare, spostare ed eliminare. */
  items: (e: Entry) => MenuItem[];
  /** Voci per più elementi scelti insieme (REQ-426). */
  several: (paths: string[]) => MenuItem[];
  status: (text: string) => void;
}

function entryOf(n: Node): Entry | undefined {
  const { key, target: path } = n;
  if (path === undefined) return undefined;
  const dir = !n.path;
  const fixed = dir && !key.startsWith("dir:");
  return { key, path, dir, fixed, folder: dir ? n.sum ?? "" : parentOf(path), group: n.group ?? [] };
}

export class Tree {
  private nodes!: Nodes;
  private view = "solution";
  private all = false;
  private picks = new Picks();
  private expanded = new Set<string>();
  /** Modifiche dei file, già lette per la vista Modifiche: colori e righe cambiate. */
  private changes = new Map<string, Change>();
  /** Righe aggiunte e tolte in ogni cartella, a qualsiasi livello; "" è la root (REQ-182). */
  private sums = new Map<string, [number, number]>();
  /** Figli già letti dei nodi aperti; si rileggono a ogni ridisegno completo. */
  private kids = new Map<string, Node[]>();
  private filter = "";
  /** Con il filtro tutto è aperto, tranne ciò che si chiude a mano. */
  private closedInFilter = new Set<string>();
  private rows: Rows<Line>;
  private lineOf = new WeakMap<Element, Line>();
  private drawing = 0;
  private restoreTop?: number;

  constructor(private host: HTMLElement, private on: TreeEvents) {
    this.rows = new Rows(host, ROW, (l) => this.row(l));
    host.addEventListener("click", (e) => this.clicked(e));
    host.addEventListener("dblclick", (e) => {
      const l = this.lineAt(e.target);
      if (l?.node.path && !e.ctrlKey && !e.metaKey && !e.shiftKey && !(e.target as Element).closest("i")) this.on.open(l.node.path);
    });
    addMenu((target) => this.menu(target));
  }

  /** Chiave del nodo scelto: resta anche se il nodo non è visibile. */
  private get selected(): string { return this.picks.active; }
  private set selected(key: string) { this.picks.active = key; }

  /** Cambia elenco dei file; `fresh` se è un altro progetto. */
  load(repo: Repo, fresh: boolean): void {
    this.cancel();
    this.kids.clear();
    this.nodes = new Nodes(repo);
    setMains(repo.files);
    if (fresh) {
      this.expanded = new Set(["sln", "root"]);
      this.selected = "";
      this.changes.clear();
      this.sums.clear();
      this.restoreTop = 0;
      this.rows.set([], 0);
    } else this.checkSelection();
  }

  /** Una riga chiusa o fuori indice può esistere ancora; una eliminata non determina più l'ambito. */
  private checkSelection(): void {
    const { nodes } = this;
    const known = new Set([...nodes.repo.files, ...nodes.folders]);
    const doubt = this.picks.all.filter(([, path]) => !known.has(path));
    if (!doubt.length) return;
    void filesExist(nodes.repo.project.root, doubt.map(([, path]) => path)).then((exist) => {
      if (this.nodes !== nodes) return;
      this.picks.drop(doubt.filter((_, i) => !exist[i]).map(([key]) => key));
      this.paintSelection();
    }).catch(() => {});
  }

  /** Chiave dell'elemento scelto, vuota se non c'è: serve agli ambiti della ricerca (REQ-143). */
  get selection(): string {
    return this.selected;
  }

  /** Cosa è aperto e selezionato, per ritrovarlo tornando sul progetto. */
  snapshot(): TreeState {
    return { expanded: [...this.expanded], selected: this.selected, top: this.restoreTop ?? this.rows.top };
  }

  restore(s: TreeState): void {
    this.expanded = new Set(s.expanded);
    this.selected = s.selected;
    this.checkSelection();
    this.restoreTop = s.top;
  }

  /** Ridisegno completo: le cartelle aperte si rileggono. `all`: mostra anche ciò che è fuori indice. */
  async show(view: string, all: boolean): Promise<boolean> {
    if (!this.rows.attached || view !== this.view) {
      this.restoreTop ??= this.rows.top;
      this.rows.set([], 0);
    }
    this.view = view;
    this.all = all;
    this.kids.clear();
    return this.paint();
  }

  /** Annulla un disegno in corso, quando il pannello passa ad altro. */
  cancel(): void {
    this.drawing++;
  }

  /** Filtro per nome; vuoto per la vista completa. Vale dal prossimo `show`. */
  setFilter(text: string): void {
    this.filter = text;
    this.closedInFilter.clear();
    this.kids.clear();
  }

  /** Cartelle del progetto, per sceglierne una. */
  get folders(): string[] {
    return this.nodes.folders;
  }

  /** Elemento della riga attiva, se è l'unica scelta. */
  entry(): Entry | undefined {
    const l = this.rows.attached && !this.picks.many ? this.rows.item(this.index(this.selected)) : undefined;
    return l && entryOf(l.node);
  }

  /** Riga attiva, portata in vista. */
  activeRow(): Element | null {
    const i = this.index(this.selected);
    if (i >= 0) this.rows.reveal(i, false);
    return this.host.querySelector(".rows > .row.sel");
  }

  /** Riga da scegliere dopo aver eliminato `key`: quella che segue allo stesso livello, quella prima o la cartella (REQ-291). */
  neighbour(key: string): string {
    const i = this.index(key);
    const depth = this.rows.item(i)?.depth ?? 0;
    const near = (step: number) => {
      let k = i + step;
      while ((this.rows.item(k)?.depth ?? -1) > depth) k += step;
      return this.rows.item(k);
    };
    const next = near(1);
    return (next?.depth === depth ? next : near(-1))?.node.key ?? "";
  }

  /** Sceglie una riga per chiave e la porta in vista. */
  choose(key: string): void {
    this.selected = key;
    const i = this.index(key);
    if (i >= 0) this.rows.reveal(i, false);
    this.paintSelection();
  }

  /** Le cartelle rinominate o spostate restano aperte (REQ-291). */
  moved(moves: Move[]): void {
    this.expanded = new Set([...this.expanded].map((k) => {
      const [, kind, path] = /^(dir|file):(.+)$/.exec(k) ?? [];
      const to = path && movedPath(path, moves);
      return to ? `${kind}:${to}` : k;
    }));
  }

  /** Apre le cartelle che portano al file, o alla cartella, lo seleziona e, se non è visibile, lo porta al centro. */
  async reveal(path: string, view: string, all: boolean, folder = false): Promise<void> {
    this.selected = `${folder ? "dir" : "file"}:${path}`;
    const keys = this.filter ? [] : this.nodes.pathTo(path, view, all) ?? [];
    if (keys.some((k) => !this.expanded.has(k)) || this.index(this.selected) < 0) {
      for (const k of keys) this.expanded.add(k);
      this.view = view;
      this.all = all;
      if (!(await this.paint())) return;
    }
    if (!this.rows.attached) return;
    const i = this.index(this.selected);
    if (i >= 0) this.rows.reveal(i, true);
    this.paintSelection();
  }

  /** «Espandi tutto»: tutto tranne le cartelle fuori indice. */
  async expandAll(): Promise<void> {
    if (this.filter) {
      this.closedInFilter.clear();
      await this.paint();
      return;
    }
    const run = ++this.drawing;
    const seen = new Set<string>();
    for (let level = [this.root()!]; level.length; ) {
      const next: Node[] = [];
      await Promise.all(level.map(async (n) => {
        if (!n.children || n.off || seen.has(n.key)) return;
        seen.add(n.key);
        for (const child of await this.children(n, run)) next.push(child);
      }));
      if (run !== this.drawing) return;
      level = next;
    }
    for (const key of seen) this.expanded.add(key);
    await this.paint();
  }

  /** «Comprimi tutto»: resta visibile il primo livello sotto la radice. */
  async collapseAll(): Promise<void> {
    if (this.filter) {
      const run = ++this.drawing;
      const root = this.root();
      if (root?.children) {
        this.closedInFilter.delete(root.key);
        const children = await root.children();
        if (run !== this.drawing) return;
        for (const child of children) if (child.children) this.closedInFilter.add(child.key);
      }
      for (let i = 0; i < this.rows.length; i++) {
        const l = this.rows.item(i)!;
        if (l.depth > 0 && l.node.children) this.closedInFilter.add(l.node.key);
      }
    } else this.expanded = new Set(["sln", "root"]);
    await this.paint();
  }

  /** Tastiera nell'albero; vero se il tasto è stato usato. */
  key(key: string, shift = false): boolean {
    if (!this.rows.attached) return false;
    const n = this.rows.length;
    const i = this.index(this.selected);
    if (shift && i >= 0 && (key === "ArrowDown" || key === "ArrowUp")) {
      this.extend(Math.max(0, Math.min(i + (key === "ArrowDown" ? 1 : -1), n - 1)));
      return true;
    }
    const l = this.rows.item(i);
    if (key === "ArrowDown") this.select(i < 0 ? 0 : Math.min(i + 1, n - 1));
    else if (key === "ArrowUp") this.select(i < 0 ? 0 : Math.max(i - 1, 0));
    else if (key === "Home" || key === "End") this.select(key === "Home" ? 0 : n - 1);
    else if (!l) return key === "ArrowRight" || key === "ArrowLeft" || key === "Enter";
    else if (key === "ArrowRight") {
      if (l.node.children && !l.open) this.toggle(l);
      else if (!l.node.children) this.select(i + 1);
      else if ((this.rows.item(i + 1)?.depth ?? 0) > l.depth) this.select(i + 1);
    } else if (key === "ArrowLeft") {
      if (l.open) this.toggle(l);
      else {
        let p = i - 1;
        while (p >= 0 && this.rows.item(p)!.depth >= l.depth) p--;
        this.select(p);
      }
    } else if (key === "Enter") {
      if (l.node.path) this.on.open(l.node.path);
      else if (l.node.children) this.toggle(l);
    } else return false;
    return true;
  }

  private pathKey(path: string): string {
    return this.nodes.repo.project.root.includes("\\") ? path.toLowerCase() : path;
  }

  /** Colora i file modificati e nuovi e mostra le righe cambiate, anche nei file già visibili. */
  mark(changes: Change[]): void {
    this.changes = new Map(changes.map((c) => [this.pathKey(c.path), c]));
    // Le somme delle cartelle si preparano qui, una volta: ogni riga disegnata ne legge una sola.
    this.sums = new Map();
    for (const c of changes) {
      if (!counted(c) || !(c.added! + c.removed!)) continue;
      for (let dir = this.pathKey(c.path); dir; ) {
        dir = dir.slice(0, Math.max(dir.lastIndexOf("/"), 0));
        const s = this.sums.get(dir) ?? [0, 0];
        this.sums.set(dir, [s[0] + c.added!, s[1] + c.removed!]);
      }
    }
    if (this.rows.attached) this.rows.redraw();
  }

  private root(): Node | undefined {
    return this.filter ? this.nodes.filtered(this.view, this.filter, this.all) : this.nodes.root(this.view, this.all);
  }

  private isOpen(n: Node): boolean {
    return this.filter ? !this.closedInFilter.has(n.key) : this.expanded.has(n.key);
  }

  private async children(n: Node, run: number): Promise<Node[]> {
    let c = this.kids.get(n.key);
    if (!c) {
      c = await Promise.resolve(n.children!()).catch((e): Node[] => [{ key: `error:${n.key}`, name: String(e), icon: "file", off: true }]);
      if (run === this.drawing) this.kids.set(n.key, c);
    }
    return c;
  }

  /** Ridisegna con le cartelle già lette, leggendo solo quelle appena aperte. */
  private async paint(): Promise<boolean> {
    const run = ++this.drawing;
    const root = this.root();
    const lines: Line[] = [];
    const walk = async (node: Node, depth: number) => {
      const open = !!node.children && this.isOpen(node);
      lines.push({ node, depth, open });
      if (open) for (const c of await this.children(node, run)) {
        if (run !== this.drawing) return;
        await walk(c, depth + 1);
      }
    };
    if (root) await walk(root, 0);
    if (run !== this.drawing) return false;
    const top = this.restoreTop ?? this.rows.top;
    this.restoreTop = undefined;
    this.rows.set(lines, top, root ? undefined : span("empty", `Nessun file contiene "${this.filter}"`));
    return true;
  }

  private index(key: string): number {
    for (let i = 0; i < this.rows.length; i++) if (this.rows.item(i)!.node.key === key) return i;
    return -1;
  }

  private select(i: number): void {
    const l = this.rows.item(i);
    if (!l) return;
    this.selected = l.node.key;
    this.rows.reveal(i, false);
    this.paintSelection();
  }

  /** Maiusc+clic e Maiusc+frecce: le righe da quella di partenza a `to`. */
  private extend(to: number): void {
    const from = this.index(this.picks.anchor);
    // La riga di partenza può essere nascosta dal filtro o dalla cartella chiusa.
    if (from < 0) return this.select(to);
    const keys = [];
    for (let i = Math.min(from, to); i <= Math.max(from, to); i++) keys.push(this.rows.item(i)!.node.key);
    this.picks.range(keys, this.rows.item(to)!.node.key);
    this.rows.reveal(to, false);
    this.paintSelection();
  }

  /** Segna le righe scelte senza ricrearle, così il doppio clic trova la stessa riga. */
  private paintSelection(): void {
    for (const row of this.host.querySelectorAll(".rows > .row")) row.classList.toggle("sel", this.picks.has(this.lineOf.get(row)?.node.key ?? ""));
  }

  private toggle(l: Line): void {
    const set = this.filter ? this.closedInFilter : this.expanded;
    const add = this.filter ? l.open : !l.open;
    if (add) set.add(l.node.key);
    else set.delete(l.node.key);
    // Chiudendo una cartella si chiude anche ciò che contiene: riaperta, mostra solo il livello sotto (REQ-44).
    if (l.open) {
      for (let i = this.index(l.node.key) + 1; i < this.rows.length && this.rows.item(i)!.depth > l.depth; i++) {
        const n = this.rows.item(i)!.node;
        if (!this.filter) set.delete(n.key);
        else if (n.children) set.add(n.key);
      }
    }
    // Una cartella si rilegge ogni volta che la si apre.
    if (!l.open) this.kids.delete(l.node.key);
    void this.paint();
  }

  private lineAt(target: EventTarget | null): Line | undefined {
    const row = target instanceof Element ? target.closest(".row") : null;
    return row ? this.lineOf.get(row) : undefined;
  }

  private clicked(e: MouseEvent): void {
    const l = this.lineAt(e.target);
    if (!l) return;
    this.host.focus({ preventScroll: true });
    const row = (e.target as Element).closest(".row")!;
    const arrow = (e.target as Element).closest("i");
    if (!arrow && e.shiftKey) return this.extend(this.index(l.node.key));
    if (!arrow && (e.ctrlKey || e.metaKey)) {
      this.picks.toggle(l.node.key);
      return this.paintSelection();
    }
    // Su un file con altri collegati la freccia apre il gruppo, il nome seleziona il file.
    if (l.node.children && (arrow || !l.node.path)) {
      if (!arrow) this.selected = l.node.key;
      // La freccia cambia subito, anche prima che il ridisegno finisca.
      row.querySelector("i")!.className = l.open ? "closed" : "open";
      return this.toggle(l);
    }
    const i = this.index(l.node.key);
    if (i >= 0) this.select(i);
  }

  private row(l: Line): HTMLElement {
    const { node, depth } = l;
    const row = document.createElement("div");
    row.className = `row${node.off ? " off" : ""}${this.picks.has(node.key) ? " sel" : ""}`;
    row.style.paddingLeft = `${6 + depth * 16}px`;
    const arrow = document.createElement("i");
    if (node.children) arrow.className = l.open ? "open" : "closed";
    const name = document.createElement("span");
    name.className = "label";
    if (node.match === undefined) name.textContent = node.name;
    else {
      const mark = document.createElement("mark");
      const end = node.match + this.filter.length;
      mark.textContent = node.name.slice(node.match, end);
      name.append(node.name.slice(0, node.match), mark, node.name.slice(end));
    }
    row.append(arrow, icon(node.icon, node.path ?? node.name), name);
    if (node.note) row.append(span("note", node.note));
    const change = node.path ? this.changes.get(this.pathKey(node.path)) : undefined;
    if (node.path) row.dataset.path = node.path;
    if (change) row.classList.add(change.kind);
    // REQ-182: cartelle, progetti .NET e file principali chiusi mostrano la somma di ciò che contengono.
    const sum = l.open ? undefined : node.group ? this.total([node.path!, ...node.group]) : node.sum !== undefined ? this.sums.get(this.pathKey(node.sum)) : undefined;
    const shown = sum ? counts(sum[0], sum[1]) : change && (change.added !== 0 || change.removed !== 0) ? counts(change.added, change.removed) : undefined;
    if (shown) {
      // Con la colonna stretta si accorcia il nome, non i numeri.
      row.classList.add("counted");
      const n = span("counts", "");
      n.append(...shown);
      row.append(n);
    }
    this.lineOf.set(row, l);
    return row;
  }

  /** Righe cambiate di un gruppo di file collegati; `undefined` se nessuno ne ha. */
  private total(paths: string[]): [number, number] | undefined {
    let added = 0, removed = 0;
    for (const p of paths) {
      const c = this.changes.get(this.pathKey(p));
      if (c && counted(c)) {
        added += c.added!;
        removed += c.removed!;
      }
    }
    return added + removed ? [added, removed] : undefined;
  }

  /** REQ-176, REQ-273; le cartelle di soluzione non hanno menu. */
  private menu(target: Element): MenuItem[] | undefined {
    const l = this.host.contains(target) ? this.lineAt(target) : undefined;
    const rel = l?.node.target;
    if (rel === undefined) return undefined;
    const several = this.picks.paths(l!.node.key);
    if (several) return this.on.several(several);
    const root = this.nodes.repo.project.root;
    // Il doppio clic apre e chiude il nodo: il suo file si apre da qui.
    const file = { project: "Apri file di progetto", solution: "Apri file della soluzione" }[l!.node.icon as string];
    return [
      ...this.on.items(entryOf(l!.node)!),
      ...(file ? [{ label: file, separator: l!.node.icon === "project", run: () => this.on.open(rel) }] : []),
      { label: "Copia percorso", separator: true, run: () => void copyPath(root, rel).catch((e) => this.on.status(String(e))) },
      { label: "Mostra nella cartella", run: () => void showInFolder(root, rel).catch((e) => this.on.status(String(e))) },
    ];
  }
}
