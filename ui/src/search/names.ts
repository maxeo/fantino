// Ricerca dei file per nome (REQ-156 - REQ-160): casella in alto al centro, sopra il contenuto, con l'elenco sotto.
import { el, span } from "../api";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { initials } from "./initials";

/** Altezza di una riga, come in style.css. */
const ROW = 24;
/** Righe visibili prima che l'elenco scorra. */
const VISIBLE = 14;
const collator = new Intl.Collator("it", { sensitivity: "base" });

/** `kind`: 0 il nome inizia con il testo, 1 lo contiene in `at`, 2 lo ha come iniziali delle parole (REQ-157). */
interface Found { path: string; name: string; at: number; kind: number }

/** Come il nome corrisponde al testo in minuscolo, o -1; la posizione trovata va in `f.at`. */
function match(f: Found, text: string): number {
  const lower = f.name.toLowerCase();
  f.at = lower.indexOf(text);
  if (f.at >= 0) return f.at ? 1 : 0;
  return initials(f.name, text, lower) ? 2 : -1;
}

export class NameSearch {
  private box = el("names");
  private input = el<HTMLInputElement>("names-text");
  private host = el("names-list");
  private rows: Rows<Found>;
  private found: Found[] = [];
  private current = 0;
  private query = "";

  /** `files`: file dell'indice del progetto attivo; `back`: riporta lo stato attivo dove era. */
  constructor(private files: () => string[], private open: (path: string) => void, private back: () => void) {
    this.rows = new Rows(this.host, ROW, (f, i) => this.row(f, i));
    this.input.oninput = () => this.refresh(true);
    this.input.onkeydown = (e) => {
      if (e.key === "ArrowDown") this.select(this.current + 1);
      else if (e.key === "ArrowUp") this.select(this.current - 1);
      else if (e.key === "Enter") this.accept();
      else if (e.key === "Escape") {
        this.close();
        this.back();
      } else return;
      e.preventDefault();
      e.stopPropagation();
    };
    // Un clic fuori dalla casella chiude senza aprire nulla; il menu del clic destro della casella no.
    document.addEventListener("pointerdown", (e) => {
      const t = e.target as Node;
      if (this.isOpen && !this.box.contains(t) && !document.getElementById("menu")?.contains(t)) this.close();
    }, true);
  }

  get isOpen(): boolean {
    return !this.box.hidden;
  }

  show(): void {
    if (!this.isOpen) {
      this.box.hidden = false;
      this.input.value = "";
      this.refresh();
    }
    this.input.focus();
  }

  close(): void {
    if (!this.isOpen) return;
    this.box.hidden = true;
    this.found = [];
    this.rows.set([], 0);
  }

  /** I file il cui nome inizia con il testo, poi quelli che lo contengono, poi quelli che lo hanno come iniziali. */
  refresh(typing = false): void {
    const text = this.input.value.toLowerCase();
    const found: Found[] = [];
    // Aggiungendo lettere bastano i risultati già trovati: chi corrisponde al testo più lungo, per contenuto o per
    // iniziali, corrisponde anche al più corto. Il gruppo può cambiare, e allora si riordina. Se cambia l'indice si
    // riparte da tutti i file.
    const narrow = typing && !!this.query && text.startsWith(this.query);
    let sort = !narrow;
    if (narrow) {
      for (const f of this.found) {
        const kind = match(f, text);
        if (kind < 0) continue;
        if (kind !== f.kind) sort = true;
        f.kind = kind;
        found.push(f);
      }
    } else if (text) {
      for (const path of this.files()) {
        const f: Found = { path, name: path.slice(path.lastIndexOf("/") + 1), at: -1, kind: -1 };
        f.kind = match(f, text);
        if (f.kind >= 0) found.push(f);
      }
    }
    if (sort) found.sort((a, b) => a.kind - b.kind || collator.compare(a.name, b.name) || collator.compare(a.path, b.path));
    this.found = found;
    this.query = text;
    this.current = 0;
    this.host.hidden = !text;
    this.host.style.height = found.length ? `${Math.min(found.length, VISIBLE) * ROW}px` : "";
    this.rows.set(found, 0, text && !found.length ? span("empty", "Nessun file trovato") : undefined);
  }

  /** Parti del nome da evidenziare, come coppie inizio e fine. Si calcolano solo per le righe visibili. */
  private marks(f: Found): number[] {
    if (f.kind === 2) return initials(f.name, this.query) ?? [];
    let start = f.at, end = start + this.query.length;
    // Una lettera come İ occupa due posizioni in minuscolo.
    if (f.name.toLowerCase().length !== f.name.length) {
      let original = 0, lower = 0;
      for (const c of f.name) {
        if (lower <= f.at) start = original;
        original += c.length;
        lower += c.toLowerCase().length;
        if (lower >= f.at + this.query.length) { end = original; break; }
      }
    }
    return [start, end];
  }

  private row(f: Found, i: number): HTMLElement {
    const row = document.createElement("div");
    row.className = i === this.current ? "nrow sel" : "nrow";
    const name = span("name", "");
    let done = 0;
    const marks = this.marks(f);
    for (let k = 0; k < marks.length; k += 2) {
      const mark = document.createElement("mark");
      mark.textContent = f.name.slice(marks[k], marks[k + 1]);
      name.append(f.name.slice(done, marks[k]), mark);
      done = marks[k + 1];
    }
    name.append(f.name.slice(done));
    const dir = span("dir", f.path.slice(0, Math.max(f.path.lastIndexOf("/"), 0)));
    row.title = f.path;
    row.append(icon("file", f.path), name, dir);
    row.onclick = () => this.select(i);
    row.ondblclick = () => this.accept();
    return row;
  }

  private select(i: number): void {
    if (!this.found.length) return;
    this.current = Math.max(0, Math.min(i, this.found.length - 1));
    this.rows.reveal(this.current, false);
    this.rows.redraw();
    this.input.focus();
  }

  private accept(): void {
    const f = this.found[this.current];
    if (!f) return;
    this.close();
    this.open(f.path);
  }
}
