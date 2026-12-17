// Schede dei file di ogni progetto: apertura, chiusura, salvataggio e ritorno al progetto.
import type { EditorSelection } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { type Change, type Doc, type ReadError, type Recent, el, filesExist, copyPath, readDoc, showInFolder } from "../api";
import { closing, confirm } from "../dialogs/confirm";
import type { Sides } from "../editor/split";
import { DiffMode } from "../editor/diffmode";
import { Editor, type Scroll, toStash } from "../editor/editor";
import { type MenuItem, addMenu } from "../menu/context";
import { drawNotice } from "./notice";
import { Saver } from "./saver";
import { TabBar } from "./tabbar";
import { type DiffTab, type FileTab, type Tab, fileName, newFile, readSides, readonlyReason, reason } from "./tab";

/** Schede ritrovate alla riapertura di Fantino. */
const KEY = "schede-file";
interface Stored { files: string[]; active: string | null }

/** Scheda chiusa dall'utente, da riaprire dov'era (REQ-185). */
interface Closed { path: string; at: number; scroll?: Scroll; selection?: EditorSelection }

interface Session { project: Recent; tabs: Tab[]; active?: Tab; closed: Closed[] }

export interface FilesEvents {
  /** Cambia il file mostrato. */
  shown: (t: Tab | undefined, restoring?: boolean) => void;
  status: (text: string) => void;
}

const fileTabs = (s: Session) => s.tabs.filter((t): t is FileTab => t.kind === "file");
const line = (t: FileTab) => `${t.path}: ${reason(t.problem)}`;

export class Files {
  private sessions = new Map<string, Session>();
  private s?: Session;
  private editor: Editor;
  private saver: Saver;
  private bar: TabBar;
  /** Scheda il cui contenuto sta nell'editor. */
  private mounted?: Tab;
  /** Ultima scheda chiesta: le letture arrivate dopo un altro clic si ignorano. */
  private wanted?: Tab;
  private request = 0;
  private visit = 0;
  private missing = false;
  private diffRequest = 0;
  private loading = new WeakMap<FileTab, Promise<boolean>>();
  /** Confronto mostrato, per ridisegnarlo solo se cambia. */
  private diffShown?: Sides;
  private mode: DiffMode;

  constructor(private on: FilesEvents) {
    this.editor = new Editor(el("editor"), () => this.typed(), () => on.status(this.mounted?.kind === "file" ? readonlyReason(this.mounted) : "File in sola lettura"));
    this.saver = new Saver(this.editor, (t) => { if (this.s?.tabs.includes(t)) this.draw(); }, (t) => this.drop(t));
    this.mode = new DiffMode(() => {
      if (this.mounted?.kind === "diff" && this.diffShown) this.editor.showDiff(this.diffShown, this.mode.split);
    });
    this.bar = new TabBar(el("filetabs"), { activate: (t) => void this.activate(t).then(() => { if (this.mounted === t) this.editor.focus(); }), close: (t) => void closing(() => this.close(t)) });
    addMenu((target) => this.menu(target));
  }

  get active(): Tab | undefined { return this.s?.active; }

  /** Passa alle schede di un altro progetto; quelle del progetto lasciato restano in memoria.
   * `missing`: il progetto non esiste più su disco e restano solo le schede con testo non salvato (REQ-30). */
  async enter(project: Recent, missing = false): Promise<void> {
    ++this.visit;
    ++this.request;
    this.wanted = undefined;
    this.capture();
    void this.saveCurrent();
    let s = this.sessions.get(project.path);
    if (!s) {
      const st: Stored | undefined = this.stored()[project.path];
      const tabs = (st?.files ?? []).map((p) => newFile(project.root, p));
      s = { project, tabs, active: tabs.find((t) => t.path === st?.active) ?? tabs[0], closed: [] };
      this.sessions.set(project.path, s);
    }
    if (missing) {
      for (const t of fileTabs(s)) if (!this.saver.dirty(t)) clearTimeout(t.timer);
      s.tabs = s.tabs.filter((t) => t.kind === "file" && this.saver.dirty(t));
      if (!s.tabs.includes(s.active!)) s.active = s.tabs[0];
    }
    this.missing = missing;
    for (const t of fileTabs(s)) t.missing = missing;
    this.s = s;
    this.mounted = undefined;
    this.editor.clear();
    const a = s.active;
    s.active = undefined;
    this.draw();
    if (a) await this.activate(a, undefined, undefined, true);
    else this.on.shown(undefined);
    for (const t of fileTabs(s)) if (t !== a && this.saver.dirty(t)) void this.saver.check(t);
    void this.checkGone();
  }

