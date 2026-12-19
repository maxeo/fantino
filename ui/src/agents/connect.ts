// «File > Collega un agente...» (REQ-386): cosa possono fare gli agenti, il comando per collegarli e la configurazione MCP.
import { invoke } from "@tauri-apps/api/core";
import { span } from "../api";

/** Riga con il testo da copiare e il suo pulsante «Copia». */
function copyable(label: string, text: string, say: (text: string) => void): HTMLElement {
  const box = document.createElement("div");
  box.className = "copyable";
  const code = Object.assign(document.createElement("pre"), { textContent: text });
  const copy = Object.assign(document.createElement("button"), { textContent: "Copia" });
  copy.onclick = () => void navigator.clipboard.writeText(text).then(() => say(`${label}: copiato`), () => say("Impossibile copiare negli appunti"));
  box.append(span("section", label), code, copy);
  return box;
}

export async function showConnect(say: (text: string) => void): Promise<void> {
  if (document.querySelector("dialog.connect")) return;
  const exe = await invoke<string>("agent_exe").catch(() => "fantino");
  const command = `${/\s/.test(exe) ? `"${exe}"` : exe} mcp`;
  const config = JSON.stringify({ mcpServers: { fantino: { command: exe, args: ["mcp"] } } }, null, 2);
  const dialog = document.createElement("dialog");
  dialog.className = "confirm connect";
  const close = Object.assign(document.createElement("button"), { textContent: "Chiudi", className: "primary" });
  close.onclick = () => dialog.close();
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(close);
  dialog.append(
    span("title", "Collega un agente"),
    span("text", "Gli agenti possono mostrare, cercare, leggere, compilare e avviare. Non modificano file e non fanno commit."),
    copyable("Comando da dare all'agente", command, say),
    copyable("Configurazione MCP", config, say),
    buttons,
  );
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  close.focus();
}
