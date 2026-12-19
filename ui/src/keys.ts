// Scorciatoie della finestra (REQ-7), prese prima dell'editor e delle caselle di testo.
import { buildKey } from "./build/runner";
import { hidePanel } from "./menu/context";
import { runKey } from "./run/runner";
import { status } from "./statusbar";
import { showSettings } from "./updates/settings";

export interface KeyEvents {
  /** Ctrl+O: finestra «Apri»; con Maiusc i progetti recenti (REQ-16, REQ-180). */
  open: (recents: boolean) => void;
  search: () => void;
  /** Ricerca dei file per nome, se c'è un progetto. */
  names: () => void;
  save: () => void;
  reopen: () => void;
  closeTab: () => void;
  find: (replace: boolean) => void;
  /** Alt+1 e Alt+0: colonna sull'albero o sulla vista Modifiche (REQ-74, REQ-211). */
  column: (changes: boolean) => void;
  /** Alt+9: pannello Git (REQ-260). */
  history: () => void;
  /** Scorciatoie Git; vero se il tasto è stato usato. */
  git: (e: KeyboardEvent) => boolean;
}

export function setupKeys(on: KeyEvents): void {
  window.addEventListener("keydown", (e) => {
    const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;
    const modal = !!document.querySelector("dialog[open]");
    const busy = document.body.inert || !!document.querySelector("dialog.confirm[open]");
    const alt = e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey;
    // L'annulla nativo della pagina può cambiare l'ultimo editor anche quando è nascosto.
    if (ctrl && (e.code === "KeyZ" || e.code === "KeyY") &&
        !(e.target instanceof HTMLElement && (e.target.isContentEditable || e.target.matches("input, textarea")))) {
      e.preventDefault();
      return;
    }
    if (e.key === "F5" || (ctrl && e.code === "KeyR" && e.shiftKey)) {
      e.preventDefault();
      return;
    }
    // REQ-7: Ctrl+F9 e Ctrl+F2; nel pannello Compilazione Ctrl+F cerca nell'output (REQ-329).
    if (buildKey(e, modal || busy) || runKey(e, modal || busy)) {
      hidePanel();
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    // REQ-419: Ctrl+Alt+S apre le impostazioni, come in Rider; AltGr+S resta a chi scrive una lettera con quel tasto.
    if (e.ctrlKey && e.altKey && !e.shiftKey && !e.metaKey && e.code === "KeyS" && !e.getModifierState("AltGraph")) {
      e.preventDefault();
      e.stopPropagation();
      if (!modal && !busy) {
        hidePanel();
        void showSettings(status);
      }
      return;
    }
    if (ctrl && e.code === "KeyO") {
      e.preventDefault();
      e.stopPropagation();
      if (modal || busy) return;
      hidePanel();
      return on.open(e.shiftKey);
    }
    if (busy && ctrl && ["KeyS", "KeyF", "KeyR", "KeyW", "KeyT", "KeyK", "F4"].includes(e.code)) e.preventDefault();
    else if (ctrl && e.shiftKey && e.code === "KeyF") on.search();
    // REQ-156: ricerca dei file per nome.
    else if (ctrl && e.shiftKey && e.code === "KeyN") { if (!modal && !busy) on.names(); }
    else if (ctrl && !e.shiftKey && e.code === "KeyS") on.save();
    else if (ctrl && e.shiftKey && e.code === "KeyT") { if (!modal) on.reopen(); }
    else if (ctrl && !e.shiftKey && (e.key === "F4" || e.code === "KeyW")) { if (!modal) on.closeTab(); }
    else if (ctrl && !e.shiftKey && (e.code === "KeyF" || e.code === "KeyR")) { if (!modal) on.find(e.code === "KeyR"); }
    else if (alt && (e.code === "Digit1" || e.code === "Digit0")) { if (!modal && !busy) on.column(e.code === "Digit0"); }
    else if (alt && e.code === "Digit9") { if (!modal && !busy) on.history(); }
    else if (ctrl && (e.code === "KeyK" || (e.code === "KeyT" && !e.shiftKey))) { if (!modal) on.git(e); }
    else return;
    hidePanel();
    e.preventDefault();
    e.stopPropagation();
  }, true);
}
