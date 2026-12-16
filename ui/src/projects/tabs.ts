import { type Recent, span } from "../api";
import { avatar } from "./menu";

const KEY = "schede";

/** Schede dei progetti aperti. Quelle non attive ricordano solo nome e percorso. */
export class Tabs {
  private list: Recent[] = JSON.parse(localStorage.getItem(KEY) ?? "[]");
  private active = "";
  private branch = "";

  constructor(
    private host: HTMLElement,
    private open: (path: string) => void,
    private closed: (path: string) => void,
    /** Falso se il progetto deve restare aperto, per esempio per file non salvati. */
    private canClose: (path: string) => Promise<boolean>,
  ) {}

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

  private async close(path: string): Promise<void> {
    const at = this.list.findIndex((t) => t.path === path);
    if (!(this.list[at + 1] ?? this.list[at - 1]) || !(await this.canClose(path))) return;
    const now = this.list.findIndex((t) => t.path === path);
    const next = this.list[now + 1] ?? this.list[now - 1];
    if (now < 0 || !next) return;
    this.drop(path);
    this.closed(path);
    if (path === this.active) this.open(next.path);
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
      tab.onclick = () => { if (!on) this.open(t.path); };
      tab.onauxclick = (e) => { if (e.button === 1) void this.close(t.path); };
      return tab;
    }));
  }
}
