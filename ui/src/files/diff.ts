// Scheda del confronto: il lato «Su disco» è il testo del file, lo stesso della sua scheda, e si modifica (REQ-90).
import { readDoc } from "../api";
import { DiffMode } from "../editor/diffmode";
import { type Editor, toStash } from "../editor/editor";
import { type Sides, lf } from "../editor/split";
import type { Saver } from "./saver";
import { type DiffTab, type FileTab, type Tab, fileName, newFile, readSides } from "./tab";

export interface DiffEvents {
  mounted: () => Tab | undefined;
  /** Vero se la scheda è ancora quella da mostrare. */
  wanted: (t: DiffTab) => boolean;
  capture: () => void;
  mount: (t: DiffTab) => void;
  /** Il file, se è già aperto in una scheda di un progetto qualsiasi. */
  opened: (root: string, path: string) => FileTab | undefined;
  loading: (t: FileTab) => Promise<boolean> | undefined;
  status: (text: string) => void;
}

/** Legge il testo senza domande né messaggi: se non si può, il confronto resta in sola lettura. */
async function load(t: FileTab): Promise<boolean> {
  const d = await readDoc(t.root, t.path).catch(() => undefined);
  if (!d) return false;
  if (t.loaded) return true;
  const stash = toStash(d.text);
  Object.assign(t, { loaded: true, stash, saved: stash.doc, version: d.version, format: d.format, readonly: d.readonly, note: d.note ?? undefined });
  return true;
}

export class DiffPane {
  readonly mode: DiffMode;
  private request = 0;
  /** Confronto mostrato, per ridisegnarlo solo se cambia. */
  private shown?: Sides;

  constructor(private editor: Editor, private saver: Saver, private on: DiffEvents) {
    this.mode = new DiffMode(() => {
      const t = on.mounted();
      if (t?.kind !== "diff" || !this.shown) return;
      const stash = t.file?.live ? editor.stash() : undefined;
      editor.showDiff(this.shown, this.mode.split, undefined, stash && { stash, readonly: t.file!.readonly });
    });
  }

  /** Mostra il confronto; con `refresh` lo ridisegna solo se è cambiato. */
  async show(t: DiffTab, refresh = false): Promise<boolean> {
    const request = ++this.request;
    try {
      if (refresh && t.file) await this.saver.check(t.file);
      const sides = await readSides(t);
      const file = await this.text(t, sides);
      if (request !== this.request || !this.on.wanted(t)) return false;
      const last = this.shown;
      if (this.on.mounted() === t) {
        if (refresh && last && t.file === file && last.path === sides.path && last.before.title === sides.before.title
          && last.before.text === sides.before.text && (file || last.after.text === sides.after.text)) return true;
        this.on.capture();
      }
      t.file = file;
      this.shown = sides;
      this.editor.showDiff(sides, this.mode.split, t.scroll, file && { stash: file.stash!, readonly: file.readonly || !!file.missing });
      if (file) Object.assign(file, { live: true, stash: undefined });
      this.on.mount(t);
      return true;
    } catch (e) {
      if (request === this.request && this.on.wanted(t)) this.on.status(`${t.path}: ${e}`);
      return false;
    }
  }

  /** Prima che la scheda passi a un altro file: il testo si salva o, se non si può, `keep` lo tiene nella sua scheda. */
  async release(t: DiffTab, keep: (f: FileTab) => void): Promise<void> {
    if (this.on.mounted() === t) {
      this.on.capture();
      this.editor.clear();
    }
    const f = t.file;
    if (f) await this.saver.save(f);
    if (!f || t.file !== f) return;
    if (this.saver.dirty(f)) {
      keep(f);
      this.on.status(`${fileName(f.path)} non è stato salvato: il testo resta nella sua scheda`);
    }
    t.file = undefined;
  }

  /** Testo da modificare; assente se quel lato non è su disco o non è ciò che l'editor scriverebbe (collegamenti, file enormi). */
  private async text(t: DiffTab, { after }: Sides): Promise<FileTab | undefined> {
    if (t.commit && !t.commit.disk) return undefined;
    const mine = t.file?.root === t.root && t.file.path === t.path ? t.file : undefined;
    if (mine && this.saver.dirty(mine)) return mine;
    if (after.text === null) return undefined;
    const file = this.on.opened(t.root, t.path) ?? mine ?? newFile(t.root, t.path);
    await this.on.loading(file);
    if (file.loaded) return file;
    return (await load(file)) && this.saver.doc(file).eq(toStash(lf(after.text)).doc) ? file : undefined;
  }
}
