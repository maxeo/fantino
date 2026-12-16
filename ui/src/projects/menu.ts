import { invoke } from "@tauri-apps/api/core";
import { type Recent, el, recents, span } from "../api";

const COLORS = ["#c4633f", "#3d7a57", "#2f7f8f", "#7a8a35", "#8a4fa0", "#a3802a", "#3f63b5", "#a8476a"];

/** Iniziali del progetto su un colore che resta sempre lo stesso. */
export function avatar(name: string): HTMLElement {
  const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const a = span("avatar", words.slice(0, 2).map((w) => w[0].toUpperCase()).join(""));
  a.style.background = COLORS[[...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % COLORS.length];
  return a;
}

/** Menu in alto a sinistra per passare da un progetto all'altro nella stessa finestra. */
export class ProjectMenu {
  private menu = el("projects");

  constructor(private current: () => string, private open: (path: string) => void) {
    el("btn-project").onclick = () => void this.show();
  }

  private async show(): Promise<void> {
    const list = await recents();
    const item = (p: Recent) => {
      const b = document.createElement("button");
      const text = document.createElement("div");
      text.append(span("name", p.name), span("dir", p.path));
      b.append(avatar(p.name), text);
      b.onclick = () => { this.menu.hidePopover(); this.open(p.path); };
      return b;
    };
    const pick = (text: string, command: string) => {
      const b = document.createElement("button");
      b.textContent = text;
      b.onclick = async () => {
        this.menu.hidePopover();
        const path = await invoke<string | null>(command);
        if (path) this.open(path);
      };
      return b;
    };
    const now = list.filter((p) => p.path === this.current());
    const others = list.filter((p) => p.path !== this.current());
    this.menu.replaceChildren(pick("Apri soluzione...", "pick_solution"), pick("Apri cartella...", "pick_folder"), span("section", "Progetto aperto"), ...now.map(item), ...(others.length ? [span("section", "Recenti")] : []), ...others.map(item));
    this.menu.style.left = `${Math.min(el("btn-project").offsetLeft, innerWidth - 460)}px`;
    this.menu.showPopover();
  }
}
