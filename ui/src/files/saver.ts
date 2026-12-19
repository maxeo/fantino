// Salvataggio automatico e controllo del disco. Il core rifiuta di scrivere su una versione mai letta.
import type { Text } from "@codemirror/state";
import { fileStamp, fileVersion, readDoc, saveFile } from "../api";
import { type Editor, toStash } from "../editor/editor";
import { BINARY, mountFile } from "./load";
import type { FileTab } from "./tab";

/** Pausa nella digitazione dopo cui si salva. */
const PAUSE = 2000;

/** `auto`: salvataggio normale; `mine`: «Salva il mio testo»; `recreate`: «Ricrea il file». */
export type Mode = "auto" | "mine" | "recreate";

export class Saver {
  /** Finisce quando Fantino ha spostato o eliminato i file: fino ad allora le schede non si confrontano con il disco. */
  held = Promise.resolve();

  constructor(private editor: Editor, private changed: (tab: FileTab) => void, private gone: (tab: FileTab) => void) {}

  doc(tab: FileTab): Text {
    return tab.live ? this.editor.doc : tab.stash!.doc;
  }

  /** Testo diverso da quello su disco. */
  dirty(tab: FileTab): boolean {
    return tab.loaded && !!tab.saved && !this.doc(tab).eq(tab.saved);
  }

  /** Salva dopo la pausa nella digitazione. */
  schedule(tab: FileTab): void {
    clearTimeout(tab.timer);
    tab.timer = window.setTimeout(() => void this.save(tab), PAUSE);
  }

  private run<T>(tab: FileTab, op: () => Promise<T>): Promise<T> {
    const next = tab.queue.then(op, op);
    tab.queue = next.catch(() => undefined);
    return next;
  }

  /** Esegue `work`, che sposta o elimina i file delle schede, a operazioni ferme: quelle chieste intanto aspettano. */
  async still<T>(tabs: FileTab[], work: () => Promise<T>): Promise<T> {
    let free = () => {};
    const held = this.held = new Promise<void>((ok) => (free = ok));
    try {
      await Promise.all(tabs.map((t) => new Promise<void>((ready) => void this.run(t, () => {
        ready();
        return held;
      }))));
      return await work();
    } finally {
      free();
    }
  }

  /** Vero se alla fine il testo della scheda è quello su disco. */
  save(tab: FileTab, mode: Mode = "auto"): Promise<boolean> {
    clearTimeout(tab.timer);
    const choice = tab.problem;
    return this.run(tab, async () => {
      if (!tab.loaded || tab.readonly || tab.missing) return !this.dirty(tab);
      const p = tab.problem;
      if (mode !== "auto" && p !== choice) return false;
      if (!this.dirty(tab) && mode === "auto") {
        if (p?.kind === "failed") this.set(tab, undefined);
        else if (p && tab.live) void this.check(tab);
        return true;
      }
      // Con il file cambiato o eliminato su disco si salva solo per scelta esplicita.
      if (mode === "auto" && (p?.kind === "changed" || p?.kind === "deleted")) return false;
      const doc = this.doc(tab);
      const base = mode === "recreate" ? null : mode === "mine" && p?.kind === "changed" ? p.version : tab.version;
      try {
        const r = await saveFile(tab.root, tab.path, doc.toString(), base, tab.format);
        if (r.kind === "saved") {
          tab.version = r.version;
          tab.saved = doc;
          this.set(tab, undefined);
        } else this.set(tab, r.kind === "changed" ? { kind: "changed", version: r.version } : { kind: "deleted" });
      } catch (e) {
        this.set(tab, { kind: "failed", reason: String(e) });
      }
      return !tab.problem && !this.dirty(tab);
    });
  }

