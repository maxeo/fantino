// Pulsante menu all'inizio della riga in alto (REQ-180).
import { el } from "../api";
import { toggleMenu } from "./context";

export interface AppMenuEvents {
  pickSolution: () => void;
  pickFolder: () => void;
  recents: () => void;
  search: () => void;
  /** Falso senza progetto aperto (REQ-36). */
  searchable: () => boolean;
  /** Falso se il progetto attivo non si può chiudere. */
  closable: () => boolean;
  closeProject: () => void;
  exit: () => void;
}

export function setupAppMenu(on: AppMenuEvents): void {
  const button = el("btn-menu");
  button.onclick = () => toggleMenu(button, () => [
    { label: "Apri soluzione...", run: on.pickSolution },
    { label: "Apri cartella...", run: on.pickFolder },
    { label: "Progetti recenti", run: on.recents },
    { label: "Cerca nei file", keys: "Ctrl+Shift+F", separator: true, disabled: !on.searchable(), run: on.search },
    { label: "Chiudi progetto", separator: true, disabled: !on.closable(), run: on.closeProject },
    { label: "Esci", run: on.exit },
  ]);
}
