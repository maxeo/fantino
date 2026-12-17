// Area del commit in fondo alla vista Modifiche (REQ-209 - REQ-212): branch, file scelti, messaggio e «Commit».
import { el } from "../api";

/** Messaggi non ancora committati, per progetto: restano anche riaprendo Fantino (REQ-212). */
const KEY = "messaggi-commit";
/** Righe oltre le quali la casella scorre. */
const LINES = 10;

export interface CommitState {
  branch: string;
  detached: boolean;
  picked: number;
  total: number;
  hidden: number;
  /** Perché il commit non si può fare adesso, oltre a scelta e messaggio. */
  blocked?: string;
}

export class CommitBox {
  private box = el("commit");
  private branch = el("commit-branch");
  private count = el("commit-count");
  readonly message = el<HTMLTextAreaElement>("commit-message");
  private button = el<HTMLButtonElement>("commit-run");
  private project = "";
  private state?: CommitState;
  private running = false;

  constructor(run: () => void) {
    this.message.oninput = () => {
      this.save();
      this.grow();
      this.paint();
    };
    // REQ-210: Ctrl+Invio nella casella vale come «Commit».
    this.message.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      if (!this.button.disabled) run();
    });
    this.button.onclick = run;
  }

  /** Cambiando progetto torna il suo messaggio. */
  enter(project: string): void {
    this.project = project;
    this.message.value = this.stored()[project] ?? "";
    this.grow();
  }

  /** Visibile solo nella vista Modifiche di un progetto sotto Git. */
  show(visible: boolean): void {
    if (this.box.hidden === !visible) return;
    this.box.hidden = !visible;
    if (visible) this.grow();
  }

  update(state: CommitState): void {
    this.state = state;
    this.paint();
  }

  /** Durante il commit l'area è disattivata (REQ-216). */
  setRunning(on: boolean): void {
    this.running = on;
    this.message.disabled = on;
    this.paint();
  }

  /** Commit riuscito: la casella si svuota. */
  clear(project: string): void {
    const all = this.stored();
    delete all[project];
    localStorage.setItem(KEY, JSON.stringify(all));
    if (project === this.project) {
      this.message.value = "";
      this.grow();
      this.paint();
    }
  }

  focus(): void {
    this.message.focus();
  }

  private paint(): void {
    const s = this.state;
    if (!s) return;
    // Finché lo stato non è letto il branch non si sa: niente «Commit su» a metà.
    this.branch.textContent = s.detached ? "Commit senza branch" : s.branch ? `Commit su ${s.branch}` : "Commit";
    this.branch.classList.toggle("detached", s.detached);
    this.branch.title = s.detached ? "Non sei su un branch: il commit non apparterrà a nessun branch" : "";
    this.count.textContent = `${s.picked} di ${s.total} file${s.hidden ? `, ${s.hidden} nascosti dal filtro` : ""}`;
    const why = this.running ? "" : s.blocked ?? (!s.picked ? "Seleziona almeno un file" : !this.message.value.trim() ? "Scrivi il messaggio del commit" : "");
    this.button.disabled = this.running || !!why;
    // Il suggerimento sta anche attorno al pulsante: su un pulsante disattivato il passaggio del mouse non arriva.
    this.button.title = this.button.parentElement!.title = why;
  }

  /** La casella si allarga fino a 10 righe, poi scorre. */
  private grow(): void {
    const m = this.message;
    if (this.box.hidden) return;
    const cs = getComputedStyle(m);
    const px = (v: string) => parseFloat(v) || 0;
    const border = px(cs.borderTopWidth) + px(cs.borderBottomWidth);
    const max = (px(cs.lineHeight) || 18) * LINES + px(cs.paddingTop) + px(cs.paddingBottom) + border;
    m.style.height = "auto";
    m.style.height = `${Math.min(m.scrollHeight + border, max)}px`;
  }

  private save(): void {
    const all = this.stored();
    if (this.message.value) all[this.project] = this.message.value;
    else delete all[this.project];
    localStorage.setItem(KEY, JSON.stringify(all));
  }

  private stored(): Record<string, string> {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? "{}");
    } catch {
      return {};
    }
  }
}
