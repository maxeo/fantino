import { Channel, invoke } from "@tauri-apps/api/core";
import { el as $, readFile } from "../api";
import { Viewer } from "../editor/viewer";

interface Hit { path: string; line: number; endLine: number; text: string }

const LIMIT = 2000;
const SHOWN = 500;
/** Altezza di una riga dei risultati, come in style.css. */
const ROW = 24;
/** Righe pronte sopra e sotto quelle visibili. */
const AROUND = 10;
/** Attesa in millisecondi prima di caricare l'anteprima. */
const PREVIEW = 60;

export class SearchDialog {
  private dialog = $<HTMLDialogElement>("search");
  private box = $<HTMLTextAreaElement>("q");
  private list = $("hits");
  /** Creata alla prima ricerca e liberata alla chiusura. */
  private preview?: Viewer;
  private rows = document.createElement("div");
  /** Righe presenti nella pagina, per posizione nell'elenco. */
  private shown = new Map<number, HTMLElement>();
  private firstLine = "";
  private hits: Hit[] = [];
  private current = -1;
  private run = 0;
  private timer = 0;

  constructor(private root: () => string, private open: (path: string, line: number, endLine: number) => void) {
    this.rows.className = "rows";
    this.list.append(this.rows);
    this.list.addEventListener("scroll", () => this.draw());
    new ResizeObserver(() => this.draw()).observe(this.list);
    for (const id of ["q", "mask", "case", "word", "regex"]) {
      $(id).addEventListener("input", () => {
        // I risultati mostrati non valgono più: Invio non deve aprirli.
        this.run++;
        this.hits = [];
        this.current = -1;
        clearTimeout(this.timer);
        this.timer = window.setTimeout(() => this.search(), 120);
      });
    }
    this.dialog.addEventListener("close", () => {
      this.run++;
      this.clear();
      this.preview?.destroy();
      this.preview = undefined;
    });
    this.dialog.addEventListener("keydown", (e) => {
      // Con un testo su più righe le frecce muovono il cursore; Alt+frecce scorre sempre i risultati.
      const typing = this.box.value.includes("\n") && !e.altKey;
      if (e.key === "Enter" && e.shiftKey) return;
      if (typing && e.key.startsWith("Arrow")) return;
      if (e.key === "ArrowDown") this.select(this.current + 1);
      else if (e.key === "ArrowUp") this.select(this.current - 1);
      else if (e.key === "Enter") this.accept();
      else return;
      e.preventDefault();
    });
  }

  /** `selection`: testo selezionato nell'editor, anche su più righe, da cercare subito. */
  show(selection = ""): void {
    if (!this.dialog.open) this.dialog.showModal();
    if (selection.trim()) this.box.value = selection;
    void this.search();
    this.fit();
    this.box.select();
  }

  /** Dimentica il testo cercato, quando si cambia progetto. */
  reset(): void {
    this.dialog.close();
    this.box.value = "";
  }

  private fit(): void {
    this.box.rows = Math.min(this.box.value.split("\n").length, 6);
  }

  private accept(): void {
    const h = this.hits[this.current];
    if (!h) return;
    this.dialog.close();
    this.open(h.path, h.line, h.endLine);
  }

  private async search(): Promise<void> {
    const run = ++this.run;
    this.fit();
    const text = this.box.value;
    const on = (id: string) => $<HTMLInputElement>(id).checked;
    this.clear();
    this.list.scrollTop = 0;
    $("info").textContent = "";
    if (text.length < 2) return;
    const started = performance.now();
    const channel = new Channel<Hit[]>();
    channel.onmessage = (hits) => { if (run === this.run) this.add(hits, text); };
    const query = { text, mask: $<HTMLInputElement>("mask").value, caseSensitive: on("case"), word: on("word"), regex: on("regex"), limit: LIMIT };
    try {
      const n = await invoke<number>("search", { query, hits: channel });
      if (run !== this.run) return;
      const more = n >= LIMIT ? "+" : "";
      const shown = n > SHOWN ? `, mostrati i primi ${SHOWN}` : "";
      $("info").textContent = `${n}${more} risultati in ${Math.round(performance.now() - started)} ms${shown}`;
    } catch (e) {
      if (run === this.run) $("info").textContent = String(e);
    }
  }

  private add(hits: Hit[], text: string): void {
    this.firstLine = text.split("\n").map((l) => l.trim()).find(Boolean) ?? text;
    for (const h of hits) this.hits.push(h);
    this.draw();
    if (this.current < 0) void this.select(0);
  }

  private clear(): void {
    this.hits = [];
    this.current = -1;
    this.shown.clear();
    this.rows.replaceChildren();
    this.rows.style.height = "0";
  }

  /** Nella pagina ci sono solo le righe visibili e poche altre attorno: centinaia di righe per ricerca costano decine di MB. */
  private draw(): void {
    const n = Math.min(this.hits.length, SHOWN);
    this.rows.style.height = `${n * ROW}px`;
    const { scrollTop, clientHeight } = this.list;
    const from = Math.max(0, Math.floor(scrollTop / ROW) - AROUND);
    const to = Math.min(n, Math.ceil((scrollTop + clientHeight) / ROW) + AROUND);
    for (const [i, row] of this.shown) {
      if (i >= from && i < to) continue;
      row.remove();
      this.shown.delete(i);
    }
    for (let i = from; i < to; i++) {
      if (this.shown.has(i)) continue;
      const row = this.row(i);
      this.shown.set(i, row);
      this.rows.append(row);
    }
  }

  private row(i: number): HTMLElement {
    const h = this.hits[i];
    const row = document.createElement("div");
    row.className = i === this.current ? "hit sel" : "hit";
    row.style.top = `${i * ROW}px`;
    const code = document.createElement("code");
    const at = h.text.toLowerCase().indexOf(this.firstLine.toLowerCase());
    if (at < 0) code.textContent = h.text;
    else {
      const mark = document.createElement("mark");
      const end = at + this.firstLine.length;
      mark.textContent = h.text.slice(at, end);
      code.append(h.text.slice(0, at), mark, h.text.slice(end));
    }
    const where = document.createElement("span");
    where.textContent = `${h.path.slice(h.path.lastIndexOf("/") + 1)} ${h.line}`;
    where.title = h.path;
    row.append(code, where);
    row.onclick = () => void this.select(i);
    row.ondblclick = () => this.accept();
    return row;
  }

  private async select(i: number): Promise<void> {
    const h = this.hits[i];
    if (!h || i >= SHOWN) return;
    this.shown.get(this.current)?.classList.remove("sel");
    this.current = i;
    const top = i * ROW;
    if (top < this.list.scrollTop) this.list.scrollTop = top;
    else if (top + ROW > this.list.scrollTop + this.list.clientHeight) this.list.scrollTop = top + ROW - this.list.clientHeight;
    this.draw();
    this.shown.get(i)?.classList.add("sel");
    // Scorrendo in fretta si legge solo il file su cui ci si ferma.
    await new Promise((ok) => setTimeout(ok, PREVIEW));
    if (this.hits[this.current] !== h) return;
    const text = await readFile(this.root(), h.path).catch(String);
    if (this.hits[this.current] === h) (this.preview ??= new Viewer($("preview"))).show(h.path, text, h.line, h.endLine);
  }
}
