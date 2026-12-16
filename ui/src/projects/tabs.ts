import { type Recent, fullPath, showInFolder, span } from "../api";
import { type MenuItem, addMenu } from "../menu/context";
import { avatar } from "./menu";

const KEY = "schede";

export interface TabsEvents {
  open: (path: string) => Promise<void> | void;
  closed: (path: string) => void;
  /** Falso se il progetto deve restare aperto, per esempio per file non salvati. */
  canClose: (path: string) => Promise<boolean>;
  status: (text: string) => void;
}

/** Schede dei progetti aperti. Quelle non attive ricordano solo nome e percorso. */
export class Tabs {
  private list: Recent[] = JSON.parse(localStorage.getItem(KEY) ?? "[]");
  private active = "";
  private branch = "";
  private tabOf = new WeakMap<Element, Recent>();

  constructor(private host: HTMLElement, private on: TabsEvents) {
    addMenu((target) => this.menu(target));
  }

  /** Vero se la scheda attiva si può chiudere: l'ultima rimasta non si chiude. */
  get closable(): boolean {
    return this.list.length > 1;
  }

  activate(p: Recent): void {
    if (!this.list.some((t) => t.path === p.path)) this.list.push(p);
    this.active = p.path;
    this.branch = "";
    this.draw();
  }

  setBranch(branch: string): void {
    this.branch = branch;
    this.draw();
  }

  /** Toglie un progetto che non si può più aprire. */
  drop(path: string): void {
    this.list = this.list.filter((t) => t.path !== path);
    this.draw();
  }

  /** «Chiudi progetto» del pulsante menu. */
  closeActive(): Promise<void> {
    return this.close(this.active);
  }

  private async close(path: string): Promise<void> {
    const at = this.list.findIndex((t) => t.path === path);
    if (!(this.list[at + 1] ?? this.list[at - 1]) || !(await this.on.canClose(path))) return;
    const now = this.list.findIndex((t) => t.path === path);
    const next = this.list[now + 1] ?? this.list[now - 1];
    if (now < 0 || !next) return;
    this.drop(path);
    this.on.closed(path);
    if (path === this.active) void this.on.open(next.path);
  }

  /** REQ-178: si passa al progetto scelto, poi si chiudono gli altri uno alla volta, con le loro conferme. */
  private async closeOthers(keep: string): Promise<void> {
    if (keep !== this.active) await this.on.open(keep);
    if (keep !== this.active) return;
    for (const t of this.list.filter((t) => t.path !== keep)) await this.close(t.path);
  }

  private menu(target: Element): MenuItem[] | undefined {
    const tab = target.closest(".tab");
    const t = tab && this.host.contains(tab) ? this.tabOf.get(tab) : undefined;
    if (!t) return undefined;
    const rel = t.path === t.root ? "" : t.path.slice(t.root.length).replace(/^[\\/]+/, "");
    const fail = (e: unknown) => this.on.status(String(e));
    return [
      { label: "Copia percorso", run: () => void navigator.clipboard.writeText(fullPath(t.root, rel)).catch(fail) },
      { label: "Mostra nella cartella", run: () => void showInFolder(t.root, rel).catch(fail) },
      { label: "Chiudi le altre", separator: true, disabled: this.list.length < 2, run: () => void this.closeOthers(t.path) },
    ];
  }

  private draw(): void {
    localStorage.setItem(KEY, JSON.stringify(this.list));
    this.host.replaceChildren(...this.list.map((t) => {
      const on = t.path === this.active;
      const tab = document.createElement("div");
      tab.className = on ? "tab on" : "tab";
      tab.title = t.path;
      tab.append(avatar(t.name), span("name", t.name));
      if (on && this.branch) tab.append(span("branch", this.branch));
      if (this.list.length > 1) {
        const x = document.createElement("button");
        x.textContent = "×";
        x.title = "Chiudi il progetto";
        x.onclick = (e) => { e.stopPropagation(); void this.close(t.path); };
        tab.append(x);
      }
      tab.onclick = () => { if (!on) void this.on.open(t.path); };
      tab.onauxclick = (e) => { if (e.button === 1) void this.close(t.path); };
      this.tabOf.set(tab, t);
      return tab;
    }));
  }
}
