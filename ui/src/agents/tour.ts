// Percorso a tappe (REQ-394 - REQ-398): barra sotto le schede dei file, tappa corrente, Avanti e Indietro.
import { type Recent, el, filesExist, span } from "../api";
import { type MenuItem, openMenu } from "../menu/context";
import { mark } from "./mark";

export interface Step { file: string; riga: number; fine: number; nota: string }
export interface Planned { titolo: string; progetto: Recent; tappe: Step[] }
interface Tour extends Planned { at: number; missing: boolean }

export interface TourHost {
  /** Progetto attivo, se esiste ancora. */
  project: () => Recent | undefined;
  /** Apre il file del progetto attivo alla riga e dice se è quello mostrato. */
  open: (path: string, line: number) => Promise<boolean>;
  status: (text: string) => void;
}

/** Percorso di ogni progetto, per percorso del progetto: restano cambiando progetto, si dimenticano chiudendolo. */
const tours = new Map<string, Tour>();
let host: TourHost;
const bar = document.createElement("div");

/** Percorso del progetto attivo. */
const current = (): Tour | undefined => { const p = host.project(); return p && tours.get(p.path); };

export function setupTour(h: TourHost): void {
  host = h;
  bar.id = "tour";
  bar.hidden = true;
  el("filetabs").after(bar);
  // REQ-395, REQ-398: Ctrl+Alt+freccia su e giù solo se il progetto attivo ha un percorso.
  window.addEventListener("keydown", (e) => {
    if (!e.ctrlKey || !e.altKey || e.shiftKey || e.metaKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    const t = current();
    if (!t || document.body.inert || document.querySelector("dialog[open]")) return;
    e.preventDefault();
    e.stopPropagation();
    void go(t, t.at + (e.key === "ArrowDown" ? 1 : -1));
  }, true);
}

/** Un nuovo percorso nel progetto sostituisce il precedente e parte dalla prima tappa (REQ-395, REQ-398). */
export async function startTour(p: Planned): Promise<void> {
  const t: Tour = { ...p, at: 0, missing: false };
  tours.set(p.progetto.path, t);
  await go(t, 0, true);
}

/** Stato del percorso del progetto attivo, per `stato` (REQ-392). */
export function tourState(): { titolo: string; tappa: number; tappe: number } | undefined {
  const t = current();
  return t && { titolo: t.titolo, tappa: t.at + 1, tappe: t.tappe.length };
}

/** Il progetto si chiude: il percorso si dimentica. */
export function forgetTour(path: string): void {
  tours.delete(path);
  paintTour();
}

async function go(t: Tour, at: number, first = false): Promise<void> {
  if (at < 0 || at >= t.tappe.length || (!first && at === t.at)) return;
  t.at = at;
  const s = t.tappe[at];
  const root = t.progetto.root;
  t.missing = !(await filesExist(root, [s.file]).catch(() => [false]))[0];
  paintTour();
  if (t.missing || current() !== t) return;
  // REQ-396: la tappa si apre come con `apri`, con le sue righe evidenziate senza la nota.
  if (await host.open(s.file, s.riga)) mark({ root, path: s.file, from: s.riga, to: s.fine });
  host.status(`Percorso: tappa ${at + 1} di ${t.tappe.length}`);
}

function button(text: string, title: string, run: () => void, disabled = false): HTMLButtonElement {
  const b = Object.assign(document.createElement("button"), { textContent: text, title, disabled });
  b.onmousedown = (e) => e.preventDefault();
  b.onclick = run;
  return b;
}

/** Disegna la barra del progetto attivo, o la nasconde se non ha un percorso. */
export function paintTour(): void {
  const t = current();
  bar.hidden = !t;
  if (!t) return bar.replaceChildren();
  const s = t.tappe[t.at];
  const head = document.createElement("div");
  head.className = "head";
  const list: HTMLButtonElement = button("Elenco", "Elenco delle tappe", () => openMenu(bar, list, items(t), () => {}, true));
  head.append(
    span("title", `Percorso: ${t.titolo}`), span("count", `Tappa ${t.at + 1} di ${t.tappe.length}`),
    button("Indietro", "Indietro (Ctrl+Alt+freccia su)", () => void go(t, t.at - 1), t.at === 0),
    button("Avanti", "Avanti (Ctrl+Alt+freccia giù)", () => void go(t, t.at + 1), t.at === t.tappe.length - 1),
    list, button("×", "Chiudi il percorso", () => { tours.delete(t.progetto.path); paintTour(); }),
  );
  head.lastElementChild!.className = "close";
  const note = document.createElement("div");
  note.className = "note";
  if (t.missing) note.append(span("missing", `File non trovato: ${s.file}`));
  note.append(document.createTextNode(s.nota));
  bar.replaceChildren(head, note);
}

/** REQ-396: numero, file e riga e la prima riga della nota; la tappa corrente è segnata. */
function items(t: Tour): MenuItem[] {
  return t.tappe.map((s, i) => ({
    label: `${i + 1}. ${s.file}:${s.riga}${s.nota ? ` - ${s.nota.split("\n")[0]}` : ""}`,
    keys: i === t.at ? "tappa corrente" : undefined,
    run: () => void go(t, i),
  }));
}
