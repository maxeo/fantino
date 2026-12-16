// Pulsanti della finestra dentro la riga di Fantino, al posto della barra del sistema.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { el } from "./api";
import { lock } from "./dialogs/confirm";

/** `canClose`: falso per lasciare aperta la finestra. */
export async function setupWindow(canClose: () => Promise<boolean>): Promise<void> {
  const win = getCurrentWindow();
  let closing = false;
  await win.onCloseRequested(async (e) => {
    if (closing || document.body.inert || document.querySelector("dialog.confirm[open]")) return e.preventDefault();
    closing = true;
    const unlock = lock();
    // Anche con un errore imprevisto la finestra resta aperta e utilizzabile.
    if (!(await canClose().catch(() => false))) {
      e.preventDefault();
      unlock();
      closing = false;
    }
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
