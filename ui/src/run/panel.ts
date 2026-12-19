// Pannello «Avvio» in basso (REQ-326 - REQ-332, REQ-354): l'output dell'app del progetto attivo, con le righe degli
// errori in rosso. Altezza e bordo come gli altri pannelli in basso; ne è aperto uno alla volta.
import { el } from "../api";
import { claimBottom, releaseBottom } from "../build/bottom";
import { type Link, OutputView } from "../build/output";
import { START, clamp, edge } from "../history/layout";
import { type Batch, runClear, runState } from "./api";

export interface RunPanelEvents {
  link: (l: Link) => void;
  /** Riporta lo stato attivo nel file. */
  back: () => void;
}

const OPEN = "avvio-aperto";
const ICON = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><path d="M4.5 2.8v10.4l8.3-5.2z"/></svg>';

export class RunPanel {
  readonly panel = document.createElement("div");
  private strip = document.createElement("button");
  private none = document.createElement("div");
  private output: OutputView;
  private project?: string;
  private root?: string;
  /** Numero dell'avvio mostrato e della riga dopo l'ultima mostrata. */
  private run = 0;
  private end = 0;
  private asked = 0;
  /** Pacchetti arrivati mentre si carica lo stato del progetto. */
  private queue?: Batch[];
  /** Nel progetto c'è stato un avvio. */
  private started = false;

  constructor(private on: RunPanelEvents) {
    const p = this.panel;
    p.id = "run";
    p.hidden = true;
    p.innerHTML = `<div class="edge-top"></div><div class="output"></div>`;
    el("build").after(p);
    this.none.className = "none";
    this.none.textContent = "Nessuna app avviata in questo progetto";
    const out = p.querySelector<HTMLElement>(".output")!;
    out.append(this.none);
    this.output = new OutputView(out, { root: () => this.root, link: (l) => this.on.link(l), clear: () => this.clear() });
    const work = () => p.parentElement!.getBoundingClientRect();
    edge(p.parentElement!, p.querySelector(".edge-top")!, "altezza", START, (e) => clamp(work().bottom - e.clientY, 120, work().height - 150));
    p.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !e.defaultPrevented && !(e.target as Element).closest(".cm-find")) {
        e.preventDefault();
        this.on.back();
      }
    });
    this.strip.id = "strip-run";
    this.strip.title = "Avvio (Alt+4)";
    this.strip.ariaLabel = "Avvio";
    this.strip.innerHTML = ICON;
    this.strip.onclick = () => this.toggle();
    el("strip-history").before(this.strip);
    if (localStorage.getItem(OPEN) === "1") this.show(false);
  }

  get open(): boolean {
    return !this.panel.hidden;
  }

  has(e: Element | null): boolean {
    return !!e && this.panel.contains(e);
  }

  /** Icona della striscia e «Visualizza». */
  toggle(): void {
    if (this.open) this.close();
    else this.show(true);
  }

  /** Alt+4 (REQ-327): come Alt+9 per il pannello Git, apre e porta lì lo stato attivo, o lo chiude se è già lì. */
  key(): void {
    if (this.open && this.has(document.activeElement)) this.close();
    else this.show(true);
  }

  show(focus: boolean): void {
    if (!this.open) {
      this.panel.hidden = false;
      claimBottom("run", () => this.close());
      this.strip.classList.add("on");
      localStorage.setItem(OPEN, "1");
    }
    if (focus) this.output.focus();
  }

  close(): void {
    if (!this.open) return;
    const inside = this.has(document.activeElement);
    this.panel.hidden = true;
    releaseBottom("run");
    this.strip.classList.remove("on");
    localStorage.setItem(OPEN, "0");
    if (inside) this.on.back();
  }

  find(): void {
    this.output.find();
  }

  /** Progetto attivo: si mostra l'output della sua app (REQ-328). */
  async enter(project: string | undefined, root: string | undefined): Promise<void> {
    this.project = project;
    this.root = root;
    const asked = ++this.asked;
    this.run = this.end = 0;
    this.started = false;
    this.output.set([], 0);
    this.paint();
    if (!project) return void (this.queue = undefined);
    this.queue = [];
    let s = await runState(project, 0).catch(() => undefined);
    if (asked !== this.asked) return;
    const started = !!s && (!!s.app || s.run > 0);
    const run = s?.run;
    while (s && asked === this.asked && s.run === run) {
      this.apply({ project, run: s.run, lines: s.lines, reset: false });
      if (!s.more) break;
      s = await runState(project, this.end).catch(() => undefined);
    }
    if (asked !== this.asked) return;
    this.started = started;
    const queued = this.queue ?? [];
    this.queue = undefined;
    for (const b of queued) this.apply(b);
    this.paint();
  }

  batch(b: Batch): void {
    if (b.project !== this.project) return;
    if (this.queue) this.queue.push(b);
    else this.apply(b);
  }

  private apply(b: Batch): void {
    if (b.run < this.run) return;
    this.started = true;
    if (b.run > this.run) {
      this.run = b.run;
      this.output.set([], 0);
      this.end = b.lines.start;
    }
    const skip = Math.max(0, this.end - b.lines.start);
    const lines = b.lines.lines.slice(skip);
    const styles = b.lines.styles?.slice(skip);
    if (this.output.empty && b.lines.trimmed) this.output.set(lines, b.lines.trimmed, styles);
    else this.output.append(lines, b.lines.trimmed, styles);
    this.end = Math.max(this.end, b.lines.start + b.lines.lines.length);
    this.paint();
  }

  private clear(): void {
    if (!this.project) return;
    void runClear(this.project);
    this.output.set([], 0);
    this.paint();
  }

  private paint(): void {
    this.none.hidden = this.started;
  }
}
