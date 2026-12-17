// Pannello Git in basso: cronologia del progetto, di un file o di una cartella (REQ-260 - REQ-272). Chiuso non tiene
// nulla in memoria.
import { type Change, el, filesExist } from "../api";
import type { CommitRef } from "../files/tab";
import { type MenuItem, addMenu } from "../menu/context";
import { type CommitRow, type Details, historyDetails, historyKnown, historyStamp, short } from "./api";
import { Commits } from "./commits";
import { Detail } from "./detail";
import { layout } from "./layout";

export interface HistoryEvents {
  /** Progetto attivo, assente se non c'è o se non esiste più su disco. */
  root: () => string | undefined;
  /** Modifiche non committate, per trovare il vecchio nome dei file rinominati. */
  changes: () => Change[];
  openDiff: (root: string, c: Change, commit: CommitRef) => Promise<void>;
  openFile: (path: string) => void;
  status: (text: string) => void;
  /** Riporta lo stato attivo nel file. */
  back: () => void;
}

const OPEN = "cronologia-aperta";
/** Pausa nella digitazione dopo cui si cerca. */
const PAUSE = 250;

export class HistoryPanel {
  private panel = el("history");
  private find = el<HTMLInputElement>("history-find");
  private commits: Commits;
  private detail: Detail;
  private all = false;
  private of?: { path: string; folder: boolean };
  private stamp = "";
  private stampRequest = 0;
  private timer = 0;

  constructor(private on: HistoryEvents) {
    this.commits = new Commits(el("history-list"), (c) => void this.chosen(c));
    this.detail = new Detail(el("history-detail"), {
      open: (d, c) => void this.diff(d, c),
      parent: (hash) => void this.commits.select(hash).then((found) => { if (!found) void this.showDetails(hash); }),
      copy: (text, what) => this.copy(text, what),
    });
    layout(this.panel);
    for (const b of this.scopes) {
      b.onclick = () => {
        this.all = b.dataset.all === "1";
        this.load(false);
      };
    }
    el("history-file").querySelector("button")!.onclick = () => this.restrict(undefined);
    this.find.oninput = () => {
      clearTimeout(this.timer);
      this.timer = window.setTimeout(() => this.load(false), PAUSE);
    };
    this.panel.addEventListener("keydown", (e) => this.keys(e));
    addMenu((target) => this.menu(target));
    this.setOpen(localStorage.getItem(OPEN) === "1");
  }

  private get scopes(): HTMLButtonElement[] {
    return [...this.panel.querySelectorAll<HTMLButtonElement>("[data-all]")];
  }

  get open(): boolean {
    return !this.panel.hidden;
  }

  /** Nuovo progetto attivo: ogni progetto comincia dalla cronologia completa del branch corrente. */
  enter(): void {
    this.all = false;
    this.of = undefined;
    this.find.value = "";
    this.commits.selected = "";
    this.detail.clear();
    if (this.open) this.load(false);
  }

  /** REQ-270: dopo un cambiamento nel repository l'elenco si rilegge solo se commit, branch o tag sono diversi. */
  async changed(): Promise<void> {
    const root = this.on.root();
    if (!root || !this.open) return;
    const request = ++this.stampRequest;
    const now = await historyStamp(root).catch(() => "");
    if (request !== this.stampRequest || root !== this.on.root() || !this.open || now === this.stamp) return;
    this.load(true, now);
  }

  /** Alt+9 (REQ-260). */
  key(): void {
    if (this.open && this.panel.contains(document.activeElement)) this.close();
    else this.show();
  }

  /** Voce «Mostra cronologia» del menu «Git». */
  show(): void {
    this.setOpen(true);
    this.commits.host.focus();
  }

  /** Icona nella striscia e voce di «Visualizza»: apre o chiude. */
  toggle(): void {
    if (this.open) this.close();
    else this.show();
  }

  private close(): void {
    const inside = this.panel.contains(document.activeElement);
    this.setOpen(false);
    if (inside) this.on.back();
  }

  private setOpen(open: boolean): void {
    if (open === this.open) return;
    this.panel.hidden = !open;
    el("strip-history").classList.toggle("on", open);
    localStorage.setItem(OPEN, open ? "1" : "0");
    if (open) return this.load(false);
    clearTimeout(this.timer);
    this.commits.close();
    this.commits.selected = "";
    this.detail.clear();
  }

  /** Apre il pannello sulla cronologia di un file o di una cartella, o su quella completa. */
  private restrict(of?: { path: string; folder: boolean }): void {
    this.of = of;
    this.find.value = "";
    this.commits.selected = "";
    this.detail.clear();
    if (this.open) this.load(false);
    else this.setOpen(true);
    this.commits.host.focus();
  }

