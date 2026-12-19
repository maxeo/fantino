import { span } from "../api";
import type { TextPosition } from "../editor/setup";
import { fileName } from "../files/tab";
import { openPanel } from "../menu/context";
import type { RowSet } from "./rows";

/** Esito di Ctrl+clic e Ctrl+B dal motore (`Lookup`). */
export type Lookup =
  | { type: "found"; name: string; certain: boolean; reason: string | null; targets: Target[] }
  | { type: "declaration"; name: string }
  | { type: "none"; message: string };

export interface Target extends TextPosition {
  path: string;
  text: string;
  mark: [number, number] | null;
  kind: string;
  certain: boolean;
  reason: string | null;
  project: string;
  container: string;
}

const kinds: Record<string, [string, string]> = {
  class: ["C", "Classe"], struct: ["S", "Struct"], interface: ["I", "Interfaccia"], enum: ["E", "Enum"],
  record: ["R", "Record"], delegate: ["D", "Delegato"], method: ["M", "Metodo"], constructor: ["N", "Costruttore"] as [string, string],
  property: ["P", "Proprietà"], indexer: ["[]", "Indicizzatore"], field: ["F", "Campo"], event: ["E", "Evento"],
  enumMember: ["V", "Valore dell'enum"], parameter: ["p", "Parametro"], typeParameter: ["T", "Parametro di tipo"],
  extension: ["M", "Estensione"], local: ["v", "Variabile locale"], localFunction: ["f", "Funzione locale"],
  component: ["C", "Componente"],
};

/** Tabella aperta: gli utilizzi la riempiono man mano (REQ-570). */
export interface ResultsTable {
  /** Titolo e nota nuovi e righe cambiate in `rows`: si ridisegna al più una volta per fotogramma. */
  update(heading: string, note?: string): void;
  close(): void;
}

/**
 * Le righe di `rows` sono già ordinate. Il filtro considera anche quelle oltre il limite visibile. `closed` si chiama
 * quando la tabella si chiude, con un salto, con Esc o con un clic fuori.
 */
export function showResults(
  host: HTMLElement, anchor: { left: number; top: number; bottom: number }, heading: string, rows: RowSet,
  jump: (target: Target) => void, closed?: () => void,
): ResultsTable {
  const popup = document.createElement("section");
  popup.id = "nav-results";
  popup.popover = "manual";
  const title = document.createElement("strong");
  title.textContent = heading;
  const note = span("nav-note", "");
  const filter = document.createElement("input");
  filter.placeholder = "Filtra i risultati";
  filter.setAttribute("aria-label", filter.placeholder);
  const list = document.createElement("div");
  list.className = "nav-results-list";
  popup.append(title, note, filter, list);
  host.append(popup);

  let shown: Target[] = [], buttons: HTMLButtonElement[] = [], selected = 0, frame = 0;
  /** Riga premuta: si apre al rilascio anche se intanto la lista si è ridisegnata con le righe nuove, perché WebKitGTK
   * non manda il `click` quando l'elemento premuto non c'è più. Un rilascio su un'altra riga ancora presente non apre. */
  let pressed: { row: HTMLButtonElement; t: Target } | undefined;
  const select = (i: number) => {
    buttons[selected]?.classList.remove("sel");
    selected = Math.max(0, Math.min(i, buttons.length - 1));
    rows.chosen = shown[selected];
    buttons[selected]?.classList.add("sel");
    buttons[selected]?.scrollIntoView({ block: "nearest" });
  };
  const accept = (target: Target | undefined) => {
    if (!target || !popup.matches(":popover-open")) return;
    popup.hidePopover();
    jump(target);
  };
  const button = (t: Target) => {
    const row = document.createElement("button");
    row.type = "button";
    row.tabIndex = -1;
    const [letter, kind] = kinds[t.kind] ?? ["·", "Dichiarazione"];
    const icon = span(`nav-kind ${t.kind}`, letter);
    icon.setAttribute("aria-label", kind);
    const where = span("nav-location", `${fileName(t.path)} · ${t.line}`);
    const code = document.createElement("code");
    if (t.mark) {
      // Indici in unità UTF-16, come le stringhe JavaScript.
      const [from, to] = t.mark;
      const mark = document.createElement("mark");
      mark.textContent = t.text.slice(from, to);
      code.append(t.text.slice(0, from), mark, t.text.slice(to));
    } else code.textContent = t.text;
    row.title = [kind, t.path, t.reason].filter(Boolean).join(" · ");
    row.append(icon, where, code, span("nav-container", [t.project, t.container].filter(Boolean).join(" · ")));
    row.onmousedown = (e) => {
      e.preventDefault();
      pressed = { row, t };
    };
    row.onclick = () => accept(t);
    return row;
  };
  /**
   * Righe mostrate: le prime 500 e, se è uscita da queste, la riga scelta in fondo (REQ-565, REQ-566). `shown` è la
   * copia delle righe disegnate: frecce e Invio valgono su quelle anche se ne arrivano altre prima del fotogramma dopo.
   */
  const draw = (keep = false) => {
    frame = 0;
    const scroll = list.scrollTop;
    shown = rows.shown();
    list.replaceChildren();
    buttons = [];
    let possible = false;
    for (const t of shown) {
      if (!t.certain && !possible) {
        possible = true;
        list.append(span("nav-group", "Possibili"));
      }
      const row = button(t);
      buttons.push(row);
      list.append(row);
    }
    if (!shown.length && !note.textContent) list.append(span("nav-group", "Nessun risultato"));
    const hidden = rows.hidden();
    if (hidden) list.append(span("nav-group", `Altri ${hidden} risultati: restringi scrivendo`));
    // Finché non si sceglie con le frecce è scelta la prima riga, anche quando ne arrivano di migliori.
    selected = rows.index(shown);
    buttons[selected]?.classList.add("sel");
    // Mentre arrivano righe lo scorrimento resta quello scelto da chi guarda.
    list.scrollTop = keep ? scroll : 0;
    if (!keep) buttons[selected]?.scrollIntoView({ block: "nearest" });
    place();
  };
  list.onmouseup = (e) => {
    const p = pressed;
    pressed = undefined;
    const over = e.target instanceof Element ? e.target.closest("button") : null;
    if (p && e.button === 0 && (over === p.row || !p.row.isConnected)) accept(p.t);
  };
  filter.oninput = () => {
    rows.filter(filter.value);
    draw();
  };
  popup.onkeydown = (e) => {
    if (e.key === "Enter") accept(shown[selected]);
    else if (e.key === "ArrowUp" || e.key === "ArrowDown") select(selected + (e.key === "ArrowUp" ? -1 : 1));
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  // Sotto il nome se c'è posto, altrimenti sopra; di nuovo quando le righe aumentano.
  const place = () => {
    const { width, height } = popup.getBoundingClientRect();
    popup.style.left = `${Math.max(4, Math.min(anchor.left, innerWidth - width - 4))}px`;
    popup.style.top = `${Math.max(4, anchor.bottom + height <= innerHeight - 4 ? anchor.bottom : anchor.top - height)}px`;
  };
  openPanel(popup);
  popup.addEventListener("toggle", () => {
    if (popup.matches(":popover-open")) return;
    cancelAnimationFrame(frame);
    popup.remove();
    closed?.();
  });
  draw();
  filter.focus({ preventScroll: true });
  return {
    update(text, extra = "") {
      if (!popup.isConnected) return;
      title.textContent = text;
      note.textContent = extra;
      frame ||= requestAnimationFrame(() => draw(true));
    },
    close() {
      if (popup.matches(":popover-open")) popup.hidePopover();
    },
  };
}
