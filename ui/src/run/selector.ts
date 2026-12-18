// Selettore della configurazione nella barra di esecuzione (REQ-322 - REQ-324): l'elenco del progetto attivo, raggruppato
// come nella finestra delle configurazioni, con la scelta segnata e in fondo «Modifica configurazioni...».
import { span } from "../api";
import { openPanel } from "../menu/context";
import type { Configs, Entry } from "./api";

export interface SelectorEvents {
  configs: () => Configs | undefined;
  /** `launch`: scelta con Invio dall'elenco aperto con Alt+Maiusc+F10, che avvia anche (REQ-324). */
  choose: (name: string, launch: boolean) => void;
  edit: () => void;
}

const ARROW = '<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.3"><path d="m2 3.5 3 3 3-3"/></svg>';
const CHECK = '<svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><path d="m2.5 6.2 2.4 2.4 4.6-5"/></svg>';

export class Selector {
  readonly button = document.createElement("button");
  private label = span("label", "");
  private list = document.createElement("div");
  /** L'elenco è aperto con Alt+Maiusc+F10: Invio avvia. */
  private launching = false;

  constructor(private on: SelectorEvents) {
    this.button.id = "run-config";
    this.button.append(this.label);
    this.button.insertAdjacentHTML("beforeend", ARROW);
    this.button.onmousedown = (e) => e.preventDefault();
    this.button.onclick = () => this.open(false);
    this.list.id = "run-list";
    this.list.popover = "manual";
    this.list.addEventListener("keydown", (e) => this.key(e));
    document.body.append(this.list);
  }

  get isOpen(): boolean {
    return this.list.matches(":popover-open");
  }

  /** Nome della configurazione scelta, o «Nessuna configurazione» (REQ-323). */
  paint(name: string | undefined, title: string): void {
    this.label.textContent = name ?? "Nessuna configurazione";
    this.button.title = title;
  }

  /** `keyboard`: aperto da Alt+Maiusc+F10, con la configurazione scelta già evidenziata (REQ-324). */
  open(keyboard: boolean): void {
    const c = this.on.configs();
    if (this.isOpen) return this.list.hidePopover();
    this.launching = keyboard;
    const section = (title: string, entries: Entry[]) => entries.length ? [span("section", title), ...entries.map((e) => this.item(e, e.name === c?.selected))] : [];
    const edit = document.createElement("button");
    edit.className = "sep";
    edit.textContent = "Modifica configurazioni...";
    edit.onmousedown = (e) => e.preventDefault();
    edit.onclick = () => {
      this.list.hidePopover();
      this.on.edit();
    };
    this.list.replaceChildren(...section("Dai progetti", c?.auto ?? []), ...section("Mie configurazioni", c?.mine ?? []), edit);
    openPanel(this.list, this.button);
    const r = this.button.getBoundingClientRect();
    const w = this.list.getBoundingClientRect().width;
    this.list.style.left = `${Math.max(4, Math.min(r.left, innerWidth - w - 4))}px`;
    this.list.style.top = `${r.bottom + 2}px`;
    if (keyboard) (this.list.querySelector<HTMLButtonElement>("button.on") ?? this.list.querySelector<HTMLButtonElement>("button"))?.focus();
  }

  private item(e: Entry, on: boolean): HTMLButtonElement {
    const b = document.createElement("button");
    b.className = on ? "on" : "";
    b.dataset.name = e.name;
    const check = span("check", "");
    if (on) check.innerHTML = CHECK;
    b.append(check, span("name", e.name));
    if (e.blocked) b.title = e.blocked;
    b.onmousedown = (ev) => ev.preventDefault();
    b.onclick = () => this.pick(e.name, false);
    return b;
  }

  private pick(name: string, launch: boolean): void {
    this.list.hidePopover();
    this.on.choose(name, launch);
  }

  private key(e: KeyboardEvent): void {
    const buttons = [...this.list.querySelectorAll<HTMLButtonElement>("button")];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) buttons[at < 0 ? (step > 0 ? 0 : buttons.length - 1) : (at + step + buttons.length) % buttons.length]?.focus();
    else if (e.key === "Enter" && at >= 0) {
      const name = buttons[at].dataset.name;
      if (name) this.pick(name, this.launching);
      else buttons[at].click();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
}
