// Finestra «Git chiede una risposta» in basso a destra (REQ-202 - REQ-204): non blocca il programma, si può tornare
// al file e rispondere dopo. La risposta va a Git e la casella si svuota subito: Fantino non la conserva.
import { listen } from "@tauri-apps/api/event";
import { el, span } from "../api";
import { type Prompt, gitAnswer } from "./api";

const boxes = new Map<number, HTMLElement>();

export async function setupPrompts(): Promise<void> {
  await listen<Prompt>("git-prompt", (e) => show(e.payload));
  // L'operazione è finita o annullata: la domanda non vale più.
  await listen<number>("git-prompt-end", (e) => remove(e.payload));
}

function show(p: Prompt): void {
  const box = document.createElement("div");
  box.className = "prompt";
  const input = document.createElement("input");
  input.type = p.hidden ? "password" : "text";
  input.spellcheck = false;
  input.autocomplete = "off";
  const answer = (value: string | null) => {
    remove(p.id);
    void gitAnswer(p.id, value);
    input.value = "";
  };
  const button = (text: string, run: () => void) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.onclick = run;
    return b;
  };
  const send = button("Invia", () => answer(input.value));
  send.className = "primary";
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(send, button("Annulla", () => answer(null)));
  // Invio su un pulsante vale per quel pulsante; altrove vale «Invia».
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") answer(null);
    else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) answer(input.value);
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
  box.append(span("title", "Git chiede una risposta"), span("project", p.project), span("question", p.text), input, buttons);
  el("prompts").append(box);
  boxes.set(p.id, box);
  input.focus();
}

function remove(id: number): void {
  boxes.get(id)?.remove();
  boxes.delete(id);
}
