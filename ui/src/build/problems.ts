// Elenco «Errori e avvisi» del pannello Compilazione (REQ-335 - REQ-337): nell'ordine della compilazione, filtrabile
// per tipo, con un clic o Invio che apre il file alla riga dell'errore.
import { span } from "../api";
import type { Diagnostic } from "./api";

export interface ProblemsEvents {
  /** Apre il file dell'errore; `focus`: lo stato attivo va nel file. */
  open: (d: Diagnostic, focus: boolean) => void;
}

const ICON = {
  error: '<svg width="14" height="14" viewBox="0 0 16 16"><circle cx="8" cy="8" r="6.5" fill="#c75450"/><path d="M8 4.3v4.6" stroke="#fff" stroke-width="1.6"/><circle cx="8" cy="11.4" r="1" fill="#fff"/></svg>',
  warning: '<svg width="14" height="14" viewBox="0 0 16 16"><path d="M8 1.6 15 14H1Z" fill="#e3b341"/><path d="M8 5.6v4" stroke="#1c1c1c" stroke-width="1.6"/><circle cx="8" cy="12" r="1" fill="#1c1c1c"/></svg>',
};

/** Nome del file con la posizione, per esempio «Program.cs riga 2, colonna 19». */
function place(d: Diagnostic): string {
  if (!d.file) return d.tool ?? d.project ?? "";
  const name = d.file.split(/[\\/]/).pop()!;
  return d.line ? `${name} riga ${d.line}${d.column ? `, colonna ${d.column}` : ""}` : name;
}

export class Problems {
  private items: Diagnostic[] = [];
  private selected = -1;
  private counts = { errors: 0, warnings: 0 };

  constructor(readonly list: HTMLElement, private errors: HTMLButtonElement, private warnings: HTMLButtonElement, private on: ProblemsEvents) {
    for (const [b, kind] of [[errors, "error"], [warnings, "warning"]] as const) {
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        b.classList.toggle("on");
        this.list.classList.toggle(`no-${kind}`, !b.classList.contains("on"));
        if (this.selected >= 0 && !this.visible(this.selected)) this.select(-1);
      };
    }
    list.addEventListener("click", (e) => {
      const row = (e.target as Element).closest<HTMLElement>(".problem");
      if (!row) return;
      this.select(Number(row.dataset.i));
      this.on.open(this.items[this.selected], false);
    });
    list.addEventListener("keydown", (e) => this.key(e));
    this.paintCounts();
  }

  /** Errori nell'elenco. */
  get count(): number {
    return this.items.length;
  }

  /** Sostituisce l'elenco. */
  set(items: Diagnostic[]): void {
    this.items = [];
    this.counts = { errors: 0, warnings: 0 };
    this.selected = -1;
    this.list.replaceChildren();
    this.add(items, 0);
    this.paintCounts();
  }

  /** Aggiunge in fondo gli errori dal numero `from` in poi, saltando quelli già presenti. */
  add(items: Diagnostic[], from: number): void {
    const fresh = items.slice(Math.max(0, this.items.length - from));
    if (!fresh.length) return;
    const rows = fresh.map((d, k) => this.row(d, this.items.length + k));
    for (const d of fresh) this.counts[d.error ? "errors" : "warnings"]++;
    this.items.push(...fresh);
    this.list.append(...rows);
    this.paintCounts();
  }

  private row(d: Diagnostic, i: number): HTMLElement {
    const row = document.createElement("div");
    row.className = `problem ${d.error ? "error" : "warning"}`;
    row.dataset.i = String(i);
    row.title = d.file ?? d.tool ?? d.project ?? "";
    const icon = span("icon", "");
    icon.innerHTML = d.error ? ICON.error : ICON.warning;
    row.append(icon, span("message", d.message));
    if (d.code) row.append(span("code", d.code));
    row.append(span("place", place(d)));
    if (d.project && d.file) row.append(span("project", d.project));
    return row;
  }

  private paintCounts(): void {
    this.errors.textContent = `Errori ${this.counts.errors}`;
    this.warnings.textContent = `Avvisi ${this.counts.warnings}`;
  }

  private visible(i: number): boolean {
    const error = this.items[i].error;
    return !this.list.classList.contains(error ? "no-error" : "no-warning");
  }

  private select(i: number): void {
    this.list.querySelector(".problem.sel")?.classList.remove("sel");
    this.selected = i;
    const row = i >= 0 ? this.list.children[i] : undefined;
    row?.classList.add("sel");
    row?.scrollIntoView({ block: "nearest" });
  }

  private key(e: KeyboardEvent): void {
    if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    if (e.key === "Enter" && this.selected >= 0) this.on.open(this.items[this.selected], true);
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const step = e.key === "ArrowDown" ? 1 : -1;
      let i = this.selected < 0 && step < 0 ? this.items.length : this.selected;
      do i += step; while (i >= 0 && i < this.items.length && !this.visible(i));
      if (i >= 0 && i < this.items.length) this.select(i);
    } else return;
    e.preventDefault();
  }
}
