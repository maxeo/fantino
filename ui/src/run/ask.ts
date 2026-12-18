// Finestra «Valori per <configurazione>» (REQ-351, REQ-352): i valori delle variabili da chiedere a ogni avvio, che
// valgono solo per quell'avvio e non si salvano.
import { span } from "../api";

/** I valori scritti per `names`, o niente con «Annulla» o Esc. Una casella vuota resta vuota e non imposta la variabile. */
export function askValues(config: string, names: string[]): Promise<Record<string, string> | undefined> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm run-ask";
  const form = document.createElement("form");
  form.method = "dialog";
  const fields = names.map((name) => {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "text";
    input.spellcheck = false;
    input.autocomplete = "off";
    input.dataset.name = name;
    label.append(span("", name), input);
    return label;
  });
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  const ok = document.createElement("button");
  ok.className = "primary";
  ok.textContent = "Avvia";
  ok.value = "ok";
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.textContent = "Annulla";
  cancel.onclick = () => dialog.close("");
  buttons.append(ok, cancel);
  // Invio in una casella vale «Avvia»: il modulo si invia con il pulsante principale.
  form.append(...fields, buttons);
  dialog.append(span("title", `Valori per ${config}`), form);
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      const values: Record<string, string> = {};
      for (const input of dialog.querySelectorAll<HTMLInputElement>("input")) values[input.dataset.name!] = input.value;
      resolve(dialog.returnValue === "ok" ? values : undefined);
      dialog.remove();
    });
    dialog.showModal();
    dialog.querySelector<HTMLInputElement>("input")?.focus();
  });
}
