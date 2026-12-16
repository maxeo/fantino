import { Channel, invoke } from "@tauri-apps/api/core";
import { el as $, readFile } from "../api";
import { Viewer } from "../editor/viewer";

interface Hit { path: string; line: number; endLine: number; text: string }

const LIMIT = 2000;
const SHOWN = 500;

export class SearchDialog {
  private dialog = $<HTMLDialogElement>("search");
  private box = $<HTMLTextAreaElement>("q");
  private list = $("hits");
  /** Creata alla prima ricerca e liberata alla chiusura. */
  private preview?: Viewer;
  private hits: Hit[] = [];
  private current = -1;
  private run = 0;
  private timer = 0;

  constructor(private root: () => string, private open: (path: string, line: number, endLine: number) => void) {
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
      this.hits = [];
      this.list.replaceChildren();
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
    this.hits = [];
    this.current = -1;
    this.list.replaceChildren();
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
    const firstLine = text.split("\n").map((l) => l.trim()).find(Boolean) ?? text;
    for (const h of hits) {
      const i = this.hits.push(h) - 1;
      if (i >= SHOWN) continue;
      const row = document.createElement("div");
      row.className = "hit";
      const code = document.createElement("code");
      const at = h.text.toLowerCase().indexOf(firstLine.toLowerCase());
      if (at < 0) code.textContent = h.text;
      else {
        const mark = document.createElement("mark");
        mark.textContent = h.text.slice(at, at + firstLine.length);
        code.append(h.text.slice(0, at), mark, h.text.slice(at + firstLine.length));
      }
      const where = document.createElement("span");
      where.textContent = `${h.path.slice(h.path.lastIndexOf("/") + 1)} ${h.line}`;
      where.title = h.path;
      row.append(code, where);
      row.onclick = () => this.select(i);
      row.ondblclick = () => this.accept();
      this.list.append(row);
    }
    if (this.current < 0) this.select(0);
  }

  private async select(i: number): Promise<void> {
    const row = this.list.children[i];
    if (!row) return;
    this.list.children[this.current]?.classList.remove("sel");
    this.current = i;
    row.classList.add("sel");
    row.scrollIntoView({ block: "nearest" });
    const h = this.hits[i];
    const text = await readFile(this.root(), h.path).catch(String);
    if (this.hits[this.current] === h) (this.preview ??= new Viewer($("preview"))).show(h.path, text, h.line, h.endLine);
  }
}
