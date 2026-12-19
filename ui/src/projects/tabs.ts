import { type Recent, copyPath, filesExist, showInFolder, span } from "../api";
import { type MenuItem, addMenu } from "../menu/context";
import { avatar } from "./menu";

const KEY = "schede";
/** Insetto sulla scheda di un progetto con l'app avviata con il debugger (REQ-318). */
const BUG_SMALL = '<svg width="10" height="10" viewBox="0 0 10 10"><ellipse cx="5" cy="6" rx="2.4" ry="3" fill="currentColor"/><path d="M3.3 2.6 2.2 1.5M6.7 2.6l1.1-1.1M2.6 5H1M7.4 5H9M2.6 7.5H1.2M7.4 7.5h1.4" stroke="currentColor" stroke-width="1"/></svg>';

export interface TabsEvents {
  open: (path: string) => Promise<void>;
  closing: (action: () => Promise<void>) => Promise<void>;
  /** Falso se i progetti devono restare aperti, per esempio per file non salvati. */
  close: (projects: Recent[], next?: string) => Promise<boolean>;
  status: (text: string) => void;
  /** Una scheda è stata tolta: il suo progetto passa da «Altri progetti» ai recenti (REQ-169). */
  dropped: (path: string) => void;
  /** Clic sul nome del branch della scheda attiva (REQ-234). */
  branch: (at: HTMLElement) => void;
}

/** Branch e commit da inviare e da ricevere (REQ-233). */
export interface Sync { branch: string; detached?: boolean; commit?: string; upstream: string | null; ahead: number; behind: number }

/** Suggerimento dei numeri, per esempio «2 commit da inviare a origin/main, 3 da ricevere». */
export function syncTitle(s: Pick<Sync, "upstream" | "ahead" | "behind">): string {
  const out = s.ahead ? `${s.ahead} commit da inviare a ${s.upstream}` : "";
  const ins = s.behind ? (out ? `${s.behind} da ricevere` : `${s.behind} commit da ricevere da ${s.upstream}`) : "";
  return [out, ins].filter(Boolean).join(", ");
}

/** Schede dei progetti aperti. Quelle non attive ricordano solo nome e percorso. */
export class Tabs {
  private list: Recent[] = JSON.parse(localStorage.getItem(KEY) ?? "[]");
  private active = "";
  /** Il progetto attivo non esiste più su disco: un clic sulla sua scheda prova a riaprirlo (REQ-30). */
  private gone = false;
  private sync: Sync = { branch: "", upstream: null, ahead: 0, behind: 0 };
  /** Progetti con un'operazione Git in corso (REQ-192) e con una compilazione in corso (REQ-318). */
  private busy = new Set<string>();
  private building = new Set<string>();
  /** Progetti con un'operazione NuGet in corso, per percorso (REQ-433). */
  private nuget = new Set<string>();
  /** Progetti con un'app avviata, con il suggerimento e se è avviata con il debugger (REQ-318). */
  private apps = new Map<string, { title: string; debug: boolean }>();
  private listeners: (() => void)[] = [];
  private tabOf = new WeakMap<Element, Recent>();

  constructor(private host: HTMLElement, private on: TabsEvents) {
    addMenu((target) => this.menu(target));
  }

  /** Vero se la scheda attiva si può chiudere: l'ultima rimasta non si chiude, e senza progetto non c'è (REQ-36). */
  get closable(): boolean {
    return !!this.active && this.list.length > 1;
  }

  /** Progetti aperti nelle schede (REQ-169). */
  get opened(): Recent[] {
    return this.list;
  }

  activate(p: Recent, gone = false): void {
    if (!this.list.some((t) => t.path === p.path)) this.list.push(p);
    this.active = p.path;
    this.gone = gone;
    this.sync = { branch: "", upstream: null, ahead: 0, behind: 0 };
    this.draw();
    for (const l of this.listeners) l();
  }

  /** `listener` riceve ogni cambio del progetto attivo. */
  activated(listener: () => void): void {
    this.listeners.push(listener);
  }

