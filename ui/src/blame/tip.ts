// Riquadro sopra un'annotazione del blame: codice breve, autore, data e ora e messaggio completo del commit (REQ-131).
import type { Commit } from "../api";
import { dayTime } from "./column";

let tip: HTMLElement | undefined;
let shown: Commit | null | undefined;

export function showTip(c: Commit | null, e: MouseEvent): void {
  if (!tip) {
    tip = document.createElement("div");
    tip.id = "blametip";
    document.body.append(tip);
  }
  if (shown !== c || tip.hidden) {
    shown = c;
    const line = (className: string, text: string) => {
      const d = document.createElement("div");
      d.className = className;
      d.textContent = text;
      return d;
    };
    tip.replaceChildren(...(c
      ? [line("head", `${c.hash.slice(0, 8)}  ${c.author}`), line("when", dayTime(c)), line("message", c.message)]
      : [line("when", "Modifica non ancora committata")]));
  }
  tip.hidden = false;
  const r = tip.getBoundingClientRect();
  tip.style.left = `${Math.min(e.clientX + 14, innerWidth - r.width - 8)}px`;
  tip.style.top = `${e.clientY + 18 + r.height > innerHeight ? Math.max(4, e.clientY - r.height - 8) : e.clientY + 18}px`;
}

export function hideTip(): void {
  if (tip) tip.hidden = true;
  shown = undefined;
}
