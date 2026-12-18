// Menu «Aiuto» e finestra «Informazioni su Fantino» (REQ-690): versione, sistema e collegamenti al progetto.
import { invoke } from "@tauri-apps/api/core";
import { openUrl, span } from "../api";
import type { MenuItem } from "./context";

const SITE = "https://github.com/maxeo/fantino";

interface About { version: string; commit: string | null; system: string; webview: string | null }

/** Apre un sito; se non si riesce lo dice `say`. */
const visit = (url: string, say: (text: string) => void) => () => void openUrl(url).catch((e) => say(String(e)));

export function helpItems(say: (text: string) => void): MenuItem[] {
  return [
    { label: "Guida", run: visit(`${SITE}/blob/main/docs/ux/guida.md`, say) },
    { label: "Novità delle versioni", run: visit(`${SITE}/releases`, say) },
    { label: "Segnala un problema", run: visit(`${SITE}/issues/new`, say) },
    { label: "Informazioni su Fantino", separator: true, run: () => void showAbout(say) },
  ];
}

export async function showAbout(say: (text: string) => void): Promise<void> {
  const a = await invoke<About>("about").catch((e) => { say(String(e)); return undefined; });
  if (!a) return;
  const dialog = document.createElement("dialog");
  dialog.className = "confirm about";
  const rows: [string, string | HTMLElement][] = [
    ["Versione", a.version],
    ["Commit", a.commit ? link(a.commit.slice(0, 8), `${SITE}/commit/${a.commit}`, say) : "compilato in locale"],
    ["Sistema", a.system],
  ];
  if (a.webview) rows.push(["WebView", a.webview]);
  rows.push(["Licenza", "MIT"], ["Progetto", link("github.com/maxeo/fantino", SITE, say)]);
  const table = document.createElement("dl");
  for (const [label, value] of rows) {
    const dd = document.createElement("dd");
    dd.append(value);
    table.append(Object.assign(document.createElement("dt"), { textContent: label }), dd);
  }
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  const copy = Object.assign(document.createElement("button"), { textContent: "Copia informazioni" });
  // Da incollare in una segnalazione.
  const text = rows.map(([l, v]) => `${l}: ${typeof v === "string" ? v : l === "Commit" ? a.commit : SITE}`).join("\n");
  copy.onclick = () => void navigator.clipboard.writeText(`Fantino\n${text}`).then(() => say("Informazioni copiate"), () => say("Impossibile copiare negli appunti"));
  const close = Object.assign(document.createElement("button"), { textContent: "Chiudi", className: "primary" });
  close.onclick = () => dialog.close();
  buttons.append(copy, close);
  dialog.append(span("title", "Fantino"), span("text", "IDE leggero per il lavoro quotidiano sul codice"), table, buttons);
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  close.focus();
}

function link(text: string, url: string, say: (text: string) => void): HTMLElement {
  const a = Object.assign(document.createElement("a"), { textContent: text, href: url, title: url });
  a.onclick = (e) => {
    e.preventDefault();
    visit(url, say)();
  };
  return a;
}
