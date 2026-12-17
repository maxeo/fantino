// Il lato Git della finestra per il progetto attivo: area del commit, barra delle operazioni di altri programmi
// (REQ-198), numeri sulla scheda (REQ-233), menu del branch (REQ-234) e menu «Git» (REQ-302), scorciatoie, fetch e pull.
import { type Change, type Status, el } from "../api";
import { CommitBox } from "../changes/commitbox";
import type { ChangesList } from "../changes/list";
import type { MenuItem } from "../menu/context";
import type { Tabs } from "../projects/tabs";
import { blockPull, paintAlert } from "./alert";
import { BUSY, type Target, operationText } from "./api";
import { newBranch, startSwitch } from "./branch";
import { BranchMenu } from "./branches";
import { runCommit } from "./commit";
import { busy, busyRoots, paintOp, setupOps } from "./ops";
import { setupPrompts } from "./prompt";
import { startDiscard } from "./discard";
import { startFetch, startPull } from "./pull";
import { startPush } from "./push";

export interface GitViewEvents {
  /** Progetto attivo, assente senza progetto o se non esiste più su disco. */
  repo: () => { root: string; name: string; path: string } | undefined;
  status: () => Status;
  /** Perché lo stato Git non si legge: progetto non sotto Git, Git che non si trova (REQ-200). */
  problem: () => string | undefined;
  list: ChangesList;
  tabs: Tabs;
  /** Salva il testo delle schede del progetto attivo: dei file `paths` o, senza, di tutti. */
  save: (paths?: string[]) => Promise<{ written: Map<string, string>; failed: string[] }>;
  /** REQ-225: aggiorna le schede di un file appena scartato. */
  discarded: (root: string, c: Change) => Promise<void>;
  say: (text: string) => void;
  refresh: () => Promise<void>;
  /** Apre la colonna sulla vista Modifiche. */
  openChanges: () => Promise<void>;
  changesShown: () => boolean;
}

export class GitView {
  private box: CommitBox;
  /** Progetti con un commit in corso: la loro area del commit è disattivata (REQ-216). */
  private committing = new Set<string>();
  private planning = new Set<string>();
  private branch?: { root: string; name: string };
  private menu: BranchMenu;

  constructor(private on: GitViewEvents) {
    this.box = new CommitBox(() => void this.commit());
    setupOps({ root: () => on.repo()?.root, changed: () => this.paint() });
    void setupPrompts();
    this.menu = new BranchMenu({
      root: () => on.repo()?.root, actions: () => this.items(), blocked: () => this.branchBlock(), go: (to) => void this.switchTo(to),
    });
  }

  /** Nuovo progetto attivo. */
  enter(): void {
    const r = this.on.repo();
    this.box.enter(r?.path ?? "");
    this.branch = undefined;
    paintAlert(r?.root);
    paintOp();
    this.paint();
  }

  /** Stato Git riletto. REQ-220: se il branch cambia mentre si prepara il commit, la barra di stato lo dice. */
  update(): void {
    const r = this.on.repo();
    const s = this.on.status();
    if (r && this.branch?.root === r.root && s.branch && this.branch.name !== s.branch && this.on.changesShown()) {
      this.on.say(`Il branch è cambiato: ora sei su ${s.branch}`);
    }
    this.branch = r && !this.on.problem() ? { root: r.root, name: s.branch } : undefined;
    this.on.tabs.setSync(s);
    this.paint();
  }

  /** Area del commit, barra di REQ-198 e segni di attività sulle schede. */
  paint(): void {
    const r = this.on.repo();
    const s = this.on.status();
    const git = !!r && !this.on.problem();
    const shown = git && this.on.changesShown();
    this.box.show(shown);
    const bar = el("gitbar");
    bar.hidden = !shown || !s.operation;
    bar.textContent = s.operation ? operationText(s.operation) : "";
    this.on.tabs.setBusy(busyRoots());
    blockPull(this.pullBlock());
    if (!git) return;
    this.box.setRunning(this.committing.has(r.root));
    this.box.update({ branch: s.branch, detached: s.detached, ...this.on.list.counts(), blocked: this.commitBlock() });
  }

  /** Voci del menu del branch e del menu «Git», senza quelle dei blocchi successivi. */
  items(): MenuItem[] {
    const pull = this.pullBlock();
    const push = this.pushBlock();
    const fetch = this.fetchBlock();
    const commit = this.commitBlock() ?? this.notGit();
    const branch = this.notGit() ?? this.branchBlock();
    return [
      { label: "Pull", keys: "Ctrl+T", disabled: !!pull, title: pull, run: () => void this.pull() },
      { label: "Push...", keys: "Ctrl+Shift+K", disabled: !!push, title: push, run: () => void this.push() },
      { label: "Fetch", disabled: !!fetch, title: fetch, run: () => void this.fetch() },
      { label: "Commit...", keys: "Ctrl+K", disabled: !!commit, title: commit, run: () => void this.focusMessage() },
      { label: "Nuovo branch...", disabled: !!branch, title: branch, run: () => void this.create() },
    ];
  }

  /** Clic sul branch della scheda attiva: il menu si apre sotto, un altro clic lo chiude. */
  branchMenu(at: HTMLElement): void {
    void this.menu.toggle(at);
  }

  /** Ctrl+K, Ctrl+Shift+K e Ctrl+T; vero se il tasto è stato usato. Senza Git non hanno effetto (REQ-200). */
  key(e: KeyboardEvent): boolean {
    const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;
    const pull = e.code === "KeyT" && !e.shiftKey;
    if (!ctrl || (e.code !== "KeyK" && !pull)) return false;
    if (this.notGit()) return true;
    if (pull) {
      // REQ-237: lo stesso testo del suggerimento nella barra di stato.
      const why = this.pullBlock();
      if (why) this.on.say(why);
      else void this.pull();
    } else if (e.shiftKey) {
      const why = this.pushBlock();
      if (why) this.on.say(why);
      else void this.push();
    } else void this.focusMessage();
    return true;
  }

