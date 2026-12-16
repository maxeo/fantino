import { type Recent, copyPath, filesExist, showInFolder, span } from "../api";
import { confirm } from "../dialogs/confirm";
import { type MenuItem, addMenu } from "../menu/context";
import { avatar } from "./menu";

const KEY = "schede";

export interface TabsEvents {
  open: (path: string) => Promise<void>;
  closing: (action: () => Promise<void>) => Promise<void>;
  /** Falso se il progetto deve restare aperto, per esempio per file non salvati. `ask`: nome da confermare. */
  close: (path: string, next?: string, ask?: string) => Promise<boolean>;
  status: (text: string) => void;
}

/** Schede dei progetti aperti. Quelle non attive ricordano solo nome e percorso. */
export class Tabs {
  private list: Recent[] = JSON.parse(localStorage.getItem(KEY) ?? "[]");
  private active = "";
  /** Il progetto attivo non esiste più su disco: un clic sulla sua scheda prova a riaprirlo (REQ-30). */
  private gone = false;
  private branch = "";
  private tabOf = new WeakMap<Element, Recent>();

  constructor(private host: HTMLElement, private on: TabsEvents) {
    addMenu((target) => this.menu(target));
  }

  /** Vero se la scheda attiva si può chiudere: l'ultima rimasta non si chiude, e senza progetto non c'è (REQ-36). */
  get closable(): boolean {
    return !!this.active && this.list.length > 1;
  }

  activate(p: Recent, gone = false): void {
    if (!this.list.some((t) => t.path === p.path)) this.list.push(p);
    this.active = p.path;
    this.gone = gone;
    this.branch = "";
    this.draw();
  }

  /** Scheda del progetto con questo percorso, del file della soluzione o della cartella. */
  find(path: string, keep: (path: string) => boolean): Recent | undefined {
    const same = (a: string) => a === path || (a.includes("\\") && a.toLowerCase() === path.toLowerCase());
    return this.list.find((t) => (same(t.path) || same(t.root)) && keep(t.path));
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
    const path = this.active;
    return this.on.closing(() => this.close(path));
  }

  /** REQ-26: si chiede sempre conferma, tranne se l'ha già chiesta «Chiudi le altre». */
  private async close(path: string, ask = true): Promise<void> {
    const at = this.list.findIndex((t) => t.path === path);
    const next = this.list[at + 1] ?? this.list[at - 1];
    if (at < 0 || !next) return;
    if (await this.on.close(path, path === this.active ? next.path : undefined, ask ? this.list[at].name : undefined)) this.drop(path);
  }

  /** REQ-178: una conferma sola, poi si passa al progetto scelto e si chiudono gli altri uno alla volta. */
  private async closeOthers(keep: string): Promise<void> {
    const names = this.list.filter((t) => t.path !== keep).map((t) => t.name);
    const many = names.length > 1;
    if (many && !(await confirm({ title: `Chiudere gli altri ${names.length} progetti?`, groups: [{ items: names }], ok: "Chiudi" }))) return;
    if (keep !== this.active) await this.on.open(keep);
    if (keep !== this.active) return;
    for (const t of this.list.filter((t) => t.path !== keep)) await this.close(t.path, !many);
  }

  private menu(target: Element): MenuItem[] | undefined {
    const tab = target.closest(".tab");
    const t = tab && this.host.contains(tab) ? this.tabOf.get(tab) : undefined;
    if (!t) return undefined;
    const rel = t.path === t.root ? "" : t.path.slice(t.root.length).replace(/^[\\/]+/, "");
    const fail = (e: unknown) => this.on.status(String(e));
    return [
      { label: "Copia percorso", run: () => void copyPath(t.root, rel).catch(fail) },
      { label: "Mostra nella cartella", disabled: this.gone && t.path === this.active, run: () => void showInFolder(t.root, rel).catch(fail) },
      { label: "Chiudi le altre", separator: true, disabled: this.list.length < 2, run: () => void this.on.closing(() => this.closeOthers(t.path)) },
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
        x.onclick = (e) => { e.stopPropagation(); void this.on.closing(() => this.close(t.path)); };
        tab.append(x);
      }
      tab.onclick = async () => {
        if (!on || this.gone) return void this.on.open(t.path);
        const rel = t.path.slice(t.root.length).replace(/^[\\/]+/, "");
        const [exists] = await filesExist(t.root, [rel]).catch(() => [true]);
        if (!exists && tab.isConnected) void this.on.open(t.path);
      };
      tab.onauxclick = (e) => { if (e.button === 1) void this.on.closing(() => this.close(t.path)); };
      this.tabOf.set(tab, t);
      return tab;
    }));
  }
}