  /** Apre un file del progetto attivo, o ne attiva la scheda. */
  async open(path: string, line?: number, endLine?: number, back?: Closed): Promise<void> {
    const s = this.s;
    if (!s || this.missing) return;
    const visit = this.visit;
    const request = ++this.request;
    const started = performance.now();
    const find = () => fileTabs(s).find((t) => t.path === path);
    let t = find();
    if (!t) {
      const n = newFile(s.project.root, path);
      if (!(await this.load(n)) || visit !== this.visit) return;
      t = find() ?? n;
      if (t === n) {
        s.tabs.splice(back?.at ?? s.tabs.length, 0, n);
        s.closed = s.closed.filter((c) => c.path !== path);
        n.scroll = back?.scroll;
        // Il file può essersi accorciato: allora il cursore riparte dall'inizio.
        if (n.stash && back?.selection?.ranges.every((r) => r.to <= n.stash!.doc.length)) n.stash.selection = back.selection;
      }
      if (request !== this.request) {
        this.draw();
        this.persist();
        return;
      }
    }
    await this.activate(t, line, endLine);
    if (this.s !== s || this.mounted !== t) return;
    this.on.status(`Aperto in ${Math.round(performance.now() - started)} ms`);
    this.editor.focus();
  }

  /** Confronto con l'ultimo commit: c'è al massimo una scheda «(modifiche)» per progetto. */
  async openDiff(root: string, change: Change, project?: string): Promise<void> {
    const s = this.s;
    if (!s || this.missing) return;
    let t = s.tabs.find((x): x is DiffTab => x.kind === "diff");
    if (t) Object.assign(t, { root, path: change.path, change, project, scroll: undefined });
    else s.tabs.push((t = { kind: "diff", root, path: change.path, change, project, scroll: undefined }));
    if (this.mounted === t) this.mounted = undefined;
    await this.activate(t);
    if (this.mounted === t) this.on.status("Differenze rispetto all'ultimo commit");
  }

  async activate(t: Tab, line?: number, endLine?: number, restoring = false): Promise<void> {
    const s = this.s;
    if (!s || !s.tabs.includes(t)) return;
    ++this.request;
    this.wanted = t;
    if (this.mounted === t) {
      this.draw();
      if (line) this.editor.goTo(line, endLine);
      this.on.shown(t);
      return;
    }
    const prev = s.active;
    this.capture();
    // Mentre si legge il file nessun testo resta modificabile nell'editor.
    if (t.kind === "diff" || !t.loaded) this.editor.clear();
    // Cambiando scheda il testo della precedente si salva.
    if (prev?.kind === "file") void this.saver.save(prev);
    s.active = t;
    this.draw();
    if (t.kind === "file") {
      if (!t.loaded && !(await this.loadOnce(t))) {
        if (s.tabs.includes(t)) this.remove(s, t);
        return;
      }
      if (this.mounted === t || this.wanted !== t || this.s !== s || !s.tabs.includes(t)) return;
      this.editor.showFile(t.path, t.stash!, t.readonly || !!t.missing, t.scroll);
      Object.assign(t, { live: true, stash: undefined });
      this.mounted = t;
      if (line) this.editor.goTo(line, endLine);
      // Il file può essere cambiato mentre la scheda non era mostrata.
      void this.saver.check(t);
    } else if (!(await this.showDiff(t)) || this.wanted !== t) return;
    this.draw();
    this.persist();
    this.on.shown(t, restoring);
  }

  /** Chiude la scheda; il testo non salvato si salva, e se non si può si chiede conferma. */
  private async close(t: Tab): Promise<void> {
    const s = this.s;
    if (!s || !s.tabs.includes(t)) return;
    if (t.kind === "file") {
      await this.saver.save(t);
      if (this.saver.dirty(t) && !(await confirm({ title: `${fileName(t.path)} non è stato salvato: ${reason(t.problem)}`, ok: "Chiudi senza salvare" }))) return;
    }
    const at = s.tabs.indexOf(t);
    if (at < 0) return;
    this.remove(s, t);
    if (t.kind === "file") s.closed.push({ path: t.path, at, scroll: t.scroll, selection: t.stash?.selection });
  }

  /** Editor del file mostrato; assente senza file o con la sola anteprima. */
  get view(): EditorView | undefined {
    return this.mounted && !this.editor.current.dom.closest("[hidden]") ? this.editor.current : undefined;
  }

