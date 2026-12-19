// Finestra «Impostazioni» (REQ-419): a sinistra le sezioni, a destra le scelte. Per ora c'è solo «Aggiornamenti»
// (REQ-420). Ogni scelta vale subito e resta; Esc o «Chiudi» chiudono.
import { span } from "../api";
import { type Action, type Frequency, type Info, type UpdateChannel, saveUpdates, versionName } from "./api";
import { checkNow, refresh, state, watch } from "./updates";

const FREQUENCIES: [Frequency, string][] = [["daily", "Ogni 24 ore"], ["startup", "A ogni avvio"], ["weekly", "Ogni settimana"], ["manual", "Solo a mano"]];
const CHANNELS: [UpdateChannel, string][] = [["stable", "Stabile"], ["alpha", "Alpha"]];
const ACTIONS: [Action, string][] = [
  ["notify", "Avvisa e chiedi"],
  ["download", "Scarica e chiedi prima di installare"],
  ["installonclose", "Scarica e installa alla chiusura di Fantino"],
];

/** «19/12/2026 10:32», o «mai». */
const when = (seconds: number | null) =>
  seconds ? new Date(seconds * 1000).toLocaleString("it-IT", { dateStyle: "short", timeStyle: "short" }) : "mai";

function select<T extends string>(options: [T, string][], value: T, changed: (v: T) => void): HTMLSelectElement {
  const s = document.createElement("select");
  s.append(...options.map(([v, text]) => Object.assign(document.createElement("option"), { value: v, textContent: text })));
  s.value = value;
  s.onchange = () => changed(s.value as T);
  return s;
}

function row(label: string, control: HTMLElement): HTMLLabelElement {
  const l = document.createElement("label");
  l.append(span("caption", label), control);
  return l;
}

/** Apre la finestra; una seconda richiesta con la finestra aperta non fa nulla. */
export async function showSettings(say: (text: string) => void): Promise<void> {
  if (document.querySelector("dialog.settings") || document.querySelector("dialog[open]")) return;
  const dialog = document.createElement("dialog");
  dialog.className = "settings";
  dialog.innerHTML = `<div class="head">Impostazioni</div><div class="body"><div class="side" role="listbox">
    <div class="item sel" role="option" aria-selected="true">Aggiornamenti</div></div><div class="fields"></div></div>
    <div class="buttons"><button class="primary close">Chiudi</button></div>`;
  const fields = dialog.querySelector<HTMLElement>(".fields")!;
  const close = dialog.querySelector<HTMLButtonElement>("button.close")!;
  close.onclick = () => dialog.close();
  /** Esito di «Cerca ora», che resta mentre la sezione si ridisegna. */
  let outcome = "";
  let searching = false;
  const save = (info: Info, change: Partial<Pick<Info, "frequency" | "channel" | "action">>) => {
    const next = { ...info, ...change };
    void saveUpdates(next.frequency, next.channel, next.action).then(() => refresh(), (e) => { say(String(e)); void refresh(); });
  };
  const draw = () => {
    const info = state.info;
    if (!info) return fields.replaceChildren(span("note", "Impostazioni non disponibili"));
    const search = Object.assign(document.createElement("button"), { textContent: "Cerca ora", disabled: searching });
    search.onclick = async () => {
      searching = true;
      outcome = "Controllo in corso...";
      draw();
      outcome = await checkNow();
      searching = false;
      draw();
    };
    const checked = document.createElement("div");
    checked.className = "row";
    checked.append(span("value", when(info.lastCheck)), search, span("outcome", outcome));
    const action = select(ACTIONS, info.action, (v) => save(info, { action: v }));
    const parts: HTMLElement[] = [
      span("section", "Aggiornamenti"),
      row("Versione installata", span("value", versionName(info.version))),
      row("Ultimo controllo", checked),
      row("Controlla gli aggiornamenti", select(FREQUENCIES, info.frequency, (v) => save(info, { frequency: v }))),
      row("Canale", select(CHANNELS, info.channel, (v) => save(info, { channel: v }))),
      row("Quando c'è una versione nuova", action),
    ];
    // REQ-423: la versione portatile e i pacchetti di Linux non si installano da Fantino.
    if (info.kind !== "installer") {
      action.disabled = true;
      parts.push(span("note", "Questa versione di Fantino non si aggiorna da sola: quando c'è una versione nuova Fantino lo dice e apre la pagina della release."));
    } else if (info.onClose && info.ready) parts.push(span("note", `Fantino ${versionName(info.ready)} si installerà alla chiusura.`));
    const focused = document.activeElement instanceof HTMLElement && fields.contains(document.activeElement) ? [...fields.querySelectorAll("button, select")].indexOf(document.activeElement) : -1;
    fields.replaceChildren(...parts);
    if (focused >= 0) fields.querySelectorAll<HTMLElement>("button, select")[focused]?.focus();
  };
  const stop = watch(draw);
  dialog.addEventListener("close", () => { stop(); dialog.remove(); });
  document.body.append(dialog);
  draw();
  dialog.showModal();
  fields.querySelector<HTMLElement>("select")?.focus();
  await refresh();
}
