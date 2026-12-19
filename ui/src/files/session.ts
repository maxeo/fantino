// Schede dei file di ogni progetto: apertura, chiusura, salvataggio e ritorno al progetto.
import type { EditorView } from "@codemirror/view";
import { type Change, type Recent, el, filesExist, fullPath } from "../api";
import { closing, confirm } from "../dialogs/confirm";
import { Editor, addFileExtension } from "../editor/editor";
import type { TextPosition } from "../editor/setup";
import { type Done, type Move, inside, movedPath, relocateEntries, removeEntries } from "../explorer/entryapi";
import { short } from "../history/api";
import { type MenuItem, addMenu } from "../menu/context";
import { VisitedPositions } from "../nav/history";
import { DiffPane } from "./diff";
import { checkOpen, deletionConsent, follow, prepareDiscard } from "./follow";
import { leaveProjects, leaveWindow, savedText, unsavedGroups } from "./leaving";
import { loadTab, mountFile } from "./load";
import { drawNotice } from "./notice";
import { Saver } from "./saver";
import { storeTabs, storedTabs } from "./stored";
import { TabBar, tabMenu } from "./tabbar";
import { type AgentSides, type Closed, type CommitRef, type DiffTab, type FileTab, type Session, type Tab, fileName, fileTabs, line, newFile, readonlyReason, reason, textOf, texts } from "./tab";

