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
  /** Progetti letti, di tutte e due le sezioni: a quale appartengono lo dicono le schede aperte (`opens`). */
  list: Other[] = [];
  readonly expanded: Record<Section, boolean> = { open: shown("open"), recent: shown("recent") };
  /** Sezioni che si stanno leggendo. */
  private pending = new Set<Section>();
  private at = 0;
  private id = 0;
  /** Progetto attivo dell'ultima richiesta, per leggere subito quando si apre una sezione. */
  private project = "";
  private cache = new Map<string, { at: number; result: Promise<Status | undefined> }>();

  /** `opened`: progetti aperti nelle schede; `read`: una sezione è stata letta. */
  constructor(private opened: () => Recent[], private read: () => void) {}

  get reading(): boolean {
    return this.pending.size > 0;
  }

  loading(s: Section): boolean {
    return this.pending.has(s);
  }

  /** Vero se il progetto è aperto in una scheda: sta in «Altri progetti», non tra i recenti. */
  opens(path: string): boolean {
    return this.opened().some((p) => p.path === path);
  }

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
    this.pending.clear();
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
    this.restart();
  }

  /** Si è chiusa una scheda: il suo progetto passa tra i recenti e la lettura in corso non vale più. */
  retab(): void {
    this.restart();
    this.read();
  }

  /** Lettura da capo; gli stati Git letti negli ultimi 30 secondi restano validi. */
  private restart(): void {
    this.id++;
    this.pending.clear();
    this.at = 0;
    this.refresh(this.project);
  }

  private async load(project: string): Promise<void> {
    const id = ++this.id;
    this.at = Date.now();
    const sections = (["open", "recent"] as const).filter((s) => this.expanded[s]);
    for (const s of sections) this.pending.add(s);
    for (const [root, e] of this.cache) if (Date.now() - e.at > AGE) this.cache.delete(root);
    const opened = this.opened().filter((p) => p.path !== project);
    const seen = new Set<string>();
    // Prima i progetti aperti: un recente lento non ritarda la loro sezione.
    for (const s of sections) {
      const projects = s === "open" ? opened : (await recents()).filter((p) => p.path !== project && !opened.some((o) => o.path === p.path));
      if (id !== this.id) return;
      const found: Other[] = [];
      for (const p of projects) {
        seen.add(p.path);
        let entry = this.cache.get(p.root);
        if (!entry) this.cache.set(p.root, (entry = { at: Date.now(), result: gitStatus(p.root).catch(() => undefined) }));
        const status = await entry.result;
        if (id !== this.id) return;
        if (status) found.push({ project: p, status });
      }
      const mine = new Set(projects.map((p) => p.path));
      this.list = [...this.list.filter((o) => !mine.has(o.project.path)), ...found];
      this.pending.delete(s);
      this.read();
    }
    // Con tutte e due le sezioni lette, i progetti che non sono più né aperti né recenti escono dall'elenco.
    if (sections.length === 2) {
      this.list = this.list.filter((o) => seen.has(o.project.path));
      this.read();
    }
  }
}
