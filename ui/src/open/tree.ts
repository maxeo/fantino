// Albero a sinistra della finestra «Apri»: posti dell'utente e dischi, con le sottocartelle lette quando si aprono (REQ-16).
import { span } from "../api";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { type Place, browseList, browsePlaces, join, same, steps } from "./api";

/** Altezza di una riga, come in open.css, e rientro di un livello. */
const ROW = 22, STEP = 12;
const DISK = "M1.5 4h13v6h-13zM4 7h.5M11 7h1";

interface Node { name: string; path: string; depth: number; root: Node; hidden: boolean; open?: boolean; kids?: Node[]; place?: Place }

/** Per esempio «120 GB liberi su 500 GB». */
function spaceText([free, total]: [number, number]): string {
  const size = (n: number) => {
    const units = ["byte", "KB", "MB", "GB", "TB"];
    let u = 0;
    for (; n >= 1024 && u < units.length - 1; u++) n /= 1024;
    return `${n.toLocaleString("it", { maximumFractionDigits: n < 10 ? 1 : 0 })} ${units[u]}`;
  };
  return `${size(free)} liberi su ${size(total)}`;
}

export class FolderTree {
  private rows: Rows<Node | undefined>;
  private roots: Node[] = [];
  private lines: (Node | undefined)[] = [];
  /** Cartella mostrata al centro e riga scelta con le frecce. */
  private shown?: Node;
  private at?: Node;
  private request = 0;
  private loads = 0;
  private hidden = false;

  constructor(private host: HTMLElement, private show: (path: string) => void) {
    this.rows = new Rows(host, ROW, (n) => this.row(n));
    host.tabIndex = 0;
    host.onclick = (e) => {
      const row = (e.target as Element).closest<HTMLElement>(".node");
      const n = row && this.lines[Number(row.dataset.at)];
      if (!n) return;
      if ((e.target as Element).closest("i")) return void this.toggle(n);
      this.at = this.shown = n;
      this.rows.redraw();
      this.show(n.path);
    };
    host.onkeydown = (e) => {
      if (e.ctrlKey || e.altKey || e.metaKey || !this.key(e.key)) return;
      e.preventDefault();
      e.stopPropagation();
    };
  }

  async load(): Promise<void> {
    const load = ++this.loads;
    const places = await browsePlaces();
    if (load !== this.loads) return;
    this.roots = places.map((place) => {
      const n = { name: place.name, path: place.path, depth: 0, hidden: false, place } as Node;
      n.root = n;
      return n;
    });
    this.shown = this.at = undefined;
    this.paint();
  }

  setHidden(hidden: boolean): void {
    this.hidden = hidden;
    this.paint();
  }

  /** Si apre fino alla cartella mostrata e la evidenzia, restando nello stesso posto o disco se la contiene. */
  async follow(path: string): Promise<void> {
    const request = ++this.request;
    if (this.shown && same(this.shown.path, path)) return this.reveal();
    const now = this.shown?.root;
    const root = now && steps(now.path, path) ? now
      : this.roots.filter((r) => steps(r.path, path)).sort((a, b) => b.path.length - a.path.length)[0];
    let n: Node | undefined = root;
    for (const name of root ? steps(root.path, path)! : []) {
      if (!(await this.read(n!)) || request !== this.request) break;
      const next: Node | undefined = n!.kids!.find((k) => same(k.path, join(n!.path, name)));
      if (!next) break;
      n!.open = true;
      n = next;
    }
    if (request !== this.request) return;
    this.shown = this.at = n && same(n.path, path) ? n : undefined;
    this.paint();
    this.reveal();
  }

  private reveal(): void {
    const i = this.at ? this.lines.indexOf(this.at) : -1;
    if (i >= 0) this.rows.reveal(i, true);
  }

  /** Legge le sottocartelle di un nodo; falso se la cartella non si legge. */
  private async read(n: Node): Promise<boolean> {
    if (n.kids) return true;
    const items = await browseList(n.path).catch(() => undefined);
    n.kids ??= (items ?? []).filter((i) => i.dir && !i.odd).map((i) => ({ name: i.name, path: join(n.path, i.name), depth: n.depth + 1, root: n.root, hidden: i.hidden }));
    return !!items;
  }

  private async toggle(n: Node): Promise<void> {
    if (n.open) {
      n.open = false;
      // Riaprendola si rilegge: intanto le cartelle possono essere cambiate.
      n.kids = undefined;
      if (this.at && this.at !== n && this.at.root === n.root && steps(n.path, this.at.path)) this.at = n;
    } else {
      await this.read(n);
      n.open = true;
    }
    this.paint();
  }

  private key(key: string): boolean {
    const real = this.lines.filter((n) => !!n) as Node[];
    const n = this.at;
    const i = n ? real.indexOf(n) : -1;
    if (key === "ArrowDown" || key === "ArrowUp") this.at = real[Math.max(0, Math.min(real.length - 1, i + (key === "ArrowDown" ? 1 : -1)))];
    else if (key === "Home" || key === "End") this.at = key === "Home" ? real[0] : real[real.length - 1];
    else if (!n) return false;
    else if (key === "ArrowRight") {
      if (!n.open) void this.toggle(n);
      else if (real[i + 1]?.depth > n.depth) this.at = real[i + 1];
    } else if (key === "ArrowLeft") {
      if (n.open) void this.toggle(n);
      else this.at = real.slice(0, i).reverse().find((k) => k.depth < n.depth) ?? n;
    } else if (key === "Enter") {
      this.shown = n;
      this.show(n.path);
    } else return false;
    this.rows.redraw();
    const line = this.lines.indexOf(this.at);
    if (line >= 0) this.rows.reveal(line, false);
    return true;
  }

  private paint(): void {
    this.lines = [];
    const add = (n: Node) => {
      this.lines.push(n);
      if (!n.open) return;
      // La cartella mostrata si vede anche se sta dentro una nascosta.
      for (const k of n.kids ?? []) if (this.hidden || !k.hidden || (this.shown?.root === k.root && steps(k.path, this.shown.path))) add(k);
    };
    let disks = false;
    for (const r of this.roots) {
      // Una riga separa i posti dell'utente dai dischi.
      if (r.place!.disk && !disks && this.lines.length) this.lines.push(undefined);
      disks = r.place!.disk;
      add(r);
    }
    this.rows.set(this.lines);
  }

  private row(n: Node | undefined): HTMLElement {
    const r = document.createElement("div");
    if (!n) {
      r.className = "gap";
      return r;
    }
    r.className = `node${n === this.shown ? " sel" : ""}${n === this.at ? " at" : ""}${n.hidden ? " hidden-item" : ""}`;
    r.dataset.at = String(this.lines.indexOf(n));
    r.style.paddingLeft = `${4 + n.depth * STEP}px`;
    r.title = n.place?.space ? `${n.path}\n${spaceText(n.place.space)}` : n.path;
    const arrow = document.createElement("i");
    // Solo di una cartella già letta si sa che non ha sottocartelle.
    arrow.className = n.kids && !n.kids.length ? "none" : n.open ? "open" : "";
    const pic = icon("folder");
    if (n.place?.disk) {
      pic.className = "ic draw gray";
      pic.innerHTML = `<svg width="16" height="14" viewBox="0 0 16 14" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"><path d="${DISK}"/></svg>`;
    }
    r.append(arrow, pic, span("name", n.name));
    return r;
  }
}
