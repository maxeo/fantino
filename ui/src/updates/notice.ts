// Icona degli aggiornamenti nella riga in alto e riquadro della versione nuova (REQ-422, REQ-423).
import { el, openUrl, span } from "../api";
import { versionName } from "./api";
import { fetchFound, installNow, installs, postpone, skip, state, visible, watch } from "./updates";

let panel: HTMLElement | undefined;

const megabytes = (n: number) => (n / 1048576).toLocaleString("it-IT", { maximumFractionDigits: 1 });

function title(): string {
  const r = state.found!;
  const name = versionName(r.version);
  return state.info?.onClose && state.info.ready === r.version ? `Fantino ${name} si installerà alla chiusura` : `Fantino ${name} disponibile`;
}

/** Data della release, come «19 dicembre 2026». */
function day(iso: string): string {
  const d = new Date(iso);
  return isNaN(d.getTime()) ? "" : d.toLocaleDateString("it-IT", { day: "numeric", month: "long", year: "numeric" });
}

/** Note della release mostrate come l'anteprima Markdown (REQ-122), caricata solo ora; i collegamenti si aprono nel
 * browser. */
function notes(text: string, say: (text: string) => void): HTMLElement {
  const body = document.createElement("div");
  body.className = "md-body notes";
  if (!text.trim()) body.append(span("empty", "Nessuna nota per questa versione."));
  else {
    void Promise.all([import("../markdown/render"), import("../markdown/sanitize"), import("../markdown/preview.css")])
      .then(([{ toHtml }, { sanitize }]) => body.replaceChildren(sanitize(toHtml(text)).fragment))
      .catch(() => body.replaceChildren(span("empty", text)));
  }
  body.addEventListener("click", (e) => {
    const a = (e.target as Element).closest<HTMLElement>("[data-href]");
    const href = a?.dataset.href ?? "";
    if (!a || !/^https?:\/\//i.test(href)) return;
    e.preventDefault();
    void openUrl(href).catch((err) => say(String(err)));
  });
  return body;
}

function close(): void {
  panel?.remove();
  panel = undefined;
  el("btn-update").classList.remove("on");
}

function button(text: string, run: () => void, primary = false, disabled = false): HTMLButtonElement {
  const b = Object.assign(document.createElement("button"), { textContent: text, className: primary ? "primary" : "", disabled });
  b.onclick = run;
  return b;
}

/** Contenuto del riquadro, rifatto a ogni cambiamento senza perdere lo scorrimento delle note. */
function render(say: (text: string) => void): void {
  const r = state.found;
  if (!panel) return;
  if (!r) return close();
  const old = panel.querySelector(".notes");
  const head = document.createElement("div");
  head.className = "head";
  head.append(span("title", title()), span("date", day(r.date)));
  const body = old instanceof HTMLElement && panel.dataset.version === r.version ? old : notes(r.notes, say);
  panel.dataset.version = r.version;
  const parts: HTMLElement[] = [head, body];
  if (state.progress) {
    const [done, total] = state.progress;
    const bar = document.createElement("progress");
    if (total) Object.assign(bar, { max: total, value: done });
    const line = document.createElement("div");
    line.className = "progress";
    line.append(span("", total ? `Scaricamento: ${megabytes(done)} di ${megabytes(total)} MB` : `Scaricamento: ${megabytes(done)} MB`), bar);
    parts.push(line);
  } else if (state.failure) parts.push(span("failure", `Aggiornamento non riuscito: ${state.failure}`));
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  if (installs()) buttons.append(button("Installa e riavvia", () => void installNow(), true, !!state.progress));
  else buttons.append(button("Apri la pagina della release", () => void openUrl(r.page).catch((e) => say(String(e))), true));
  buttons.append(button("Più tardi", () => { close(); postpone(); }), button("Salta questa versione", () => { close(); void skip(); }));
  panel.replaceChildren(...parts, buttons);
}

function open(say: (text: string) => void): void {
  if (panel) return close();
  const at = el("btn-update");
  panel = document.createElement("div");
  panel.className = "update-panel";
  panel.tabIndex = -1;
  const r = at.getBoundingClientRect();
  panel.style.top = `${r.bottom + 4}px`;
  panel.style.right = `${Math.max(8, innerWidth - r.right)}px`;
  document.body.append(panel);
  at.classList.add("on");
  render(say);
  panel.focus();
  // Un download automatico non riuscito si riprova aprendo il riquadro, se Fantino installa da solo.
  if (installs() && state.failure && state.info?.action !== "notify") void fetchFound(false);
}

/** Collega l'icona e il riquadro allo stato degli aggiornamenti. */
export function setupNotice(say: (text: string) => void): void {
  const icon = el<HTMLButtonElement>("btn-update");
  icon.onmousedown = (e) => e.preventDefault();
  icon.onclick = () => open(say);
  watch(() => {
    icon.hidden = !visible();
    if (!icon.hidden) icon.title = title();
    if (icon.hidden) close();
    else render(say);
  });
  document.addEventListener("keydown", (e) => {
    if (panel && e.key === "Escape" && !document.querySelector("dialog[open]")) {
      e.preventDefault();
      close();
    }
  });
  document.addEventListener("mousedown", (e) => {
    if (panel && !panel.contains(e.target as Node) && !icon.contains(e.target as Node)) close();
  });
}
