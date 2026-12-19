// Pulsanti della finestra dentro la riga di Fantino, al posto della barra del sistema.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { el } from "./api";
import { lock } from "./dialogs/confirm";

/** Da chiamare se la chiusura chiesta con `closeWindow` non avviene. */
let onDenied: (() => void) | undefined;

/** Chiude la finestra con le stesse conferme del pulsante Chiudi (REQ-31); `denied` se la chiusura non avviene. */
export function closeWindow(denied: () => void): void {
  onDenied = denied;
  void getCurrentWindow().close().catch(() => refused());
}

function refused(): void {
  const denied = onDenied;
  onDenied = undefined;
  denied?.();
}

/** `canClose`: falso per lasciare aperta la finestra. */
export async function setupWindow(canClose: () => Promise<boolean>): Promise<void> {
  const win = getCurrentWindow();
  let closing = false;
  await win.onCloseRequested(async (e) => {
    if (closing || document.body.inert || document.querySelector("dialog.confirm[open]")) {
      refused();
      return e.preventDefault();
    }
    closing = true;
    const unlock = lock();
    // Anche con un errore imprevisto la finestra resta aperta e utilizzabile.
    if (!(await canClose().catch(() => false))) {
      e.preventDefault();
      unlock();
      closing = false;
      refused();
    } else onDenied = undefined;
  });
  el("win-min").onclick = () => void win.minimize();
  el("win-max").onclick = () => void win.toggleMaximize();
  el("win-close").onclick = () => void win.close();
  const update = async () => {
    const max = await win.isMaximized();
    el("win-max").classList.toggle("restore", max);
    el("win-max").title = max ? "Ripristina" : "Ingrandisci";
  };
  await win.onResized(() => void update());
  await update();
}
