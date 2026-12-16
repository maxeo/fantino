// Barra in cima al contenuto della scheda quando il testo non si è potuto salvare.
import type { FileTab } from "./tab";

export interface NoticeActions {
  retry: () => void;
  reload: () => void;
  mine: () => void;
  recreate: () => void;
}

export function drawNotice(host: HTMLElement, tab: FileTab | undefined, dirty: boolean, on: NoticeActions): void {
  const p = tab?.problem;
  if (!p || !dirty) {
    host.hidden = true;
    host.replaceChildren();
    return;
  }
  const button = (text: string, run: () => void) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.onclick = run;
    return b;
  };
  const text = document.createElement("span");
  host.className = p.kind === "failed" ? "error" : "warning";
  if (p.kind === "failed") {
    text.textContent = `Salvataggio non riuscito: ${p.reason}`;
    host.replaceChildren(text, button("Riprova", on.retry));
  } else if (p.kind === "changed") {
    text.textContent = "Il file è cambiato su disco";
    host.replaceChildren(text, button("Ricarica dal disco", on.reload), button("Salva il mio testo", on.mine));
  } else {
    text.textContent = "Il file è stato eliminato dal disco";
    host.replaceChildren(text, button("Ricrea il file", on.recreate));
  }
  if (tab?.missing) host.replaceChildren(text);
  host.hidden = false;
}