  get reopenable(): boolean {
    return !!this.s?.closed.length;
  }

  /** REQ-185: riapre l'ultima scheda chiusa nel progetto attivo; ripetendo, quelle prima. */
  async reopen(): Promise<void> {
    const s = this.s;
    if (!s || this.missing) return;
    const c = s.closed.pop();
    if (c) await this.open(c.path, undefined, undefined, c);
    else this.on.status("Nessuna scheda da riaprire");
  }

  async closeActive(): Promise<void> {
    const t = this.active;
    if (t) await closing(() => this.close(t));
  }

  private async closeOthers(keep: Tab): Promise<void> {
    for (const t of [...(this.s?.tabs ?? [])]) if (t !== keep) await this.close(t);
    await this.activate(keep);
  }

  /** Salva il testo delle schede del progetto attivo: cambio di progetto, finestra non più attiva. */
  async saveCurrent(): Promise<void> {
    if (this.s) await Promise.all(fileTabs(this.s).map((t) => this.saver.save(t)));
  }

  /** REQ-195: prima del commit si salvano i file scelti, prima del pull tutti (`paths` assente); restituisce quelli
   * scritti e quelli rimasti, con il motivo. */
  async saveFiles(paths?: string[]): Promise<{ written: Map<string, string>; failed: string[] }> {
    const want = paths && new Set(paths);
    const tabs = this.s && !this.missing ? fileTabs(this.s).filter((t) => (!want || want.has(t.path)) && this.saver.dirty(t)) : [];
    const ok = await Promise.all(tabs.map((t) => this.saver.save(t)));
    return { written: new Map(tabs.filter((_, i) => ok[i]).map((t) => [t.path, t.version!])), failed: tabs.filter((_, i) => !ok[i]).map(line) };
  }

  /** Ctrl+S: salva subito ogni file con testo non salvato e dice com'è andata. */
  async saveAll(): Promise<string> {
    const all = [...this.sessions.values()].flatMap(fileTabs).filter((t) => this.saver.dirty(t));
    const ok = await Promise.all(all.map((t) => this.saver.save(t)));
    const saved = ok.filter(Boolean).length;
    const failed = ok.length - saved;
    const done = saved > 1 ? `Salvati ${saved} file` : "Salvato";
    if (!failed) return done;
    const fail = failed === 1 ? "1 file non salvato" : `${failed} file non salvati`;
    return saved ? `${done}, ${fail}` : fail;
  }

  /** Progetto di cui una scheda ha testo non salvato, anche se il progetto non esiste più su disco (REQ-30). */
  keeps(path: string): Recent | undefined {
    const s = this.sessions.get(path);
    return s && fileTabs(s).some((t) => this.saver.dirty(t)) ? s.project : undefined;
  }

  /** REQ-26, REQ-27, REQ-178: una conferma sola, con tutti i file che si perderebbero. */
  async canCloseProject(projects: Recent[]): Promise<boolean> {
    const groups = [];
    for (const { path, name } of projects) {
      const s = this.sessions.get(path);
      const left = s ? await this.unsaved(s) : [];
      if (left.length) groups.push({ name, items: left.map(line) });
    }
    if (projects.length === 1) {
      const name = projects[0].name;
      if (groups.length) return confirm({ title: `Il progetto ${name} ha file non salvati`, groups: [{ items: groups[0].items }], ok: "Chiudi senza salvare" });
      return confirm({ title: `Chiudere il progetto ${name}?`, ok: "Chiudi" });
    }
    return confirm({ title: `Chiudere gli altri ${projects.length} progetti?`, groups: [{ items: projects.map((p) => p.name) }, ...groups], ok: groups.length ? "Chiudi senza salvare" : "Chiudi" });
  }

  /** Si scarta la sessione solo quando anche il progetto successivo è pronto. */
  forgetProject(path: string): void {
    const s = this.sessions.get(path);
    if (s) {
      for (const t of fileTabs(s)) clearTimeout(t.timer);
      this.sessions.delete(path);
      if (this.s === s) {
        this.capture();
        this.s = undefined;
        this.editor.clear();
        this.draw();
      }
    }
    const st = this.stored();
    delete st[path];
    localStorage.setItem(KEY, JSON.stringify(st));
  }

