// Altri progetti recenti con modifiche (REQ-169 - REQ-171): letti uno alla volta e al massimo ogni 30 secondi, perché
// non devono pesare sul progetto attivo.
import { type Status, gitStatus, recents } from "../api";
import type { Other } from "./list";

const AGE = 30_000;

export class OtherProjects {
  list: Other[] = [];
  reading = false;
  private at = 0;
  private id = 0;
  private cache = new Map<string, { at: number; result: Promise<Status | undefined> }>();

  /** `read`: lettura finita, con il progetto attivo per cui è stata fatta. */
  constructor(private read: () => void) {}

  /** Nuovo progetto attivo: non è più tra gli altri e la lettura precedente non vale più. */
  reset(root: string): void {
    this.id++;
    this.cache.delete(root);
    this.list = [];
    this.at = 0;
    this.reading = false;
  }

  /** Rilegge se sono passati 30 secondi dall'ultima lettura. */
  refresh(project: string): void {
    if (!this.reading && Date.now() - this.at > AGE) void this.load(project);
  }

  private async load(project: string): Promise<void> {
    this.reading = true;
    const id = ++this.id;
    this.at = Date.now();
    const found: Other[] = [];
    const projects = await recents();
    if (id !== this.id) return;
    for (const root of this.cache.keys()) if (!projects.some((p) => p.root === root)) this.cache.delete(root);
    for (const p of projects.filter((p) => p.path !== project)) {
      let entry = this.cache.get(p.root);
      if (!entry || Date.now() - entry.at > AGE) {
        entry = { at: Date.now(), result: gitStatus(p.root).catch(() => undefined) };
        this.cache.set(p.root, entry);
      }
      const s = await entry.result;
      if (id !== this.id) return;
      if (s) found.push({ project: p, status: s });
    }
    this.list = found;
    this.reading = false;
    this.read();
  }
}
