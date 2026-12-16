// Finestra di conferma sopra il programma. Esc o «Annulla» non fanno nulla: è la scelta prudente.
import { span } from "../api";

/** Blocca la finestra; la funzione restituita la sblocca e rimette il cursore dov'era. */
export function lock(): () => void {
  const focused = document.activeElement;
  document.body.inert = true;
  return () => {
    document.body.inert = false;
    if (focused instanceof HTMLElement && document.activeElement === document.body) focused.focus({ preventScroll: true });
  };
}

/** Durante il salvataggio non si modifica il testo né si avvia una seconda chiusura. */
export async function closing(action: () => Promise<void>): Promise<void> {
  if (document.body.inert || document.querySelector("dialog.confirm[open]")) return;
  const unlock = lock();
  try {
    await action();
  } finally {
    unlock();
  }
}

export interface Confirm {
  title: string;
  text?: string;
  /** Elenco sotto il titolo; i gruppi hanno un'intestazione. */
  groups?: { name?: string; items: string[] }[];
  ok: string;
  cancel?: string;
}

export function confirm(c: Confirm): Promise<boolean> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm";
  const title = span("title", c.title);
  dialog.append(title);
  if (c.text) dialog.append(span("text", c.text));
  if (c.groups?.length) {
    const list = document.createElement("div");
    list.className = "list";
    for (const g of c.groups) {
      if (g.name) list.append(span("section", g.name));
      for (const i of g.items) list.append(span("item", i));
    }
    dialog.append(list);
  }
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  const button = (text: string, value: string) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.value = value;
    b.onclick = () => dialog.close(value);
    return b;
  };
  const ok = button(c.ok, "ok");
  const cancel = button(c.cancel ?? "Annulla", "");
  ok.className = "primary";
  buttons.append(ok, cancel);
  dialog.append(buttons);
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      resolve(dialog.returnValue === "ok");
      dialog.remove();
    });
    dialog.showModal();
    cancel.focus();
  });
}