  /** Confronta la scheda con il disco. `gone`: il file non c'è più e la scheda non ha testo da salvare. */
  check(tab: FileTab): Promise<void> {
    return this.run(tab, async () => {
      if (!tab.loaded) return;
      const now = await (tab.binary ? fileStamp : fileVersion)(tab.root, tab.path).catch(() => undefined);
      if (now === undefined) return;
      if (tab.binary) return this.recheck(tab, now);
      const p = tab.problem;
      if (now === null) {
        if (!this.dirty(tab)) this.gone(tab);
        else if (p?.kind !== "deleted") this.set(tab, { kind: "deleted" });
        return;
      }
      if (now === tab.version) {
        // Il disco è tornato alla versione della scheda.
        if (!tab.missing && (p?.kind === "changed" || p?.kind === "deleted")) {
          this.set(tab, undefined);
          if (this.dirty(tab)) this.schedule(tab);
        }
        return;
      }
      if (p?.kind === "changed" && p.version === now && this.dirty(tab)) return;
      if (this.dirty(tab) || !tab.live) {
        if (this.dirty(tab)) this.set(tab, { kind: "changed", version: now });
        return;
      }
      await this.reload(tab);
    });
  }

  /** Scheda di un file che non si mostrava come testo: se è cambiato, o non si riusciva a leggere, si riprova; se ora è
   * testo, la scheda mostra il testo. */
  private async recheck(tab: FileTab, now: string | null): Promise<void> {
    if (now === null) return this.gone(tab);
    if (now === tab.version && tab.binary === BINARY) return;
    tab.version = now;
    const d = await readDoc(tab.root, tab.path, false, !!tab.confined).catch(() => undefined);
    if (!d || !tab.binary) return this.editor.info.refresh(tab.root, tab.path);
    tab.real = d.real;
    // Mostrata proprio questa scheda, e non un confronto dello stesso file.
    const [only, more] = this.editor.info.shown;
    const shown = !more && !!only?.reason && this.editor.info.shows(tab.root, tab.path);
    const stash = toStash(d.text);
    Object.assign(tab, { binary: undefined, live: false, stash, saved: stash.doc, version: d.version, format: d.format, readonly: d.readonly, note: d.note ?? undefined });
    if (shown) mountFile(this.editor, tab);
    this.changed(tab);
  }

  /** «Ricarica dal disco»: il testo della scheda diventa quello del file. */
  reloadNow(tab: FileTab): Promise<void> {
    const requested = this.doc(tab);
    return this.run(tab, () => this.reload(tab, requested));
  }

  /** REQ-225: il testo della scheda non vale più; se non è mostrata il file si rilegge quando lo sarà. */
  discarded(tab: FileTab): Promise<void> {
    clearTimeout(tab.timer);
    const requested = this.doc(tab);
    return this.run(tab, async () => {
      if (!tab.loaded || this.doc(tab) !== requested) return;
      if (tab.live) return this.reload(tab, requested);
      if (!this.dirty(tab)) return; // Al ritorno check aggiorna la scheda conservando la cronologia.
      Object.assign(tab, { loaded: false, stash: undefined, saved: undefined });
      this.set(tab, undefined);
    });
  }

  private async reload(tab: FileTab, requested?: Text): Promise<void> {
    const d = await readDoc(tab.root, tab.path, tab.readonly && !!tab.note, !!tab.confined).catch(() => undefined);
    if (!d) return;
    tab.real = d.real;
    // Nel frattempo si può aver digitato o cambiato scheda: in quel caso non si tocca il testo.
    if (!tab.live || tab.missing) return;
    if (requested && requested !== this.doc(tab)) return;
    if (!requested && this.dirty(tab)) {
      this.set(tab, { kind: "changed", version: d.version });
      return;
    }
    this.editor.replace(d.text);
    this.editor.setReadonly(d.readonly);
    Object.assign(tab, { version: d.version, saved: this.editor.doc, format: d.format, readonly: d.readonly, note: d.note ?? undefined });
    this.set(tab, undefined);
  }

  private set(tab: FileTab, problem: FileTab["problem"]): void {
    tab.problem = problem;
    this.changed(tab);
  }
}
