import { span } from "../api";
import type { TextPosition } from "../editor/setup";
import { fileName } from "../files/tab";
import { openPanel } from "../menu/context";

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
  /** Nuovi titolo, nota e righe, tenendo la riga scelta e lo scorrimento. */
  set(heading: string, rows: Target[], note?: string): void;
  close(): void;
}

const key = (t: Target | undefined) => t && `${t.path}:${t.line}:${t.column}`;

/**
 * I risultati sono già ordinati. Il filtro considera anche quelli oltre il limite visibile. `closed` si chiama quando
 * la tabella si chiude, con un salto, con Esc o con un clic fuori.
 */
export function showResults(
  host: HTMLElement, anchor: { left: number; top: number; bottom: number }, heading: string, all: Target[],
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

  let visible: Target[] = [], rows: HTMLButtonElement[] = [], selected = 0;
  const select = (i: number) => {
    rows[selected]?.classList.remove("sel");
    selected = Math.max(0, Math.min(i, rows.length - 1));
    rows[selected]?.classList.add("sel");
    rows[selected]?.scrollIntoView({ block: "nearest" });
  };
  const accept = (target: Target | undefined) => {
    if (!target) return;
    popup.hidePopover();
    jump(target);
  };
  const draw = (keep = false) => {
    const chosen = keep ? key(visible[selected]) : undefined;
    const scroll = list.scrollTop;
    const needle = filter.value.toLocaleLowerCase();
    visible = all.filter((t) => fileName(t.path).toLocaleLowerCase().includes(needle) || t.text.toLocaleLowerCase().includes(needle));
    list.replaceChildren();
    rows = [];
    let possible = false;
    for (const t of visible.slice(0, 500)) {
      if (!t.certain && !possible) {
        possible = true;
        list.append(span("nav-group", "Possibili"));
      }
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
      row.onmousedown = (e) => e.preventDefault();
      row.onclick = () => accept(t);
      rows.push(row);
      list.append(row);
    }
    if (!visible.length && !note.textContent) list.append(span("nav-group", "Nessun risultato"));
    if (visible.length > 500) list.append(span("nav-group", `Altri ${visible.length - 500} risultati: restringi scrivendo`));
    list.scrollTop = keep ? scroll : 0;
    const again = chosen ? visible.slice(0, 500).findIndex((t) => key(t) === chosen) : 0;
    rows[selected]?.classList.remove("sel");
    selected = Math.max(0, again);
    rows[selected]?.classList.add("sel");
    if (!keep) rows[selected]?.scrollIntoView({ block: "nearest" });
  };
  filter.oninput = () => draw();
  popup.onkeydown = (e) => {
    if (e.key === "Enter") accept(visible[selected]);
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
    popup.remove();
    closed?.();
  });
  draw();
  place();
  filter.focus({ preventScroll: true });
  return {
    set(text, rows, extra = "") {
      if (!popup.isConnected) return;
      title.textContent = text;
      note.textContent = extra;
      all = rows;
      draw(true);
      place();
    },
    close() {
      if (popup.matches(":popover-open")) popup.hidePopover();
    },
  };
}
