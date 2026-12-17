// Finestra «Apri» (REQ-16): si sceglie una soluzione, una cartella o un altro file.
import { el, span } from "../api";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { type Item, browseAround, browseList, browseSolutions, browseTarget, join, nameOf, parent } from "./api";
import { chooseFolder } from "./git";
import { FolderTree } from "./tree";
import "./open.css";

/** Altezza di una riga, come in open.css. */
const ROW = 22;
/** Cartelle in cui si cerca una soluzione con una sola richiesta. */
const CHUNK = 200;
const LAST = "apri-cartella", HIDDEN = "apri-nascosti";
const isSolution = (i: Item) => !i.dir && /\.slnx?$/i.test(i.name);

export class OpenDialog {
  private dialog = el<HTMLDialogElement>("open");
  private path = el<HTMLInputElement>("open-path");
  private up = el<HTMLButtonElement>("open-up");
  private filter = el<HTMLInputElement>("open-filter");
  private hidden = el<HTMLInputElement>("open-hidden");
  private error = el("open-error");
  private host = el("open-list");
  private ok = el<HTMLButtonElement>("open-ok");
  private rows: Rows<Item>;
  private tree: FolderTree;
  /** Cartella mostrata, i suoi elementi e quelli rimasti con il filtro. */
  private dir = "";
  private items: Item[] = [];
  private shown: Item[] = [];
  private solutions = new Set<string>();
  private at = -1;
  private request = 0;
  /** Ultima azione dell'utente: le risposte a quelle di prima non contano più. */
  private turn = 0;

  /** `open`: progetto da aprire e, se si è scelto un altro file, il suo percorso. */
  constructor(private open: (project: string, file?: string) => void) {
    this.rows = new Rows(this.host, ROW, (item, i) => this.row(item, i));
    this.tree = new FolderTree(el("open-tree"), (path) => void this.show(path));
    this.hidden.checked = localStorage.getItem(HIDDEN) === "1";
    this.tree.setHidden(this.hidden.checked);
    this.hidden.onchange = () => {
      localStorage.setItem(HIDDEN, this.hidden.checked ? "1" : "0");
      this.tree.setHidden(this.hidden.checked);
      const now = this.shown[this.at];
      this.draw(now?.hidden && !this.hidden.checked ? undefined : now?.name);
    };
    this.filter.oninput = () => this.draw();
    // Scrivendo un altro percorso, quello chiesto prima non conta più.
    this.path.oninput = () => {
      this.turn++;
      this.say("");
    };
    this.up.onclick = () => this.goUp();
    this.ok.onclick = () => void this.accept(this.shown[this.at]);
    el("open-cancel").onclick = () => this.dialog.close();
    this.host.onclick = (e) => this.select(this.indexOf(e.target));
    this.host.ondblclick = (e) => this.enter(this.shown[this.indexOf(e.target)]);
    this.dialog.addEventListener("keydown", (e) => {
      if (!this.key(e)) return;
      e.preventDefault();
      e.stopPropagation();
    });
    this.dialog.addEventListener("close", () => {
      // L'avviso arriva dopo la chiusura: intanto la finestra può essersi riaperta.
      if (this.dialog.open) return;
      this.request++;
      this.turn++;
      this.items = this.shown = [];
      this.rows.set([], 0);
    });
  }

  async start(): Promise<void> {
    if (this.dialog.open) return;
    this.dir = "";
    this.path.value = this.filter.value = "";
    this.ok.disabled = false;
    this.dialog.showModal();
    this.host.focus();
    // Un posto in rete che non risponde non ferma la cartella mostrata.
    void this.tree.load().then(() => (this.dir ? this.tree.follow(this.dir) : undefined)).catch(() => {});
    const last = localStorage.getItem(LAST) ?? "";
    const target = await this.ask(browseTarget(last).catch(() => browseTarget("")));
    if (target) await this.show(target.dir);
  }

  /** Aspetta una risposta; niente se intanto l'utente ha fatto altro o se c'è un errore, che si mostra. */
  private async ask<T>(work: Promise<T>): Promise<T | undefined> {
    const turn = ++this.turn;
    this.say("");
    // Un disco lento non deve sembrare una finestra bloccata.
    const slow = setTimeout(() => { if (turn === this.turn) this.say("Caricamento...", true); }, 200);
    try {
      const answer = await work;
      if (turn !== this.turn) return undefined;
      this.say("");
      return answer;
    } catch (e) {
      if (turn === this.turn) this.say(String(e));
      return undefined;
    } finally {
      clearTimeout(slow);
    }
  }

  /** Mostra una cartella; `choose`: elemento da scegliere. */
  private async show(dir: string, choose?: string): Promise<void> {
    let problem = "";
    const items = await this.ask(browseList(dir).catch((e): Item[] => { problem = String(e); return []; }));
    if (!items) return;
    const request = ++this.request;
    this.dir = dir;
    this.items = items;
    this.solutions.clear();
    this.filter.value = "";
    this.path.value = dir;
    this.up.disabled = !parent(dir);
    if (!problem) localStorage.setItem(LAST, dir);
    this.draw(choose, problem);
    await Promise.all([this.tree.follow(dir), this.mark(request)]);
  }

