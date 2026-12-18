// Pannello «Compilazione» in basso (REQ-326 - REQ-338): a sinistra «Errori e avvisi», a destra l'output, del progetto
// attivo. Altezza e bordo come il pannello Git; ne è aperto uno alla volta.
import { el } from "../api";
import { START, clamp, edge } from "../history/layout";
import { type Batch, type Diagnostic, buildClear, buildState } from "./api";
import { claimBottom, releaseBottom } from "./bottom";
import { type Link, OutputView } from "./output";
import { Problems } from "./problems";

export interface PanelEvents {
  open: (d: Diagnostic, focus: boolean) => void;
  link: (l: Link) => void;
  /** Riporta lo stato attivo nel file. */
  back: () => void;
}

const OPEN = "compilazione-aperta";
const ICON = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><path d="M2.5 2.5h11v11h-11zM5 6h6M5 8.5h6M5 11h3.5"/></svg>';

export class BuildPanel {
  readonly panel = document.createElement("div");
  private strip = document.createElement("button");
  private none = document.createElement("div");
  private output: OutputView;
  private problems: Problems;
  /** Percorso con cui è aperto il progetto mostrato, e la sua cartella. */
  private project?: string;
  private root?: string;
  /** Numero della compilazione mostrata e della riga dopo l'ultima mostrata. */
  private build = 0;
  private end = 0;
  private asked = 0;
  /** Pacchetti arrivati mentre si carica lo stato del progetto: si applicano dopo, sopra lo stato. */
  private queue?: Batch[];
  /** Nel progetto c'è stata una compilazione. */
  private built = false;

  constructor(private on: PanelEvents) {
    const p = this.panel;
    p.id = "build";
    p.hidden = true;
    p.innerHTML = `<div class="edge-top"></div><div class="problems"><div class="bar"><span class="title">Errori e avvisi</span>
      <button class="err on"></button><button class="warn on"></button></div><div class="list" tabindex="0"></div></div>
      <div class="edge-side"></div><div class="output"></div>`;
    el("history").after(p);
    this.none.className = "none";
    this.none.textContent = "Nessuna compilazione in questo progetto";
    const out = p.querySelector<HTMLElement>(".output")!;
    out.append(this.none);
    this.output = new OutputView(out, { root: () => this.root, link: (l) => this.on.link(l), clear: () => this.clear() });
    this.problems = new Problems(p.querySelector(".list")!, p.querySelector(".err")!, p.querySelector(".warn")!, { open: (d, f) => this.on.open(d, f) });
    const work = () => p.parentElement!.getBoundingClientRect();
    const box = () => p.getBoundingClientRect();
    edge(p.parentElement!, p.querySelector(".edge-top")!, "altezza", START, (e) => clamp(work().bottom - e.clientY, 120, work().height - 150));
    edge(p, p.querySelector(".edge-side")!, "elenco-compilazione", 420, (e) => clamp(e.clientX - box().left, 200, box().width - 250));
    p.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !e.defaultPrevented && !(e.target as Element).closest(".cm-find")) {
        e.preventDefault();
        this.on.back();
      }
    });
    this.strip.id = "strip-build";
    this.strip.title = this.strip.ariaLabel = "Compilazione";
    this.strip.innerHTML = ICON;
    this.strip.onclick = () => this.toggle();
    el("strip-history").before(this.strip);
    if (localStorage.getItem(OPEN) === "1") this.show(false);
  }

  get open(): boolean {
    return !this.panel.hidden;
  }

  /** Lo stato attivo è nel pannello. */
  has(e: Element | null): boolean {
    return !!e && this.panel.contains(e);
  }

  /** Icona della striscia e «Visualizza» (REQ-327). */
  toggle(): void {
    if (this.open) this.close();
    else this.show(true);
  }

  /** `focus`: lo stato attivo va nell'elenco; altrimenti resta dov'è (REQ-334). */
  show(focus: boolean): void {
    if (!this.open) {
      this.panel.hidden = false;
      claimBottom("build", () => this.close());
      this.strip.classList.add("on");
      localStorage.setItem(OPEN, "1");
    }
    if (focus) this.problems.list.focus();
  }

  close(): void {
    if (!this.open) return;
    const inside = this.has(document.activeElement);
    this.panel.hidden = true;
    releaseBottom("build");
    this.strip.classList.remove("on");
    localStorage.setItem(OPEN, "0");
    if (inside) this.on.back();
  }

  find(): void {
    this.output.find();
  }

  /** Progetto attivo, aperto con il percorso `project` nella cartella `root`: si mostrano la sua compilazione e il suo
   * output (REQ-328). */
  async enter(project: string | undefined, root: string | undefined): Promise<void> {
    this.project = project;
    this.root = root;
    const asked = ++this.asked;
    this.build = this.end = 0;
    this.built = false;
    this.output.set([], 0);
    this.problems.set([]);
    this.paint();
    if (!project) return void (this.queue = undefined);
    this.queue = [];
    // Lo stato arriva a pagine; se nel frattempo è iniziata un'altra compilazione, la completano i pacchetti in coda.
    let s = await buildState(project, 0, 0).catch(() => undefined);
    if (asked !== this.asked) return;
    const built = !!s && (s.running || !!s.finished || s.lines.start + s.lines.lines.length > 0);
    const build = s?.build;
    while (s && asked === this.asked && s.build === build) {
      this.apply({ project, build: s.build, lines: s.lines, diagnostics: s.diagnostics, from: s.from, reset: false });
      if (!s.more) break;
      s = await buildState(project, this.end, this.problems.count).catch(() => undefined);
    }
    if (asked !== this.asked) return;
    this.built = built;
    const queued = this.queue ?? [];
    this.queue = undefined;
    for (const b of queued) this.apply(b);
    this.paint();
  }

  /** Righe ed errori arrivati dalla compilazione di un progetto. */
  batch(b: Batch): void {
    if (b.project !== this.project) return;
    if (this.queue) this.queue.push(b);
    else this.apply(b);
  }

  /** Applica un pacchetto sopra ciò che è mostrato, saltando le righe e gli errori che ci sono già. */
  private apply(b: Batch): void {
    // Di una compilazione precedente a quella mostrata.
    if (b.build < this.build) return;
    this.built = true;
    if (b.build > this.build) {
      this.build = b.build;
      this.output.set([], 0);
      this.problems.set([]);
      this.end = b.lines.start;
    }
    const skip = Math.max(0, this.end - b.lines.start);
    if (this.output.empty && b.lines.trimmed) this.output.set(b.lines.lines.slice(skip), b.lines.trimmed);
    else this.output.append(b.lines.lines.slice(skip), b.lines.trimmed);
    this.end = Math.max(this.end, b.lines.start + b.lines.lines.length);
    this.problems.add(b.diagnostics, b.from);
    this.paint();
  }

  /** «Pulisci»: l'output mostrato si svuota, l'elenco resta. */
  private clear(): void {
    if (!this.project) return;
    void buildClear(this.project);
    this.output.set([], 0);
    this.paint();
  }

  private paint(): void {
    this.none.hidden = this.built;
  }
}
