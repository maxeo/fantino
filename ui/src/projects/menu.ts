import { invoke } from "@tauri-apps/api/core";
import { type Recent, el, recents, span } from "../api";
import { hidePanel, openPanel } from "../menu/context";

const COLORS = ["#c4633f", "#3d7a57", "#2f7f8f", "#7a8a35", "#8a4fa0", "#a3802a", "#3f63b5", "#a8476a"];

/** Iniziali del progetto su un colore che resta sempre lo stesso. */
export function avatar(name: string): HTMLElement {
  const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const a = span("avatar", words.slice(0, 2).map((w) => w[0].toUpperCase()).join(""));
  a.style.background = COLORS[[...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORS.length];
  return a;
}

/** Menu dei progetti per passare da un progetto all'altro nella stessa finestra, con la ricerca nei recenti. */
export class ProjectMenu {
  private menu = el("projects");
  private find = document.createElement("input");
  private body = document.createElement("div");
  private list: Recent[] = [];
  /** Voci dei progetti mostrate e quella scelta con le frecce. */
  private items: HTMLButtonElement[] = [];
  private at = 0;
  private request = 0;

  constructor(private current: () => string, private open: (path: string) => void) {
    const button = el("btn-project");
    button.onclick = () => void this.show(button, button);
    this.find.className = "find";
    this.find.placeholder = "Cerca nei progetti recenti";
    this.find.spellcheck = false;
    this.find.oninput = () => this.draw();
    this.find.onkeydown = (e) => {
      if (e.key === "ArrowDown") this.choose(this.at + 1);
      else if (e.key === "ArrowUp") this.choose(this.at - 1);
      else if (e.key === "Enter") this.items[this.at]?.click();
      else return;
      e.preventDefault();
    };
  }

  /** «Apri soluzione...» e «Apri cartella...»: finestra di scelta del sistema. */
  async pick(command: "pick_solution" | "pick_folder"): Promise<void> {
    const path = await invoke<string | null>(command);
    if (path) this.open(path);
  }

  /** Apre l'elenco sotto `anchor`, con la casella di ricerca vuota e già attiva; dalla barra di menu senza le due voci «Apri». */
  async show(anchor: HTMLElement, area: HTMLElement, onClose?: () => void): Promise<void> {
    const pick = (text: string, command: "pick_solution" | "pick_folder") => {
      const b = document.createElement("button");
      b.textContent = text;
      b.onclick = () => {
        hidePanel();
        void this.pick(command);
      };
      return b;
    };
    this.find.value = "";
    const picks = onClose ? [] : [pick("Apri soluzione...", "pick_solution"), pick("Apri cartella...", "pick_folder")];
    this.menu.replaceChildren(this.find, ...picks, this.body);
    this.draw();
    this.menu.style.left = `${Math.max(8, Math.min(anchor.getBoundingClientRect().left, innerWidth - 460))}px`;
    openPanel(this.menu, area, onClose);
    this.find.focus();
    const request = ++this.request;
    const list = await recents();
    if (request !== this.request) return;
    const selected = this.items[this.at]?.dataset.path;
    this.list = list;
    this.draw(selected);
  }

  /** Restano i progetti che contengono tutte le parole scritte, nel nome o nel percorso. */
  private draw(selected?: string): void {
    const words = this.find.value.toLowerCase().split(/\s+/).filter(Boolean);
    const shown = this.list.filter((p) => words.every((w) => `${p.name}\n${p.path}`.toLowerCase().includes(w)));
    const item = (p: Recent) => {
      const b = document.createElement("button");
      b.className = "project";
      b.dataset.path = p.path;
      const text = document.createElement("div");
      text.append(span("name", p.name), span("dir", p.path));
      b.append(avatar(p.name), text);
      b.onclick = () => { hidePanel(); this.open(p.path); };
      return b;
    };
    const now = shown.filter((p) => p.path === this.current()).map(item);
    const others = shown.filter((p) => p.path !== this.current()).map(item);
    this.items = [...now, ...others];
    this.body.replaceChildren(
      ...(now.length || !words.length ? [span("section", "Progetto aperto"), ...now] : []),
      ...(others.length ? [span("section", "Recenti"), ...others] : []),
      ...(shown.length || !words.length ? [] : [span("empty", "Nessun progetto trovato")]),
    );
    this.choose(this.items.findIndex((b) => b.dataset.path === selected));
  }

  private choose(i: number): void {
    if (!this.items.length) return;
    this.at = Math.max(0, Math.min(i, this.items.length - 1));
    this.items.forEach((b, j) => b.classList.toggle("sel", j === this.at));
    this.items[this.at].scrollIntoView({ block: "nearest" });
  }
}