  /** Chiusura della finestra: vero se si può chiudere. */
  async closeWindow(): Promise<boolean> {
    const all = [...this.sessions.values()];
    await Promise.all(all.map((s) => this.unsaved(s)));
    const left = all.map((s) => fileTabs(s).filter((t) => this.saver.dirty(t)));
    const groups = all.map((s, i) => ({ name: s.project.name, items: left[i].map(line) })).filter((g) => g.items.length);
    return !groups.length || confirm({ title: "Ci sono file non salvati", groups, ok: "Chiudi senza salvare" });
  }

  /** Un file è cambiato su disco: si controllano la scheda mostrata e, se cambia l'elenco, l'esistenza delle altre. */
  async diskChanged(structure: boolean, changes?: Change[]): Promise<void> {
    const diff = this.s?.tabs.find((t): t is DiffTab => t.kind === "diff");
    if (changes && diff && diff.root === this.s?.project.root) {
      // Dopo un commit un file aggiunto o rinominato ha una nuova base.
      diff.change = changes.find((c) => c.path === diff.path) ?? { ...diff.change, kind: "modified", oldPath: null };
    }
    const a = this.mounted;
    if (a?.kind === "file") await this.saver.check(a);
    else if (a?.kind === "diff") await this.showDiff(a, true);
    if (this.s) {
      for (const t of fileTabs(this.s)) {
        if (t !== a && this.saver.dirty(t)) void this.saver.check(t);
      }
    }
    if (structure) await this.checkGone();
  }

  /** REQ-225: le modifiche sono state scartate; la scheda prende il testo ripristinato o, se il file non c'è più, si chiude. */
  prepareDiscard(c: Change) {
    const s = this.s!;
    const matches = (x: Tab) => x.root === s.project.root && x.path === c.path;
    const file = fileTabs(s).find(matches);
    const doc = file?.loaded && this.saver.dirty(file) ? this.saver.doc(file) : undefined;
    return { dirty: !!doc, done: async () => {
      for (const t of s.tabs.filter(matches)) {
        if (!s.tabs.includes(t) || !matches(t)) continue;
        // Durante lo scarto si può continuare a scrivere, anche in una scheda riaperta.
        if (t.kind === "file" && this.saver.dirty(t) && (t !== file || this.saver.doc(t) !== doc)) await this.saver.check(t);
        else if (c.kind === "added" || c.kind === "renamed") this.remove(s, t);
        else if (t.kind === "file" && t.loaded) await this.saver.discarded(t);
      }
    } };
  }

  /** Porta lo stato attivo nel file della scheda attiva. */
  focus(): void {
    if (this.mounted) this.editor.focus();
  }

  find(replace: boolean): void {
    if (this.mounted) this.editor.find(replace);
  }

  selectedText(): string {
    return this.mounted ? this.editor.selectedText() : "";
  }

  private typed(): void {
    const t = this.mounted;
    if (t?.kind !== "file") return;
    this.saver.schedule(t);
    if (t.problem) this.draw();
  }

  private loadOnce(t: FileTab): Promise<boolean> {
    let pending = this.loading.get(t);
    if (!pending) {
      pending = this.load(t).finally(() => this.loading.delete(t));
      this.loading.set(t, pending);
    }
    return pending;
  }

  private async load(t: FileTab, large = false): Promise<boolean> {
    let d: Doc;
    try {
      d = await readDoc(t.root, t.path, large);
    } catch (e) {
      const err = e as ReadError;
      if (err.kind === "large") {
        const mb = (err.size / 1048576).toFixed(1).replace(".", ",");
        const ok = await confirm({ title: `${fileName(t.path)} è molto grande (${mb} MB)`, text: "Aprirlo comunque? Sarà in sola lettura.", ok: "Apri", cancel: "Annulla" });
        return ok && this.load(t, true);
      }
      this.on.status(err.kind === "binary" ? `${t.path}: file binario` : `${t.path}: ${err.kind === "io" ? err.message : String(e)}`);
      return false;
    }
    const stash = toStash(d.text);
    Object.assign(t, { loaded: true, stash, saved: stash.doc, version: d.version, format: d.format, readonly: d.readonly, note: d.note ?? undefined });
    return true;
  }

  /** Mostra il confronto; con `refresh` lo ridisegna solo se i testi sono cambiati. */
  private async showDiff(t: DiffTab, refresh = false): Promise<boolean> {
    const request = ++this.diffRequest;
    try {
      const sides = await readSides(t);
      const last = this.diffShown;
      if (request !== this.diffRequest || this.wanted !== t || this.s?.active !== t) return false;
      if (refresh && this.mounted === t && last && sides.path === last.path && sides.before.title === last.before.title
          && sides.before.text === last.before.text && sides.after.text === last.after.text) return true;
      if (refresh && this.mounted === t) t.scroll = this.editor.scroll;
      this.diffShown = sides;
      this.editor.showDiff(sides, this.mode.split, t.scroll);
      this.mounted = t;
      return true;
    } catch (e) {
      if (request === this.diffRequest && this.s?.active === t) this.on.status(`${t.path}: ${e}`);
      return false;
    }
  }