  /** Segna le cartelle con una soluzione, poche alla volta: con migliaia di cartelle serve tempo. */
  private async mark(request: number): Promise<void> {
    const names = this.items.filter((i) => i.dir).map((i) => i.name);
    for (let i = 0; i < names.length; i += CHUNK) {
      const found = await browseSolutions(this.dir, names.slice(i, i + CHUNK)).catch(() => []);
      if (request !== this.request) return;
      if (!found.length) continue;
      for (const n of found) this.solutions.add(n);
      this.rows.redraw();
    }
  }

  private goUp(): void {
    const up = parent(this.dir);
    // Risalendo resta scelta la cartella da cui si viene.
    if (up) void this.show(up, nameOf(this.dir));
  }

  /** Percorso scritto o incollato nella casella. */
  private async go(): Promise<void> {
    const t = await this.ask(browseTarget(this.path.value));
    if (!t) return;
    await this.show(t.dir, t.name ?? undefined);
    // Se intanto l'utente scrive ancora, lo stato attivo resta dov'è.
    if (this.dir === t.dir && document.activeElement === this.path) this.host.focus();
  }

  private say(text: string, hint = false): void {
    this.error.textContent = this.error.title = text;
    this.error.classList.toggle("hint", hint);
  }

  private indexOf(target: EventTarget | null): number {
    const row = (target as Element).closest<HTMLElement>(".item");
    return row ? Number(row.dataset.at) : -1;
  }

  private draw(choose?: string, problem = ""): void {
    const text = this.filter.value.trim().toLowerCase();
    this.shown = this.items.filter((i) => (this.hidden.checked || !i.hidden || i.name === choose) && i.name.toLowerCase().includes(text));
    this.at = choose === undefined ? -1 : this.shown.findIndex((i) => i.name === choose);
    const empty = problem || (text ? "Nessun elemento trovato" : "La cartella è vuota");
    this.rows.set(this.shown, 0, this.shown.length ? undefined : span("empty", empty));
    if (this.at >= 0) this.rows.reveal(this.at, true);
  }

  private select(i: number): void {
    this.at = Math.min(i, this.shown.length - 1);
    if (this.at >= 0) this.rows.reveal(this.at, false);
    this.rows.redraw();
  }

  /** Doppio clic o Invio: una cartella si mostra, un file si apre. */
  private enter(item?: Item): void {
    if (!item) return;
    if (item.dir && !item.odd) void this.show(join(this.dir, item.name));
    else void this.accept(item);
  }

  /** Pulsante «Apri»: senza un elemento scelto vale la cartella mostrata. */
  private async accept(item?: Item): Promise<void> {
    if (!this.dir || this.ok.disabled) return;
    if (item?.odd) return this.say("Il nome contiene caratteri non validi: Fantino non può aprirlo");
    const full = item ? join(this.dir, item.name) : this.dir;
    if (item && isSolution(item)) {
      this.dialog.close();
      return this.open(full);
    }
    const file = !!item && !item.dir;
    this.ok.disabled = true;
    const dir = file ? this.dir : full;
    const around = await this.ask(browseAround(dir));
    this.ok.disabled = false;
    const project = around && await chooseFolder(dir, file, around);
    if (!project) return;
    this.dialog.close();
    this.open(project, file ? full : undefined);
  }

  private key(e: KeyboardEvent): boolean {
    const at = document.activeElement;
    if (e.altKey && e.key === "ArrowUp") {
      this.goUp();
      return true;
    }
    if (e.ctrlKey || e.altKey || e.metaKey) return false;
    if (at === this.path) {
      if (e.key !== "Enter") return false;
      void this.go();
      return true;
    }
    if (at !== this.host && at !== this.filter) return false;
    const page = Math.max(1, Math.floor(this.host.clientHeight / ROW) - 1);
    const step = ({ ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page } as Record<string, number>)[e.key];
    if (step) this.select(Math.max(0, this.at + step));
    // Dal filtro Invio vale il primo elemento trovato.
    else if (e.key === "Enter") this.enter(this.shown[this.at < 0 && at === this.filter ? 0 : this.at]);
    else if (at === this.filter) return false;
    else if (e.key === "Home" || e.key === "End") this.select(e.key === "Home" ? 0 : this.shown.length - 1);
    else if (e.key === "Backspace") this.goUp();
    else return false;
    return true;
  }

  private row(item: Item, i: number): HTMLElement {
    const r = document.createElement("div");
    r.className = `item${i === this.at ? " sel" : ""}${item.hidden ? " hidden-item" : ""}${isSolution(item) ? " solution" : ""}`;
    r.dataset.at = String(i);
    r.title = item.name;
    r.append(icon(item.dir ? "folder" : "file", item.name), span("name", item.name));
    if (item.dir && this.solutions.has(item.name)) {
      const s = icon("solution");
      s.title = "Contiene una soluzione";
      r.append(s);
    }
    return r;
  }
}
