// Riquadro di avviso in basso a destra (REQ-193): dice che un'operazione non è riuscita e perché. Ogni progetto ha il
// suo: resta finché non lo si chiude o non parte un'altra operazione, anche cambiando progetto. Gli avvisi di Git e dei
// file valgono per la cartella; quelli della compilazione per il percorso con cui è aperto il progetto (`buildAlert`),
// perché due soluzioni nella stessa cartella sono due progetti. Si vede il più recente del progetto attivo.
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

const alerts = new Map<string, { alert: Alert; at: number }>();
let stamp = 0;
let shown: string[] = [];
let blocked: string | undefined;

/** Chiave degli avvisi della compilazione del progetto aperto con il percorso `project`. */
export const buildAlert = (project: string): string => `compilazione ${project}`;

export function blockPull(reason?: string): void {
  blocked = reason;
  const button = el("alert").querySelector<HTMLButtonElement>(".primary");
  if (button) {
    button.disabled = !!reason;
    button.title = reason ?? "";
  }
}

/** `key`: la cartella del progetto, o `buildAlert`. */
export function showAlert(key: string, a: Alert): void {
  alerts.set(key, { alert: a, at: ++stamp });
  if (shown.includes(key)) paint();
}

export function clearAlert(key: string): void {
  alerts.delete(key);
  if (shown.includes(key)) paint();
}

/** Mostra il riquadro del progetto attivo, nella cartella `root` e aperto con il percorso `project`. */
export function paintAlert(root: string | undefined, project: string | undefined): void {
  shown = [root, project && buildAlert(project)].filter((k) => !!k) as string[];
  paint();
}

function paint(): void {
  const box = el("alert");
  const root = shown.filter((k) => alerts.has(k)).sort((x, y) => alerts.get(y)!.at - alerts.get(x)!.at)[0];
  const a = root ? alerts.get(root)!.alert : undefined;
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

/** Finestra con il testo di Git o di `dotnet`, selezionabile e copiabile. */
export function showDetails(title: string, text: string): void {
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
