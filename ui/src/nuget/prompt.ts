// Finestra «NuGet chiede di accedere» in basso a destra (REQ-461): il messaggio di un gestore delle credenziali, con gli
// indirizzi cliccabili e «Copia codice». Non blocca il programma, come quella di Git (REQ-203), e sparisce quando
// l'operazione va avanti o finisce.
import { el, openUrl, span } from "../api";

const boxes = new Map<string, HTMLElement>();
const URL = /https?:\/\/[^\s"'<>]+[^\s"'<>.,;:)]/g;
/** Il codice da inserire nel browser, dopo la parola «code» o «codice». */
const CODE = /\b(?:code|codice)\s+([A-Za-z0-9][A-Za-z0-9-]{3,})/i;

/** Testo con gli indirizzi cliccabili, aperti nel browser predefinito. */
function linked(text: string, say: (t: string) => void): HTMLElement {
  const out = span("question", "");
  let at = 0;
  for (const m of text.matchAll(URL)) {
    out.append(text.slice(at, m.index));
    const a = document.createElement("a");
    a.href = "#";
    a.textContent = m[0];
    a.onclick = (e) => { e.preventDefault(); void openUrl(m[0]).catch((x) => say(String(x))); };
    out.append(a);
    at = m.index! + m[0].length;
  }
  out.append(text.slice(at));
  return out;
}

/** Mostra o aggiorna la richiesta dell'operazione del progetto `project`; i messaggi successivi si aggiungono. */
export function showPrompt(project: string, name: string, text: string, cancel: () => void, say: (t: string) => void): void {
  const old = boxes.get(project);
  const all = old ? `${old.dataset.text}\n${text}` : text;
  const box = document.createElement("div");
  box.className = "prompt nuget-prompt";
  box.dataset.text = all;
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  const code = CODE.exec(all)?.[1];
  if (code) {
    const copy = document.createElement("button");
    copy.className = "primary";
    copy.textContent = "Copia codice";
    copy.onclick = () => void navigator.clipboard.writeText(code).then(() => say(`Codice ${code} copiato`), (e) => say(String(e)));
    buttons.append(copy);
  }
  const stop = document.createElement("button");
  stop.textContent = "Annulla";
  stop.onclick = cancel;
  buttons.append(stop);
  box.append(span("title", "NuGet chiede di accedere"), span("project", name), linked(all, say), buttons);
  if (old) old.replaceWith(box);
  else el("prompts").append(box);
  boxes.set(project, box);
}

export function hidePrompt(project: string): void {
  boxes.get(project)?.remove();
  boxes.delete(project);
}
