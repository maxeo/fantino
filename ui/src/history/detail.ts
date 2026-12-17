// Dettaglio del commit selezionato: messaggio, codice, autore, commit precedenti e file cambiati (REQ-265).
import { type Change, commitFiles, span } from "../api";
import { dayTime } from "../blame/column";
import { FILE_ROW, commitFileRow } from "../changes/filerow";
import { Rows } from "../explorer/rows";
import { type Details, historyDetails, short } from "./api";

export interface DetailEvents {
  /** Apre le differenze del file in quel commit. */
  open: (d: Details, c: Change, line?: number) => void;
  /** Sceglie un commit precedente. */
  parent: (hash: string) => void;
  copy: (text: string, what: string) => void;
}

const node = (className: string, ...children: (Node | string)[]) => {
  const e = document.createElement("div");
  e.className = className;
  e.append(...children);
  return e;
};

export class Detail {
  readonly list = node("files");
  private head = node("head");
  private rows: Rows<Change>;
  private at = -1;
  private request = 0;
  private now?: Details;

  constructor(private host: HTMLElement, private on: DetailEvents) {
    this.list.tabIndex = 0;
    this.rows = new Rows<Change>(this.list, FILE_ROW, (c, i) => {
      const row = commitFileRow(c, i === this.at);
      row.dataset.at = String(i);
      return row;
    });
    this.list.onclick = (e) => {
      const row = (e.target as Element).closest<HTMLElement>(".change");
      if (row) this.choose(Number(row.dataset.at), true);
    };
    host.append(this.head, this.list);
    this.clear();
  }

  clear(): void {
    this.request++;
    this.now = undefined;
    this.at = -1;
    this.head.replaceChildren();
    this.rows.set([], 0);
    this.host.classList.add("none");
  }

  /** Legge e mostra il commit; restituisce i suoi file, o niente se intanto se ne è scelto un altro. */
  async show(root: string, hash: string): Promise<{ details: Details; files: Change[] } | undefined> {
    const id = ++this.request;
    try {
      const [details, files] = await Promise.all([historyDetails(root, hash), commitFiles(root, hash)]);
      if (id !== this.request) return;
      this.now = details;
      this.at = -1;
      this.paint(details, files.length);
      this.rows.set(files, 0, files.length ? undefined : span("empty", "Nessun file cambiato in questo progetto"));
      this.host.classList.remove("none");
      return { details, files };
    } catch (e) {
      if (id !== this.request) return;
      this.clear();
      this.head.replaceChildren(span("empty", String(e)));
      this.host.classList.remove("none");
    }
  }

  private paint(d: Details, files: number): void {
    const copy = document.createElement("button");
    copy.textContent = "Copia codice";
    copy.tabIndex = -1;
    copy.onclick = () => this.on.copy(d.hash, "Codice");
    const parents = d.parents.map((p) => {
      const b = document.createElement("button");
      b.className = "parent";
      b.textContent = short(p);
      b.title = p;
      b.tabIndex = -1;
      b.onclick = () => this.on.parent(p);
      return b;
    });
    this.head.replaceChildren(
      node("message", d.message),
      node("line", span("hash", d.hash), copy),
      node("line", span("author", `${d.author} <${d.email}>`), span("when", dayTime(d))),
      ...(parents.length ? [node("line", span("dim", parents.length > 1 ? "Commit precedenti" : "Commit precedente"), ...parents)] : []),
      node("line dim", files === 1 ? "1 file cambiato" : `${files} file cambiati`, ...(parents.length > 1 ? [" - Modifiche rispetto al primo genitore"] : [])),
    );
  }

  /** File e commit della riga cliccata. */
  fileAt(target: Element): { details: Details; change: Change } | undefined {
    const row = this.list.contains(target) ? target.closest<HTMLElement>(".change") : null;
    const change = row && this.rows.item(Number(row.dataset.at));
    return change && this.now ? { details: this.now, change } : undefined;
  }

  /** Evidenzia il file `i` e, con `open`, ne apre le differenze, alla riga `line` se c'è. */
  choose(i: number, open: boolean, line?: number): void {
    const c = this.rows.item(i);
    if (!c || !this.now) return;
    this.at = i;
    this.rows.reveal(i, false);
    this.rows.redraw();
    if (open) this.on.open(this.now, c, line);
  }

  key(key: string): boolean {
    if (key === "ArrowDown") this.choose(Math.min(this.at + 1, this.rows.length - 1), false);
    else if (key === "ArrowUp") this.choose(Math.max(this.at - 1, 0), false);
    else if (key === "Enter") this.choose(this.at, true);
    else return false;
    return true;
  }
}
