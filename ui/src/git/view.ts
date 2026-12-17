// Il lato Git della finestra per il progetto attivo: area del commit, barra delle operazioni di altri programmi
// (REQ-198), numeri sulla scheda (REQ-233), menu del branch (REQ-234) e menu «Git» (REQ-302), scorciatoie.
import { type Change, type Status, el } from "../api";
import { CommitBox } from "../changes/commitbox";
import type { ChangesList } from "../changes/list";
import { type MenuItem, hidePanel, openMenu } from "../menu/context";
import type { Tabs } from "../projects/tabs";
import { paintAlert } from "./alert";
import { BUSY, operationText } from "./api";
import { runCommit } from "./commit";
import { busy, busyRoots, paintOp, setupOps } from "./ops";
import { setupPrompts } from "./prompt";
import { startPush } from "./push";

export interface GitViewEvents {
  /** Progetto attivo, assente senza progetto o se non esiste più su disco. */
  repo: () => { root: string; name: string; path: string } | undefined;
  status: () => Status;
  /** Perché lo stato Git non si legge: progetto non sotto Git, Git che non si trova (REQ-200). */
  problem: () => string | undefined;
  list: ChangesList;
  tabs: Tabs;
  save: (paths: string[]) => Promise<{ written: Map<string, string>; failed: string[] }>;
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
  private menuAt?: HTMLElement;

  constructor(private on: GitViewEvents) {
    this.box = new CommitBox(() => void this.commit());
    setupOps({ root: () => on.repo()?.root, changed: () => this.paint() });
    void setupPrompts();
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
    if (!git) return;
    this.box.setRunning(this.committing.has(r.root));
    this.box.update({ branch: s.branch, detached: s.detached, ...this.on.list.counts(), blocked: this.commitBlock() });
  }

  /** Voci del menu del branch e del menu «Git», senza quelle dei blocchi successivi. */
  items(): MenuItem[] {
    const push = this.pushBlock();
    const commit = this.commitBlock() ?? this.notGit();
    return [
      { label: "Push...", keys: "Ctrl+Shift+K", disabled: !!push, title: push, run: () => void this.push() },
      { label: "Commit...", keys: "Ctrl+K", disabled: !!commit, title: commit, run: () => void this.focusMessage() },
    ];
  }

  /** Clic sul branch della scheda attiva: il menu si apre sotto, un altro clic lo chiude. */
  branchMenu(at: HTMLElement): void {
    if (this.menuAt === at && document.querySelector("#menu:popover-open")) return hidePanel();
    this.menuAt = at;
    openMenu(at, at, this.items(), () => (this.menuAt = undefined));
  }

  /** Ctrl+K e Ctrl+Shift+K; vero se il tasto è stato usato. Senza Git non hanno effetto (REQ-200). */
  key(e: KeyboardEvent): boolean {
    const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;
    if (!ctrl || e.code !== "KeyK") return false;
    if (this.notGit()) return true;
    if (e.shiftKey) {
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

  private async push(): Promise<void> {
    const r = this.on.repo();
    if (!r || this.pushBlock()) return;
    this.planning.add(r.root);
    this.paint();
    try {
      await startPush(r.root, r.name, this.events(r));
    } finally {
      this.planning.delete(r.root);
      this.paint();
    }
  }

  private events(r: { root: string; path: string; name: string }) {
    const active = () => this.on.repo()?.path === r.path;
    return {
      active,
      status: (text: string) => this.on.say(active() ? text : r.name + " - " + text),
      refresh: async () => {
        if (active()) await this.on.refresh().catch((e) => this.on.say("Aggiornamento non riuscito - " + String(e)));
      },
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
