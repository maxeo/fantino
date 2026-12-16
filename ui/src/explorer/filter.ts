// Campo «Filtra per nome» sopra l'albero (REQ-62 - REQ-65).
import { el } from "../api";

export interface FilterEvents {
  /** Il campo si apre: si ricorda com'era l'albero. */
  opened: () => void;
  changed: (text: string) => void;
  /** Il campo si chiude: l'albero torna com'era. */
  closed: () => void;
}

export class FilterBox {
  private box = el("filter");
  private input = el<HTMLInputElement>("filter-text");
  private button = el("btn-filter");

  constructor(private on: FilterEvents) {
    this.button.onclick = () => (this.open ? this.close() : this.show());
    el("filter-close").onclick = () => this.close();
    this.input.oninput = () => on.changed(this.input.value);
    this.input.onkeydown = (e) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      this.close();
      el("tree").focus();
    };
  }

  get open(): boolean {
    return !this.box.hidden;
  }

  /** Testo del filtro; vuoto con il campo chiuso. */
  get text(): string {
    return this.open ? this.input.value : "";
  }

  show(): void {
    if (!this.open) {
      this.box.hidden = false;
      this.button.classList.add("on");
      this.on.opened();
    }
    this.input.focus();
  }

  close(): void {
    if (!this.hide()) return;
    this.on.closed();
  }

  /** Chiude senza avvisare, per esempio cambiando progetto; vero se era aperto. */
  hide(): boolean {
    if (!this.open) return false;
    this.box.hidden = true;
    this.input.value = "";
    this.button.classList.remove("on");
    return true;
  }
}