  private load(keep: boolean, stamp?: string): void {
    clearTimeout(this.timer);
    const root = this.on.root();
    for (const b of this.scopes) b.classList.toggle("on", this.all === (b.dataset.all === "1"));
    const file = el("history-file");
    file.hidden = !this.of;
    file.title = file.querySelector("span")!.textContent = this.of ? `${this.of.folder ? "Cartella" : "File"}: ${this.of.path}` : "";
    if (!root) return this.commits.close();
    // Letta prima dell'elenco: un commit arrivato nel mezzo lo farà rileggere.
    const request = ++this.stampRequest;
    if (stamp !== undefined) this.stamp = stamp;
    else void historyStamp(root).then((s) => { if (request === this.stampRequest && root === this.on.root()) this.stamp = s; }, () => {});
    this.commits.open(root, { all: this.all, path: this.of?.path ?? null, folder: !!this.of?.folder, text: this.find.value }, keep);
  }

  private async chosen(c?: CommitRow): Promise<void> {
    if (!c) return this.detail.clear();
    const shown = await this.showDetails(c.hash);
    // REQ-268: nella cronologia di un file si vede subito il suo confronto.
    const i = shown && c.path ? shown.files.findIndex((f) => f.path === c.path) : -1;
    if (i >= 0) this.detail.choose(i, true);
  }

  private async showDetails(hash: string) {
    const root = this.on.root();
    return root ? this.detail.show(root, hash) : undefined;
  }

  private async diff(d: Details, c: Change, disk = false): Promise<void> {
    const root = this.on.root();
    if (!root) return;
    if (c.added === null) return this.on.status(`${c.path}: file binario`);
    await this.on.openDiff(root, c, { hash: d.hash, parent: d.parents[0] ?? "", disk });
  }

  private copy(text: string, what: string): void {
    navigator.clipboard.writeText(text).then(() => this.on.status(`${what} copiato`), () => this.on.status("Impossibile copiare negli appunti"));
  }

  /** «Mostra cronologia» nei menu dei file e delle cartelle (REQ-268, REQ-269). */
  item(path: string, folder: boolean): MenuItem {
    const root = this.on.root();
    // Un file rinominato e non ancora committato ha la cronologia del vecchio nome.
    const old = this.on.changes().find((c) => c.path === path)?.oldPath ?? path;
    return {
      label: "Mostra cronologia", disabled: !root, run: () => this.restrict({ path: old, folder }),
      later: root ? historyKnown(root, old).then((yes) => (yes ? {} : { label: `Mostra cronologia (${folder ? "cartella" : "file"} non in Git)`, disabled: true })) : undefined,
    };
  }

  private keys(e: KeyboardEvent): void {
    const { host } = this.commits;
    const at = document.activeElement;
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === "Escape") {
      if (at === this.find && this.find.value) {
        this.find.value = "";
        this.load(false);
      } else this.on.back();
    } else if (e.code === "Tab") {
      // Su Linux Maiusc+Tab arriva senza nome: vale il tasto.
      const stops: Element[] = [this.find, host, this.detail.list];
      const i = stops.indexOf(at!);
      (stops[(i + (e.shiftKey ? stops.length - 1 : 1)) % stops.length] as HTMLElement).focus();
    } else if (e.shiftKey) return;
    else if (at === host || (at === this.find && e.key === "ArrowDown")) {
      if (at === this.find) host.focus();
      if (!this.commits.key(e.key)) return;
    } else if (at !== this.detail.list || !this.detail.key(e.key)) return;
    e.preventDefault();
  }

  private menu(target: Element): MenuItem[] | undefined {
    const root = this.on.root();
    if (!root) return undefined;
    const c = this.commits.commitAt(target);
    if (c) {
      return [
        { label: "Copia codice", run: () => this.copy(c.hash, "Codice") },
        { label: "Copia messaggio", run: () => void historyDetails(root, c.hash).then((d) => this.copy(d.message, "Messaggio"), (e) => this.on.status(String(e))) },
      ];
    }
    const f = this.detail.fileAt(target);
    if (!f) return undefined;
    const { details, change } = f;
    const there = filesExist(root, [change.path]).then(([yes]) => (yes ? {} : { disabled: true, title: "Il file non esiste più su disco" }));
    return [
      { label: "Confronta con il file attuale", disabled: change.kind === "deleted", title: change.kind === "deleted" ? `Il file non c'è nel commit ${short(details.hash)}` : undefined, later: there, run: () => void this.diff(details, change, true) },
      { label: "Apri il file", later: there, run: () => this.on.openFile(change.path) },
      // Il file può non essere più nell'ultimo commit: in questo c'era.
      { label: "Mostra cronologia", separator: true, run: () => this.restrict({ path: change.path, folder: false }) },
    ];
  }
}