  /** Scheda del progetto con questo percorso, del file della soluzione o della cartella. */
  find(path: string, keep: (path: string) => boolean): Recent | undefined {
    const same = (a: string) => a === path || (a.includes("\\") && a.toLowerCase() === path.toLowerCase());
    return this.list.find((t) => (same(t.path) || same(t.root)) && keep(t.path));
  }

  setSync(sync: Sync): void {
    this.sync = sync;
    this.draw();
  }

  setBusy(roots: Set<string>): void {
    this.busy = roots;
    this.draw();
  }

  /** Progetti con una compilazione in corso, per percorso. */
  setBuilding(paths: Set<string>): void {
    this.building = paths;
    this.draw();
  }

  /** Progetti con un'operazione NuGet in corso, per percorso. */
  setNuget(paths: Set<string>): void {
    this.nuget = paths;
    this.draw();
  }

  /** Progetti con un'app avviata, per percorso, con il suggerimento del segno. */
  setRunning(apps: Map<string, { title: string; debug: boolean }>): void {
    this.apps = apps;
    this.draw();
  }

  /** Toglie la scheda di un progetto chiuso o che non si può più aprire, con l'output delle sue compilazioni. */
  drop(path: string): void {
    this.list = this.list.filter((t) => t.path !== path);
    this.draw();
    this.on.dropped(path);
  }

  /** «Chiudi progetto» del pulsante menu. */
  closeActive(): Promise<void> {
    const path = this.active;
    return this.on.closing(() => this.close(path));
  }

  /** REQ-26: si chiede sempre conferma. */
  private async close(path: string): Promise<void> {
    const at = this.list.findIndex((t) => t.path === path);
    const next = this.list[at + 1] ?? this.list[at - 1];
    if (at < 0 || !next) return;
    if (await this.on.close([this.list[at]], path === this.active ? next.path : undefined)) this.drop(path);
  }

  /** REQ-178: una conferma sola prima di cambiare progetto o chiudere una scheda. */
  private async closeOthers(keep: string): Promise<void> {
    const others = this.list.filter((t) => t.path !== keep);
    if (!others.length || others.length === this.list.length) return;
    if (await this.on.close(others, keep === this.active ? undefined : keep)) {
      for (const t of others) this.drop(t.path);
    }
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
      // REQ-250: con HEAD staccato c'è il codice breve del commit.
      const commit = this.sync.detached && this.sync.commit;
      if (on && (this.sync.branch || commit)) {
        const b = span(commit ? "branch detached" : "branch", commit || this.sync.branch);
        if (commit) b.title = `Non sei su un branch: commit ${commit}`;
        b.onclick = (e) => { e.stopPropagation(); this.on.branch(b); };
        tab.append(b);
        // Un valore zero non compare; senza branch remoto collegato non ci sono numeri.
        const { ahead, behind } = this.sync;
        if (this.sync.upstream && (ahead || behind)) {
          const n = span("sync", [ahead ? `↑${ahead}` : "", behind ? `↓${behind}` : ""].filter(Boolean).join(" "));
          n.title = syncTitle(this.sync);
          tab.append(n);
        }
      }
      if (this.busy.has(t.root)) {
        const spin = span("spin", "");
        spin.title = "È in corso un'operazione Git";
        tab.append(spin);
      }
      if (this.building.has(t.path)) {
        const spin = span("spin step", "");
        spin.title = "Compilazione in corso";
        tab.append(spin);
      }
      if (this.nuget.has(t.path)) {
        const spin = span("spin step", "");
        spin.title = "Operazione NuGet in corso";
        tab.append(spin);
      }
      const app = this.apps.get(t.path);
      if (app) {
        const mark = span("app", "");
        mark.innerHTML = app.debug ? BUG_SMALL : '<svg width="10" height="10" viewBox="0 0 10 10"><path d="M2 1v8l7-4z" fill="currentColor"/></svg>';
        mark.title = app.title;
        tab.append(mark);
      }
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
