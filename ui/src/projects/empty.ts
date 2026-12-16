// Fantino senza progetto (REQ-36): albero vuoto, comandi del progetto disattivati e al centro i pulsanti per aprirne uno.
import { el } from "../api";

const CONTROLS = ["btn-all", "btn-filter", "btn-locate", "btn-expand", "btn-collapse", "btn-search"];
const controls = () => [...CONTROLS.map((id) => el<HTMLButtonElement>(id)), ...document.querySelectorAll<HTMLButtonElement>("[data-view]")];

export function showEmpty(on: { pickSolution: () => void; pickFolder: () => void }): void {
  for (const b of controls()) b.disabled = true;
  el("welcome-solution").onclick = on.pickSolution;
  el("welcome-folder").onclick = on.pickFolder;
  el("welcome").hidden = false;
}

/** Aperto un progetto, i comandi tornano attivi; chi apre il progetto li regola poi uno per uno. */
export function hideEmpty(): void {
  if (el("welcome").hidden) return;
  for (const b of controls()) b.disabled = false;
  el("welcome").hidden = true;
}
