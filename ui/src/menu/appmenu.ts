// Pulsante menu all'inizio della riga in alto (REQ-180): la riga diventa una barra di menu, come in Rider, e torna
// com'era quando il menu si chiude.
import { redo, redoDepth, undo, undoDepth } from "@codemirror/commands";
import { el } from "../api";
import { blameItem } from "../blame/blame";
import { buildViewItem } from "../build/runner";
import type { Files } from "../files/session";
import { nugetViewItem } from "../nuget/panel";
import type { Tabs } from "../projects/tabs";
import { runMenu, runViewItem } from "../run/runner";
import { status } from "../statusbar";
import { showConnect } from "../agents/connect";
import { setupNotice } from "../updates/notice";
import { showSettings } from "../updates/settings";
import { checkNow, setupUpdates } from "../updates/updates";
import { helpItems } from "./about";
import { clipboardItems } from "./clipboard";
import { type MenuItem, openMenu } from "./context";

export interface AppMenuEvents {
  files: Files;
  tabs: Tabs;
  /** Finestra «Apri». */
  pick: () => void;
  /** Elenco dei progetti recenti sotto la voce `at` della barra. */
  recents: (at: HTMLElement, bar: HTMLElement, onClose: () => void) => void;
  /** Falso senza progetto aperto (REQ-36) o se il progetto non esiste più (REQ-30). */
  usable: () => boolean;
  search: () => void;
  names: () => void;
  find: (replace: boolean) => void;
  tree: () => void;
  changes: () => void;
  history: () => void;
  navigate: () => MenuItem[];
  /** Voci del menu «Git» (REQ-302). */
  git: () => MenuItem[];
  exit: () => void;
}

/** Restituisce l'azione di Ctrl+Shift+O, che apre la barra su «Progetti recenti». */
export function setupAppMenu(on: AppMenuEvents): () => void {
  const { files, tabs } = on;
  const menus: [string, (() => MenuItem[])?][] = [
    ["File", () => [
      { label: "Apri...", keys: "Ctrl+O", run: on.pick },
      { label: "Chiudi scheda", keys: "Ctrl+W", separator: true, disabled: !files.active, run: () => void files.closeActive() },
      { label: "Riapri scheda chiusa", keys: "Ctrl+Shift+T", disabled: !on.usable() || !files.reopenable, run: () => void files.reopen() },
      { label: "Collega un agente...", separator: true, run: () => void showConnect(status) },
      // REQ-419: impostazioni e aggiornamenti.
      { label: "Impostazioni...", keys: "Ctrl+Alt+S", separator: true, run: () => void showSettings(status) },
      { label: "Cerca aggiornamenti", run: () => { status("Controllo degli aggiornamenti..."); void checkNow().then((s) => status(s)); } },
      { label: "Chiudi progetto", separator: true, disabled: !tabs.closable, run: () => void tabs.closeActive() },
      { label: "Esci", run: on.exit },
    ]],
    ["Modifica", () => {
      const view = files.view;
      const step = (label: string, keys: string, depth: typeof undoDepth, run: typeof undo): MenuItem =>
        ({ label, keys, disabled: !view || view.state.readOnly || !depth(view.state), run: () => { run(view!); view!.focus(); } });
      const [cut, ...others] = clipboardItems(view);
      return [step("Annulla", "Ctrl+Z", undoDepth, undo), step("Ripeti", "Ctrl+Shift+Z", redoDepth, redo), { ...cut, separator: true }, ...others];
    }],
    ["Cerca", () => [
      { label: "Cerca nei file", keys: "Ctrl+Shift+F", disabled: !on.usable(), run: on.search },
      { label: "Cerca un file per nome", keys: "Ctrl+Shift+N", disabled: !on.usable(), run: on.names },
      { label: "Cerca nel file aperto", keys: "Ctrl+F", separator: true, disabled: !files.active, run: () => on.find(false) },
      { label: "Sostituisci nel file aperto", keys: "Ctrl+R", disabled: !files.active, run: () => on.find(true) },
    ]],
    ["Visualizza", () => [
      { label: "Albero dei file", keys: "Alt+1", disabled: !on.usable(), run: on.tree },
      { label: "Modifiche", keys: "Alt+0", disabled: !on.usable(), run: on.changes },
      { label: "Git", keys: "Alt+9", disabled: !on.usable(), run: on.history },
      buildViewItem(on.usable()),
      runViewItem(on.usable()),
      nugetViewItem(on.usable()),
      { separator: true, ...(blameItem() ?? { label: "Mostra blame", disabled: true, run: () => {} }) },
    ]],
    ["Vai", on.navigate],
    ["Git", on.git],
    ["Esegui", runMenu],
    // Non ha voci: apre subito l'elenco con la ricerca.
    ["Progetti recenti"],
    ["Aiuto", () => helpItems(status)],
  ];
  // L'icona degli aggiornamenti sta nella stessa riga in alto (REQ-422); il primo controllo parte da solo (REQ-421).
  setupNotice(status);
  setupUpdates();
  const button = el("btn-menu");
  const bar = el("menubar");
  const header = bar.parentElement!;
  let open = -1;
  const focusItem = (step: number) => {
    const items = [...document.querySelectorAll<HTMLButtonElement>("#menu button:enabled")];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    items[at < 0 ? (step > 0 ? 0 : items.length - 1) : (at + step + items.length) % items.length]?.focus();
  };
  const closed = () => {
    open = -1;
    header.classList.remove("menus");
  };
  const show = (i: number) => {
    if (i === open) return;
    open = i;
    header.classList.add("menus");
    names.forEach((b, k) => b.classList.toggle("on", k === i));
    const items = menus[i][1];
    if (items) openMenu(bar, names[i], items(), closed);
    else on.recents(names[i], bar, closed);
  };
  const names = menus.map(([name], i) => {
    const b = document.createElement("button");
    b.textContent = name;
    b.tabIndex = -1;
    if (!menus[i][1]) b.title = "Ctrl+Shift+O";
    // Passando da un menu all'altro basta il mouse.
    b.onpointerenter = () => { if (open >= 0) show(i); };
    b.onclick = () => show(i);
    b.onmousedown = (e) => e.preventDefault();
    return b;
  });
  bar.append(...names);
  // Il clic non toglie lo stato attivo al testo su cui si lavora.
  button.onmousedown = (e) => e.preventDefault();
  button.onclick = () => {
    const keyboard = button.matches(":focus-visible");
    show(0);
    if (keyboard) focusItem(1);
  };
  document.addEventListener("keydown", (e) => {
    const side = ["ArrowLeft", "ArrowRight"].indexOf(e.key), step = ["ArrowUp", "ArrowDown"].indexOf(e.key);
    if (open < 0 || (side < 0 && step < 0)) return;
    // Nella ricerca dei recenti su e giù scelgono il progetto, e con del testo scritto i lati muovono il cursore.
    if (!menus[open][1] && (step >= 0 || (e.target as HTMLInputElement).value)) return;
    e.preventDefault();
    e.stopPropagation();
    if (side >= 0) show((open + (side ? 1 : -1) + menus.length) % menus.length);
    if (menus[open][1]) focusItem(step === 0 ? -1 : 1);
  }, true);
  return () => show(menus.findIndex((m) => !m[1]));
}
