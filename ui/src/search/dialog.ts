import { Channel, invoke } from "@tauri-apps/api/core";
import { el as $, fullPath, readFile } from "../api";
import { Viewer } from "../editor/viewer";
import { navigationExtension } from "../nav/goto";
import type { Scopes } from "./scope";

/** `mark`: parte trovata dentro `text`, calcolata dal core anche con espressioni regolari e parola intera (REQ-145). */
interface Hit { path: string; line: number; endLine: number; text: string; mark: [number, number] | null }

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
  private hits: Hit[] = [];
  private current = -1;
  private run = 0;
  private timer = 0;
  /** Ambito scelto (REQ-142, REQ-143) e cartelle possibili, lette all'apertura. */
  private scope = "solution";
  private scopes: Scopes = {};
  private scopeButtons = [...this.dialog.querySelectorAll<HTMLButtonElement>("[data-scope]")];

  /** `scopes`: progetto .NET e cartella dell'elemento scelto nell'albero o della scheda attiva. */
  /** `tabText`: testo di una scheda aperta del file, che l'anteprima mostra al posto del disco (REQ-515). */
  constructor(private root: () => string, private open: (path: string, line: number, endLine: number) => void, private readScopes: () => Scopes, private tabText: (path: string) => string | undefined) {
    this.rows.className = "rows";
    this.list.append(this.rows);
    this.list.addEventListener("scroll", () => this.draw());
    new ResizeObserver(() => this.draw()).observe(this.list);
    for (const id of ["q", "mask", "case", "word", "regex", "offindex"]) $(id).addEventListener("input", () => this.restart());
    for (const b of this.scopeButtons) {
      b.onclick = () => {
        this.scope = b.dataset.scope!;
        this.paintScope();
        this.restart();
      };
    }
    this.dialog.addEventListener("close", () => {
      if (this.dialog.open) return;
      clearTimeout(this.timer);
      void invoke("cancel_search");
      this.run++;
      this.clear();
      this.preview?.destroy();
      this.preview = undefined;
    });
    // Si chiude con la × o con un clic fuori, iniziato e finito fuori perché selezionando il testo si può uscire.
    $("search-close").onclick = () => this.dialog.close();
    const outside = (e: MouseEvent) => {
      const r = this.dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    let pressed = false;
    this.dialog.addEventListener("mousedown", (e) => { pressed = outside(e); });
    this.dialog.addEventListener("click", (e) => {
      // Un clic da tastiera (Spazio su una casella) non ha coordinate.
      if (pressed && e.detail > 0 && outside(e)) this.dialog.close();
      pressed = false;
    });
    this.dialog.addEventListener("keydown", (e) => {
      // Con un testo su più righe le frecce muovono il cursore; Alt+frecce scorre sempre i risultati.
      const typing = this.box.value.includes("\n") && !e.altKey;
      if (e.key === "Enter" && (e.shiftKey || e.target instanceof HTMLButtonElement)) return;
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
    if (!this.dialog.open) {
      // All'apertura l'ambito è Soluzione; Progetto e Cartella dipendono dall'elemento scelto.
      this.scopes = this.readScopes();
      this.scope = "solution";
      this.paintScope();
      this.dialog.showModal();
    }
    if (selection.trim()) this.box.value = selection;
    void this.search();
    this.fit();
    this.box.select();
  }

  /** Ricerca chiesta da un agente con `cerca --mostra` (REQ-391): testo e opzioni scelti da lui, in tutto il progetto. */
  showFor(o: { text: string; regex: boolean; caseSensitive: boolean; word: boolean; mask: string; all: boolean }): void {
    this.box.value = o.text;
    $<HTMLInputElement>("mask").value = o.mask;
    const boxes: [string, boolean][] = [["regex", o.regex], ["case", o.caseSensitive], ["word", o.word], ["offindex", o.all]];
    for (const [id, on] of boxes) $<HTMLInputElement>(id).checked = on;
    this.close();
    this.show();
  }

  /** Dimentica il testo cercato, quando si cambia progetto. */
  reset(): void {
    this.close();
    this.box.value = "";
    $<HTMLInputElement>("offindex").checked = false;
  }

  close(): void {
    this.dialog.close();
  }

  /** I risultati mostrati non valgono più: Invio non deve aprirli. */
  private restart(): void {
    void invoke("cancel_search");
    this.run++;
    this.hits = [];
    this.current = -1;
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => this.search(), 120);
  }

  private paintScope(): void {
    const { project, folder } = this.scopes;
    for (const b of this.scopeButtons) {
      const s = b.dataset.scope;
      b.disabled = (s === "project" && project === undefined) || (s === "folder" && folder === undefined);
      b.classList.toggle("on", s === this.scope);
    }
    const path = $("scope-path");
    const root = this.root();
    const name = root.split(/[\\/]/).filter(Boolean).pop() ?? root;
    path.textContent = folder === undefined ? "" : folder ? `${name}/${folder}` : name;
    path.title = folder === undefined ? "" : fullPath(root, folder);
    path.classList.toggle("on", this.scope === "folder");
  }

  /** Cartella in cui cercare, relativa alla root; vuota per tutto il progetto. */
  private scopeDir(): string {
    if (this.scope === "project") return this.scopes.project ?? "";
    if (this.scope === "folder") return this.scopes.folder ?? "";
    return "";
  }

  /** Senza risultati anche l'anteprima resta vuota (REQ-149). */
  private clearPreview(): void {
    this.preview?.destroy();
    this.preview = undefined;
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
    clearTimeout(this.timer);
    if (!this.dialog.open) return;
    const run = ++this.run;
    this.fit();
    const text = this.box.value;
    const on = (id: string) => $<HTMLInputElement>(id).checked;
    this.clear();
    this.list.scrollTop = 0;
    $("info").textContent = "";
    if (text.length < 2) return this.clearPreview();
    const started = performance.now();
    const channel = new Channel<Hit[]>();
    channel.onmessage = (hits) => { if (run === this.run) this.add(hits); };
    const query = {
      text, mask: $<HTMLInputElement>("mask").value, caseSensitive: on("case"), word: on("word"), regex: on("regex"), limit: LIMIT,
      scope: this.scopeDir(), all: on("offindex"),
    };
    try {
      const n = await invoke<number>("search", { root: this.root(), query, hits: channel });
      if (run !== this.run) return;
      if (!this.hits.length) this.clearPreview();
      const more = n >= LIMIT ? "+" : "";
      const shown = n > SHOWN ? `, mostrati i primi ${SHOWN}` : "";
      $("info").textContent = `${n}${more} risultati in ${Math.round(performance.now() - started)} ms${shown}`;
    } catch (e) {
      if (run !== this.run) return;
      $("info").textContent = String(e);
      this.clearPreview();
    }
  }

  private add(hits: Hit[]): void {
    if (this.hits.length >= SHOWN) return;
    this.hits.push(...hits.slice(0, SHOWN - this.hits.length));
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
    if (!h.mark) code.textContent = h.text;
    else {
      const [at, end] = h.mark;
      const mark = document.createElement("mark");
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
    const text = this.tabText(h.path) ?? await readFile(this.root(), h.path).catch(String);
    if (this.hits[this.current] === h) (this.preview ??= new Viewer($("preview"))).show(h.path, text, h.line, h.endLine, navigationExtension(h.path));
  }
}