export interface FilesEvents {
  shown: (t: Tab | undefined, restoring?: boolean) => void;
  status: (text: string) => void;
  history: (path: string) => MenuItem;
}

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
  private loading = new WeakMap<FileTab, Promise<boolean>>();
  private diff: DiffPane;
  readonly visited = new VisitedPositions(() => this.s?.project, (text) => this.on.status(text));

  constructor(private on: FilesEvents) {
    this.editor = new Editor(el("editor"), () => this.typed(), () => {
      const t = textOf(this.mounted);
      on.status(t ? readonlyReason(t) : "File in sola lettura");
    }, on.status);
    this.saver = new Saver(this.editor, (t) => { if (this.s && texts(this.s).includes(t)) this.draw(); }, (t) => this.drop(t));
    this.diff = new DiffPane(this.editor, this.saver, {
      mounted: () => this.mounted, wanted: (t) => this.wanted === t && this.s?.active === t,
      capture: () => this.capture(), mount: (t) => (this.mounted = t),
      opened: (root, path) => this.opened(root, path),
      loading: (t) => this.loading.get(t), status: on.status,
    });
    this.bar = new TabBar(el("filetabs"), { activate: (t) => void this.activate(t).then(() => { if (this.mounted === t) this.editor.focus(); }), close: (t) => void closing(() => this.close(t)) });
    addFileExtension((path) => this.visited.observe(path));
    addMenu((target) => this.menu(target));
  }

  get active(): Tab | undefined { return this.s?.active; }

  private get everyTab(): Tab[] { return [...this.sessions.values()].flatMap((s) => s.tabs); }
  /** Di un file c'è un solo testo, anche se è aperto da più progetti. */
  private opened(root: string, path: string): FileTab | undefined { return this.everyTab.map(textOf).find((t) => t?.root === root && t.path === path); }
  /** Testi dei file di un progetto, anche quelli aperti nel confronto di un altro. */
  private textsOf({ project: { root } }: Session): FileTab[] { return [...new Set(this.everyTab.map(textOf).filter((t) => !!t))].filter((t) => t.root === root); }
  private elsewhere(f: FileTab, t?: Tab): boolean { return this.everyTab.some((x) => x !== t && textOf(x) === f); }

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
      const st = storedTabs(project.path);
      const tabs = (st?.files ?? []).map((p) => this.opened(project.root, p) ?? newFile(project.root, p));
      s = { project, tabs, active: tabs.find((t) => t.path === st?.active) ?? tabs[0], closed: [] };
      this.sessions.set(project.path, s);
    }
    if (missing) {
      const all = texts(s);
      for (const t of all) if (!this.saver.dirty(t)) clearTimeout(t.timer);
      s.tabs = all.filter((t) => this.saver.dirty(t));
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
    for (const t of texts(s)) if (t !== textOf(a) && this.saver.dirty(t)) void this.saver.check(t);
    void this.checkGone();
  }

  /** Apre un file del progetto attivo, o ne attiva la scheda. */
  async open(path: string, line?: number | TextPosition, endLine?: number, back?: Closed, replay = false): Promise<void> {
    const s = this.s;
    if (!s || this.missing) return;
    const visit = this.visit;
    const request = ++this.request;
    const started = performance.now();
    const find = () => fileTabs(s).find((t) => t.path === path);
    let t = find();
    if (!t) {
      // Il confronto può avere già il testo di questo file, anche non salvato.
      const n = this.opened(s.project.root, path) ?? newFile(s.project.root, path);
      if (!n.loaded && !(await loadTab(n, this.on.status)) || visit !== this.visit) return;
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
    await this.activate(t, line, endLine, false, replay);
    if (this.s !== s || this.mounted !== t) return;
    this.on.status(`Aperto in ${Math.round(performance.now() - started)} ms`);
    this.editor.focus();
  }

  /** Confronto con l'ultimo commit, o di `commit`, o chiesto da un agente: c'è al massimo una scheda del confronto per progetto. */
  async openDiff(root: string, change: Change, project?: string, commit?: CommitRef, line?: number, agent?: AgentSides): Promise<void> {
    const s = this.s;
    if (!s || this.missing) return;
    let t = s.tabs.find((x): x is DiffTab => x.kind === "diff");
    // Scegliendo di nuovo il confronto mostrato il testo resta dov'è e si aggiorna solo se è cambiato.
    const same = !!t && !agent && !t.agent && this.mounted === t && t.root === root && t.path === change.path && t.commit?.hash === commit?.hash && t.commit?.parent === commit?.parent && t.commit?.disk === commit?.disk;
    const next = { root, path: change.path, change, project, commit, agent, scroll: undefined };
    if (!t) s.tabs.push((t = { kind: "diff", ...next }));
    else if (same) Object.assign(t, next);
    else await this.diff.change(t, next, (f) => { if (s.tabs.includes(t!) && !this.elsewhere(f, t)) s.tabs.push(f); });
    if (this.s !== s || t.change !== change) return;
    await this.activate(t);
    if (same) await this.diff.show(t, true);
    if (line && this.mounted === t && t.change === change) this.editor.goTo(line);
    if (!agent && this.mounted === t && t.change === change && t.commit === commit) this.on.status(!commit ? "Differenze rispetto all'ultimo commit" : `Differenze ${commit.disk ? "rispetto al" : "nel"} commit ${short(commit.hash)}`);
  }

  async activate(t: Tab, line?: number | TextPosition, endLine?: number, restoring = false, replay = false): Promise<void> {
    const s = this.s;
    if (!s || !s.tabs.includes(t)) return;
    const request = ++this.request;
    this.wanted = t;
    if (this.mounted === t) {
      this.draw();
      if (line) {
        if (!replay) this.remember();
        this.editor.goTo(line, endLine);
        if (!replay) this.remember();
      }
      this.on.shown(t);
      return;
    }
    const prev = s.active;
    this.capture(replay);
    // Mentre si legge il file nessun testo resta modificabile nell'editor.
    if (t.kind === "diff" || !t.loaded) this.editor.clear();
    // Cambiando scheda il testo della precedente si salva.
    const left = textOf(prev);
    if (left) void this.saver.save(left);
    s.active = t;
    this.draw();
    if (t.kind === "file") {
      if (!t.loaded && !(await this.loadOnce(t))) {
        if (s.tabs.includes(t)) void this.remove(s, t);
        return;
      }
      if (this.mounted === t || this.wanted !== t || this.s !== s || !s.tabs.includes(t)) return;
      mountFile(this.editor, t);
      this.mounted = t;
      const checked = this.saver.check(t);
      if (typeof line === "object") await checked;
      if (request !== this.request || this.mounted !== t) return;
      if (line) this.editor.goTo(line, endLine);
    } else if (!(await this.diff.show(t)) || this.wanted !== t) return;
    this.draw();
    this.persist();
    if (!replay && !restoring) this.remember();
    this.on.shown(t, restoring);
  }

  private async close(t: Tab): Promise<void> {
    const s = this.s;
    if (!s || !s.tabs.includes(t)) return;
    const f = textOf(t);
    if (f) {
      await this.saver.save(f);
      if (this.saver.dirty(f) && !this.elsewhere(f, t) && !(await confirm({ title: `${fileName(t.path)} non è stato salvato: ${reason(f.problem)}`, ok: "Chiudi senza salvare" }))) return;
    }
    const at = s.tabs.indexOf(t);
    if (at < 0) return;
    void this.remove(s, t);
    if (t.kind === "file") s.closed.push({ path: t.path, at, scroll: t.scroll, selection: t.stash?.selection });
  }

  /** Editor del file mostrato; assente senza file o con la sola anteprima. */
  get view(): EditorView | undefined {
    return this.mounted && !this.editor.current.dom.closest("[hidden]") ? this.editor.current : undefined;
  }

  /** Testo delle schede non salvate o mostrate, come lo vede l'utente (REQ-515); escluse quelle con una nota (REQ-535). */
  tabTexts(): Map<string, string> {
    return new Map(this.s ? this.textsOf(this.s).filter((t) => !t.note && (this.saver.dirty(t) || t === this.mounted && t.live)).map((t) => [t.path, this.saver.doc(t).toString()]) : []);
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

  /** Senza `keep` si chiudono tutte; resta aperta quella di cui si annulla la conferma. */
  private async closeOthers(keep?: Tab): Promise<void> {
    for (const t of [...(this.s?.tabs ?? [])]) if (t !== keep) await this.close(t);
    if (keep) await this.activate(keep);
  }

  /** Salva il testo delle schede del progetto attivo: cambio di progetto, finestra non più attiva. */
  async saveCurrent(): Promise<void> {
    if (this.s) await Promise.all(texts(this.s).map((t) => this.saver.save(t)));
  }

  /** REQ-195: prima del commit si salvano i file scelti, prima del pull tutti (`paths` assente); restituisce quelli
   * scritti e quelli rimasti, con il motivo. */
  async saveFiles(paths?: string[]): Promise<{ written: Map<string, string>; failed: string[] }> {
    const want = paths && new Set(paths);
    const tabs = this.s && !this.missing ? this.textsOf(this.s).filter((t) => (!want || want.has(t.path)) && this.saver.dirty(t)) : [];
    const ok = await Promise.all(tabs.map((t) => this.saver.save(t)));
    return { written: new Map(tabs.filter((_, i) => ok[i]).map((t) => [t.path, t.version!])), failed: tabs.filter((_, i) => !ok[i]).map(line) };
  }

  /** Ctrl+S: salva subito ogni file con testo non salvato e dice com'è andata. */
  async saveAll(): Promise<string> {
    const all = [...new Set([...this.sessions.values()].flatMap(texts))].filter((t) => this.saver.dirty(t));
    const ok = await Promise.all(all.map((t) => this.saver.save(t)));
    return savedText(ok.filter(Boolean).length, ok.length);
  }

  /** Progetto di cui una scheda ha testo non salvato, anche se il progetto non esiste più su disco (REQ-30). */
  keeps(path: string): Recent | undefined {
    const s = this.sessions.get(path);
    return s && texts(s).some((t) => this.saver.dirty(t)) ? s.project : undefined;
  }

  async canCloseProject(projects: Recent[]): Promise<boolean> {
    return leaveProjects(projects, await unsavedGroups(projects.map((p) => this.sessions.get(p.path)), this.saver));
  }

  /** Si scarta la sessione solo quando anche il progetto successivo è pronto. */
  forgetProject(path: string): void {
    this.visited.forget(path);
    const s = this.sessions.get(path);
    if (s) {
      this.sessions.delete(path);
      for (const t of texts(s)) if (!this.elsewhere(t)) clearTimeout(t.timer);
      if (this.s === s) {
        this.capture(true);
        this.s = undefined;
        this.editor.clear();
        this.draw();
      }
    }
    storeTabs(path);
  }

  /** Chiusura della finestra: vero se si può chiudere. */
  async closeWindow(): Promise<boolean> {
    return leaveWindow(await unsavedGroups(this.sessions.values(), this.saver));
  }

  /** Un file è cambiato su disco: si controllano la scheda mostrata e, se cambia l'elenco, l'esistenza delle altre. */
  async diskChanged(structure: boolean, changes?: Change[]): Promise<void> {
    const diff = this.s?.tabs.find((t): t is DiffTab => t.kind === "diff");
    if (changes && diff && !diff.commit && diff.root === this.s?.project.root) {
      // Dopo un commit un file aggiunto o rinominato ha una nuova base.
      diff.change = changes.find((c) => c.path === diff.path) ?? { ...diff.change, kind: "modified", oldPath: null };
    }
    const a = this.mounted;
    if (a?.kind === "file") await this.saver.check(a);
    else if (a?.kind === "diff") await this.diff.show(a, true);
    if (this.s) {
      for (const t of texts(this.s)) {
        if (t !== textOf(a) && this.saver.dirty(t)) void this.saver.check(t);
      }
    }
    if (structure) await this.checkGone();
  }

  /** REQ-225: le modifiche sono state scartate; la scheda prende il testo ripristinato o, se il file non c'è più, si chiude. */
  prepareDiscard(c: Change) { return prepareDiscard(this.s!, this.everyTab, this.saver, c, (s, t) => void this.remove(s, t)); }

  /** Salva ciò che si può e restituisce i file del progetto attivo con testo rimasto non salvato. */
  async locked(): Promise<string[]> {
    await this.saveFiles();
    return this.s ? this.textsOf(this.s).filter((t) => this.saver.dirty(t)).map((t) => t.path) : [];
  }

  deletionConsent() { return deletionConsent(this.textsOf(this.s!), this.saver); }
  private async hold(work: (s: Session, locked: string[]) => Promise<Done>): Promise<Done> {
    const s = this.s!;
    const locked = await this.locked();
    const held = this.textsOf(s);
    await Promise.all(held.map((t) => this.loading.get(t)));
    return this.saver.still(held, () => work(s, locked));
  }
  /** Rinomina o sposta file e cartelle; le loro schede li seguono con testo, posizione e cronologia (REQ-288). */
  relocate(moves: Move[]): Promise<Done> {
    return this.hold(async (s, locked) => {
      const { root } = s.project;
      checkOpen(s, moves);
      const done = await relocateEntries(root, moves, this.textsOf(s).map((t) => t.path), locked);
      const shown = this.mounted;
      const again = shown?.root === root && moves.some((m) => inside(shown.path, m.from));
      if (again) {
        // Colori ed estensioni dell'editor dipendono dal nome: il testo si rimonta.
        this.capture();
        this.editor.clear();
      }
      for (const t of new Set([...this.everyTab, ...this.textsOf(s)])) if (t.root === root) follow(t, moves, done.followed);
      for (const c of s.closed) c.path = movedPath(c.path, moves) ?? c.path;
      this.draw();
      this.persist(s);
      if (again) await this.activate(shown);
      return done;
    });
  }
  /** Elimina file e cartelle e chiude le loro schede (REQ-284). */
  erase(paths: string[], permanent: boolean, accepts: (t: Tab) => boolean, folderCount?: number): Promise<Done> {
    return this.hold(async (s, locked) => {
      const lost = (path: string) => paths.some((p) => inside(path, p));
      if (this.everyTab.some((t) => t.root === s.project.root && lost(t.path) && !accepts(t))) throw new Error("il testo è cambiato dopo la conferma");
      const done = await removeEntries(s.project.root, paths, permanent, locked, folderCount);
      const gone = s.tabs.filter((t) => t.root === s.project.root && lost(t.path) && accepts(t) && (t.kind === "file" || (t.commit ? t.commit.disk : t.change.kind === "added")));
      // Quella mostrata per ultima: la scheda che prende il suo posto non deve essere da chiudere.
      for (const t of gone.sort((a, b) => Number(a === s.active) - Number(b === s.active))) await this.remove(s, t);
      for (const t of this.everyTab) if (t.root === s.project.root && lost(t.path)) this.detach(t);
      s.closed = s.closed.filter((c) => !lost(c.path));
      return done;
    });
  }

  focus(): void { if (this.mounted) this.editor.focus(); }
  find(replace: boolean): void { if (this.mounted) this.editor.find(replace); }
  selectedText(): string { return this.mounted ? this.editor.selectedText() : ""; }
  /** Testo della scheda di un file, cercata per percorso completo anche nei progetti che lo contengono (REQ-392, REQ-393). */
  tabText(full: string): { text: string; dirty: boolean } | undefined {
    const same = (t: FileTab) => (full.includes("\\") ? fullPath(t.root, t.path).toLowerCase() === full.toLowerCase() : fullPath(t.root, t.path) === full);
    const t = this.everyTab.map(textOf).find((x): x is FileTab => !!x && x.loaded && same(x));
    return t && { text: this.saver.doc(t).toString(), dirty: this.saver.dirty(t) };
  }
  /** Scheda il cui contenuto è davvero mostrato. */
  get shown(): Tab | undefined { return this.mounted; }

  private typed(): void {
    const t = textOf(this.mounted);
    if (!t) return;
    this.saver.schedule(t);
    if (t.problem) this.draw();
  }

  /** Il confronto resta senza il file: non c'è più dove scrivere. */
  private detach(t: Tab): void {
    if (t.kind !== "diff" || !t.file) return;
    clearTimeout(t.file.timer);
    if (this.mounted === t) this.editor.setReadonly(true);
    t.file = undefined;
  }

  private loadOnce(t: FileTab): Promise<boolean> {
    let pending = this.loading.get(t);
    if (!pending) {
      pending = loadTab(t, this.on.status).finally(() => this.loading.delete(t));
      this.loading.set(t, pending);
    }
    return pending;
  }

  /** Il testo della scheda mostrata torna nella scheda. */
  private remember(): void {
    if (this.mounted?.kind === "file" && this.mounted.live && this.view) this.visited.record(this.mounted.path, this.view);
  }

  private capture(replay = false): void {
    const t = this.mounted;
    if (!t) return;
    if (!replay) this.remember();
    if (this.view) t.scroll = this.editor.scroll;
    const f = textOf(t);
    if (f?.live) Object.assign(f, { stash: this.editor.stash(), live: false });
    this.mounted = undefined;
  }

  private async remove(s: Session, t: Tab): Promise<void> {
    const at = s.tabs.indexOf(t);
    let shown: Promise<void> | undefined;
    if (this.wanted === t) this.wanted = undefined;
    if (this.mounted === t) this.capture();
    s.tabs.splice(at, 1);
    const f = textOf(t);
    if (f && !this.elsewhere(f, t)) clearTimeout(f.timer);
    if (s.active === t) {
      s.active = undefined;
      const next = s.tabs[at] ?? s.tabs[at - 1];
      if (s !== this.s) s.active = next;
      else if (next) shown = this.activate(next);
      else {
        this.editor.clear();
        this.on.shown(undefined);
      }
    }
    this.draw();
    this.persist(s);
    await shown;
  }

  private drop(t: FileTab): void {
    const s = this.s;
    for (const x of this.everyTab) if (textOf(x) === t) this.detach(x);
    if (!s?.tabs.includes(t)) return;
    void this.remove(s, t);
    this.on.status(`${fileName(t.path)} è stato eliminato`);
  }

  private async checkGone(): Promise<void> {
    const s = this.s;
    const files = s ? fileTabs(s) : [];
    if (!s || !files.length) return;
    await this.saver.held;
    const paths = files.map((t) => t.path);
    const exist = await filesExist(s.project.root, paths).catch(() => undefined);
    await this.saver.held;
    if (!exist || s !== this.s) return;
    // I messaggi delle schede eliminate devono precedere l'esito del pull.
    await Promise.all(files.map((t, i) => {
      if (exist[i] || t.path !== paths[i] || !s.tabs.includes(t)) return;
      if (t.loaded) return this.saver.check(t);
      this.drop(t);
    }));
  }

  private draw(): void {
    const s = this.s;
    const dirty = (t: Tab) => !!textOf(t) && this.saver.dirty(textOf(t)!);
    this.bar.draw(s?.tabs ?? [], s?.active, dirty);
    this.diff.mode.show(s?.active?.kind === "diff" && this.mounted === s.active);
    const a = this.mounted === s?.active ? textOf(s?.active) : undefined;
    drawNotice(el("notice"), a, !!a && dirty(a), {
      retry: () => a && void this.saver.save(a),
      reload: () => a && void this.saver.reloadNow(a),
      mine: () => a && void this.saver.save(a, "mine"),
      recreate: () => a && void this.saver.save(a, "recreate"),
    });
  }

  private persist(s = this.s): void {
    if (!s) return;
    storeTabs(s.project.path, { files: fileTabs(s).map((t) => t.path), active: s.active?.kind === "file" ? s.active.path : null });
  }

  private menu(target: Element): MenuItem[] | undefined {
    const box = target.closest(".ftab");
    const t = box && this.bar.tabOf.get(box);
    if (!t || !this.s) return undefined;
    return tabMenu(t, {
      history: t.root === this.s.project.root ? this.on.history(t.path) : undefined,
      missing: this.missing, alone: this.s.tabs.length < 2, status: this.on.status,
      close: () => void closing(() => this.close(t)), others: () => void closing(() => this.closeOthers(t)), all: () => void closing(() => this.closeOthers()),
    });
  }
}