  /** REQ-211: la colonna si apre sulla vista Modifiche con il cursore nel messaggio. */
  async focusMessage(): Promise<void> {
    await this.on.openChanges();
    this.paint();
    this.box.focus();
  }

  private notGit(): string | undefined {
    return !this.on.repo() ? "Nessun progetto aperto" : this.on.problem();
  }

  private branchBlock(): string | undefined {
    return this.commitBlock() ?? (this.on.status().commit ? undefined : "Il repository non ha ancora commit: fai prima un commit");
  }

  private commitBlock(): string | undefined {
    const s = this.on.status();
    const root = this.on.repo()?.root ?? "";
    return busy(root) || this.committing.has(root) || this.planning.has(root) ? BUSY : s.operation ? operationText(s.operation) : undefined;
  }

  /** Perché il push non si può fare adesso (REQ-198, REQ-242, REQ-246). */
  private pushBlock(): string | undefined {
    const s = this.on.status();
    return this.notGit() ?? this.commitBlock() ?? (s.detached ? "Non sei su un branch" : !s.remotes.length ? "Il repository non ha remoti" : undefined);
  }

  /** REQ-198, REQ-237: perché il pull non si può fare adesso. */
  private pullBlock(): string | undefined {
    const s = this.on.status();
    const local = s.upstream !== null && !s.upstream.includes("/");
    return this.notGit() ?? this.commitBlock() ?? (s.detached ? "Non sei su un branch"
      : !s.remotes.length && !local ? "Il repository non ha remoti"
      : !s.upstream && !s.gone ? `Il branch ${s.branch} non ha un branch remoto: fai prima un push` : undefined);
  }

  /** Il fetch resta disponibile con un'operazione di un altro programma in corso (REQ-198). */
  private fetchBlock(): string | undefined {
    const root = this.on.repo()?.root ?? "";
    return this.notGit() ?? (busy(root) || this.committing.has(root) || this.planning.has(root) ? BUSY
      : !this.on.status().remotes.length ? "Il repository non ha remoti" : undefined);
  }

  /** Anche mentre si salvano i file, prima dell'operazione, gli altri comandi Git restano disattivati. */
  private async plan<T>(root: string, work: () => Promise<T>): Promise<T> {
    this.planning.add(root);
    this.paint();
    try {
      return await work();
    } finally {
      this.planning.delete(root);
      this.paint();
    }
  }

  private async pull(): Promise<void> {
    const r = this.on.repo();
    if (r && !this.pullBlock()) await this.plan(r.root, () => startPull(r.root, r.name, { ...this.events(r), save: () => this.on.save() }));
  }

  private async switchTo(to: Target): Promise<void> {
    const r = this.on.repo();
    if (!r || this.branchBlock()) return;
    const next = await this.plan(r.root, () => startSwitch(r.root, r.name, to, { ...this.events(r), save: () => this.on.save() }));
    if (next && this.on.repo()?.path === r.path) await this.create();
  }

  /** «Nuovo branch...» (REQ-256). */
  private async create(): Promise<void> {
    const r = this.on.repo();
    if (!r || this.branchBlock()) return;
    const status = this.on.status();
    await this.plan(r.root, () => newBranch(r.root, r.name, status, { ...this.events(r), save: () => this.on.save() }));
  }

  /** REQ-192, REQ-198: perché ora non si possono scartare le modifiche. */
  discardBlock(): string | undefined {
    return this.notGit() ?? this.commitBlock();
  }

  /** «Scarta modifiche...» (REQ-223). */
  async discard(c: Change): Promise<void> {
    const r = this.on.repo();
    if (!r || this.discardBlock()) return;
    await this.plan(r.root, () => startDiscard(r.root, r.name, c.path, {
      ...this.events(r), save: this.on.save, done: (x) => this.on.discarded(r.root, x),
      change: (path) => this.on.status().changes.find((x) => x.path === path),
    }));
  }

  private async fetch(): Promise<void> {
    const r = this.on.repo();
    if (!r || this.fetchBlock()) return;
    await startFetch(r.root, r.name, { ...this.events(r), save: async () => ({ failed: [] }) });
  }

  private async push(): Promise<void> {
    const r = this.on.repo();
    if (!r || this.pushBlock()) return;
    if ((await this.plan(r.root, () => startPush(r.root, r.name, this.events(r)))) === "pull") await this.pull();
  }

  private events(r: { root: string; path: string; name: string }) {
    const active = () => this.on.repo()?.path === r.path;
    return {
      active,
      status: (text: string) => this.on.say(active() ? text : r.name + " - " + text),
      refresh: async () => {
        if (active()) await this.on.refresh().catch((e) => this.on.say("Aggiornamento non riuscito - " + String(e)));
      },
      pull: () => void this.pull(),
    };
  }

  private async commit(): Promise<void> {
    const r = this.on.repo();
    const files: Change[] = this.on.list.picked();
    const message = this.box.message.value;
    if (!r || this.notGit() || this.commitBlock() || !files.length || !message.trim()) return;
    this.committing.add(r.root);
    this.paint();
    try {
      await runCommit({ root: r.root, project: r.name, message, files, branch: this.on.status().branch }, {
        save: this.on.save,
        ...this.events(r),
        done: () => this.box.clear(r.path),
      });
    } finally {
      this.committing.delete(r.root);
      this.paint();
    }
  }
}
