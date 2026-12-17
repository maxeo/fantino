// Barra di stato: messaggi e percorso del file mostrato.
import { el, span } from "./api";

/** `run`: il messaggio si può cliccare, finché non ne arriva un altro. */
export function status(text: string, run?: () => void): void {
  const at = el("status");
  at.textContent = text;
  at.classList.toggle("link", !!run);
  at.onclick = run ?? null;
}

/** Percorso a pezzi: nome del progetto, cartelle e file. */
export function showPath(parts: string[]): void {
  el("file").replaceChildren(...parts.map((p) => span("", p)));
}