  /** Il testo della scheda mostrata torna nella scheda. */
  private capture(): void {
    const t = this.mounted;
    if (!t) return;
    this.diffShown = undefined;
    if (this.view) t.scroll = this.editor.scroll;
    if (t.kind === "file" && t.live) Object.assign(t, { stash: this.editor.stash(), live: false });
    this.mounted = undefined;
  }

  private remove(s: Session, t: Tab): void {
    const at = s.tabs.indexOf(t);
    if (this.wanted === t) this.wanted = undefined;
    if (this.mounted === t) this.capture();
    s.tabs.splice(at, 1);
    if (t.kind === "file") clearTimeout(t.timer);
    if (s.active === t) {
      s.active = undefined;
      const next = s.tabs[at] ?? s.tabs[at - 1];
      if (s !== this.s) s.active = next;
      else if (next) void this.activate(next);
      else {
        this.editor.clear();
        this.on.shown(undefined);
      }
    }
    this.draw();
    this.persist(s);
  }

  /** File eliminato su disco da una scheda senza testo da salvare: la scheda si chiude. */
  private drop(t: FileTab): void {
    const s = this.s;
    if (!s?.tabs.includes(t)) return;
    this.remove(s, t);
    this.on.status(`${fileName(t.path)} è stato eliminato`);
  }

  private async checkGone(): Promise<void> {
    const s = this.s;
    const files = s ? fileTabs(s) : [];
    if (!s || !files.length) return;
    const exist = await filesExist(s.project.root, files.map((t) => t.path)).catch(() => undefined);
    if (!exist || s !== this.s) return;
    // I messaggi delle schede eliminate devono precedere l'esito del pull.
    await Promise.all(files.map((t, i) => {
      if (exist[i] || !s.tabs.includes(t)) return;
      if (t.loaded) return this.saver.check(t);
      this.drop(t);
    }));
  }

  /** Prova a salvare e restituisce le schede rimaste con testo non salvato. */
  private async unsaved(s: Session): Promise<FileTab[]> {
    await Promise.all(fileTabs(s).map((t) => this.saver.save(t)));
    return fileTabs(s).filter((t) => this.saver.dirty(t));
  }

  private draw(): void {
    const s = this.s;
    const dirty = (t: Tab) => t.kind === "file" && this.saver.dirty(t);
    this.bar.draw(s?.tabs ?? [], s?.active, dirty);
    this.mode.show(s?.active?.kind === "diff" && this.mounted === s.active);
    const a = s?.active?.kind === "file" && this.mounted === s.active ? s.active : undefined;
    drawNotice(el("notice"), a, !!a && dirty(a), {
      retry: () => a && void this.saver.save(a),
      reload: () => a && void this.saver.reloadNow(a),
      mine: () => a && void this.saver.save(a, "mine"),
      recreate: () => a && void this.saver.save(a, "recreate"),
    });
  }

  private stored(): Record<string, Stored> {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? "{}");
    } catch {
      return {};
    }
  }

  private persist(s = this.s): void {
    if (!s) return;
    const st = this.stored();
    st[s.project.path] = { files: fileTabs(s).map((t) => t.path), active: s.active?.kind === "file" ? s.active.path : null };
    localStorage.setItem(KEY, JSON.stringify(st));
  }

  private menu(target: Element): MenuItem[] | undefined {
    const box = target.closest(".ftab");
    const t = box && this.bar.tabOf.get(box);
    if (!t || !this.s) return undefined;
    const gone = t.kind === "file" ? t.problem?.kind === "deleted" : t.change.kind === "deleted";
    return [
      { label: "Copia percorso", run: () => void copyPath(t.root, t.path).catch((e) => this.on.status(String(e))) },
      { label: "Mostra nella cartella", disabled: gone || this.missing, run: () => void showInFolder(t.root, t.path).catch((e) => this.on.status(String(e))) },
      { label: "Chiudi", keys: "Ctrl+W", separator: true, run: () => void closing(() => this.close(t)) },
      { label: "Chiudi le altre", disabled: this.s.tabs.length < 2, run: () => void closing(() => this.closeOthers(t)) },
    ];
  }
}
