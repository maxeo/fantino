// «Unificato» o «Affiancato»: vale per tutti i confronti di tutti i progetti e resta riaprendo Fantino (REQ-228, REQ-232).
import { el } from "../api";

const KEY = "confronto";
const MODES = [
  { split: false, title: "Unificato", icon: '<rect x="1.8" y="2.5" width="12.4" height="11" rx="1"/><path d="M4.2 5.5h7.6M4.2 8h7.6M4.2 10.5h7.6"/>' },
  { split: true, title: "Affiancato", icon: '<rect x="1.8" y="2.5" width="12.4" height="11" rx="1"/><path d="M8 2.5v11M3.6 5.5h2.6M3.6 8h2.6M3.6 10.5h2.6M9.8 5.5h2.6M9.8 8h2.6M9.8 10.5h2.6"/>' },
];

export class DiffMode {
  private box = document.createElement("div");
  split = localStorage.getItem(KEY) === "affiancato";

  constructor(changed: () => void) {
    this.box.className = "modes";
    this.box.id = "diffmodes";
    this.box.hidden = true;
    for (const m of MODES) {
      const b = document.createElement("button");
      b.title = m.title;
      b.setAttribute("aria-label", m.title);
      b.innerHTML = `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2">${m.icon}</svg>`;
      b.onclick = () => {
        if (this.split === m.split) return;
        this.split = m.split;
        localStorage.setItem(KEY, m.split ? "affiancato" : "unificato");
        this.paint();
        changed();
      };
      this.box.append(b);
    }
    this.paint();
    el("content").append(this.box);
  }

  show(shown: boolean): void {
    this.box.hidden = !shown;
  }

  private paint(): void {
    [...this.box.children].forEach((b, i) => b.classList.toggle("on", MODES[i].split === this.split));
  }
}
