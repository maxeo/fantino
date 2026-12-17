// Riquadro di avviso in basso a destra (REQ-193): dice che un'operazione non è riuscita e perché. Ogni progetto ha il
// suo: resta finché non lo si chiude o non parte un'altra operazione, anche cambiando progetto.
import { el, span } from "../api";

export interface Alert {
  title: string;
  text?: string;
  /** Per esempio i file da controllare. */
  items?: string[];
  /** Testo completo restituito da Git, per «Dettagli». */
  details?: string;
  /** Pulsante che chiude il riquadro e fa qualcosa, per esempio «Pull» (REQ-244). */
  action?: { label: string; run: () => void };
}

const alerts = new Map<string, Alert>();
let shown: string | undefined;
let blocked: string | undefined;

export function blockPull(reason?: string): void {
  blocked = reason;
  const button = el("alert").querySelector<HTMLButtonElement>(".primary");
  if (button) {
    button.disabled = !!reason;
    button.title = reason ?? "";
  }
}

export function showAlert(root: string, a: Alert): void {
  alerts.set(root, a);
  if (root === shown) paint();
}

export function clearAlert(root: string): void {
  alerts.delete(root);
  if (root === shown) paint();
}

/** Mostra il riquadro del progetto attivo. */
export function paintAlert(root: string | undefined): void {
  shown = root;
  paint();
}

function paint(): void {
  const box = el("alert");
  const root = shown;
  const a = root ? alerts.get(root) : undefined;
  box.hidden = !a;
  if (!a || !root) return box.replaceChildren();
  const close = document.createElement("button");
  close.className = "x";
  close.textContent = "×";
  close.title = "Chiudi";
  close.onclick = () => clearAlert(root);
  const head = document.createElement("div");
  head.className = "head";
  head.append(span("title", a.title), close);
  box.replaceChildren(head);
  if (a.text) box.append(span("text", a.text));
  if (a.items?.length) {
    const list = document.createElement("div");
    list.className = "items";
    list.append(...a.items.map((i) => span("item", i)));
    box.append(list);
  }
  const buttons = document.createElement("div");
  buttons.className = "actions";
  if (a.action) {
    const act = document.createElement("button");
    act.className = "more primary";
    act.textContent = a.action.label;
    act.onclick = () => {
      clearAlert(root);
      a.action!.run();
    };
    buttons.append(act);
  }
  if (a.details) {
    const more = document.createElement("button");
    more.className = "more";
    more.textContent = "Dettagli";
    more.onclick = () => showDetails(a.title, a.details!);
    buttons.append(more);
  }
  if (buttons.childElementCount) box.append(buttons);
  blockPull(blocked);
}

/** Finestra con il testo di Git, selezionabile e copiabile. */
function showDetails(title: string, text: string): void {
  const dialog = document.createElement("dialog");
  dialog.className = "details";
  const body = document.createElement("textarea");
  body.readOnly = true;
  body.spellcheck = false;
  body.value = text;
  const close = document.createElement("button");
  close.textContent = "Chiudi";
  close.onclick = () => dialog.close();
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(close);
  dialog.append(span("title", title), body, buttons);
  document.body.append(dialog);
  dialog.addEventListener("close", () => dialog.remove());
  dialog.showModal();
  close.focus();
}
