// Finestra «Nome ed email per i commit» (REQ-218): Git non sa con quale nome firmare i commit.
import { span } from "../api";

/** Nome ed email scritti, o `undefined` con «Annulla». */
export function askIdentity(name: string, email: string, label = "Salva e fai il commit"): Promise<{ name: string; email: string } | undefined> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm identity";
  const field = (label: string, value: string) => {
    const box = document.createElement("label");
    const input = document.createElement("input");
    input.value = value;
    input.spellcheck = false;
    input.autocomplete = "off";
    const error = span("error", "");
    box.append(span("label", label), input, error);
    return { box, input, error };
  };
  const n = field("Nome", name);
  const e = field("Email", email);
  const ok = document.createElement("button");
  ok.className = "primary";
  ok.textContent = label;
  ok.value = "ok";
  const cancel = document.createElement("button");
  cancel.textContent = "Annulla";
  cancel.value = "";
  const check = () => {
    n.error.textContent = n.input.value.trim() ? "" : "Scrivi il nome";
    const mail = e.input.value.trim();
    e.error.textContent = !mail ? "Scrivi l'email" : mail.includes("@") ? "" : "Email non valida";
    ok.disabled = !!(n.error.textContent || e.error.textContent);
  };
  n.input.oninput = e.input.oninput = check;
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(ok, cancel);
  dialog.append(
    span("title", "Nome ed email per i commit"),
    span("text", "Git non sa con quale nome firmare i commit. Nome ed email valgono per tutti i repository di questo computer."),
    n.box, e.box, buttons,
  );
  ok.onclick = () => dialog.close("ok");
  cancel.onclick = () => dialog.close("");
  // Invio nelle caselle vale come il pulsante principale, se è attivo.
  dialog.addEventListener("keydown", (k) => {
    if (k.key === "Enter" && k.target instanceof HTMLInputElement) {
      k.preventDefault();
      if (!ok.disabled) dialog.close("ok");
    }
  });
  check();
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(dialog.returnValue === "ok" ? { name: n.input.value.trim(), email: e.input.value.trim() } : undefined);
    });
    dialog.showModal();
    (n.input.value ? e.input : n.input).focus();
  });
}
