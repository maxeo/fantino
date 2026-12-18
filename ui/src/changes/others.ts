// Modifiche degli altri progetti (REQ-169 - REQ-171), in due sezioni: «Altri progetti», quelli aperti nelle schede, e
// «Progetti recenti», gli altri recenti. Si leggono solo le sezioni aperte, un progetto alla volta e al massimo ogni 30
// secondi, perché non devono pesare sul progetto attivo.
import { type Recent, type Status, gitStatus, recents } from "../api";
import type { Other } from "./list";

const AGE = 30_000;

export type Section = "open" | "recent";

/** Ogni sezione si ricorda aperta o chiusa: all'inizio i progetti aperti si vedono, i recenti no. */
const KEY: Record<Section, string> = { open: "fantino.altriProgetti", recent: "fantino.progettiRecenti" };
const shown = (s: Section) => (localStorage.getItem(KEY[s]) ?? (s === "open" ? "1" : "0")) === "1";

export class OtherProjects {
  list: Other[] = [];
  reading = false;
  readonly expanded: Record<Section, boolean> = { open: shown("open"), recent: shown("recent") };
  private at = 0;
  private id = 0;
  /** Progetto attivo dell'ultima richiesta, per leggere subito quando si apre una sezione. */
  private project = "";
  private cache = new Map<string, { at: number; result: Promise<Status | undefined> }>();

  /** `opened`: progetti aperti nelle schede; `read`: lettura finita. */
  constructor(private opened: () => Recent[], private read: () => void) {}

  /** Progetti aperti nelle schede, oltre a quello attivo: senza, la loro sezione non c'è. */
  get openCount(): number {
    return this.opened().filter((p) => p.path !== this.project).length;
  }

  /** Nuovo progetto attivo: non è più tra gli altri e la lettura precedente non vale più. */
  reset(root: string): void {
    this.id++;
    this.cache.delete(root);
    this.list = [];
    this.at = 0;
    this.reading = false;
  }

  /** Rilegge se una sezione è aperta e sono passati 30 secondi dall'ultima lettura. */
  refresh(project: string): void {
    this.project = project;
    if ((this.expanded.open || this.expanded.recent) && !this.reading && Date.now() - this.at > AGE) void this.load(project);
  }

  /** Apre o chiude una sezione: aperta si legge subito. */
  toggle(s: Section): void {
    this.expanded[s] = !this.expanded[s];
    localStorage.setItem(KEY[s], this.expanded[s] ? "1" : "0");
    this.id++;
    this.reading = false;
    this.at = 0;
    this.refresh(this.project);
  }

  private async load(project: string): Promise<void> {
    this.reading = true;
    const id = ++this.id;
    this.at = Date.now();
    const found: Other[] = [];
    const opened = this.opened().filter((p) => p.path !== project);
    const others = this.expanded.recent ? (await recents()).filter((p) => p.path !== project && !opened.some((o) => o.path === p.path)) : [];
    if (id !== this.id) return;
    const wanted = [...(this.expanded.open ? opened.map((p) => ({ p, open: true })) : []), ...others.map((p) => ({ p, open: false }))];
    for (const root of this.cache.keys()) if (!wanted.some(({ p }) => p.root === root)) this.cache.delete(root);
    for (const { p, open } of wanted) {
      let entry = this.cache.get(p.root);
      if (!entry || Date.now() - entry.at > AGE) {
        entry = { at: Date.now(), result: gitStatus(p.root).catch(() => undefined) };
        this.cache.set(p.root, entry);
      }
      const s = await entry.result;
      if (id !== this.id) return;
      if (s) found.push({ project: p, status: s, open });
    }
    this.list = found;
    this.reading = false;
    this.read();
  }
}
