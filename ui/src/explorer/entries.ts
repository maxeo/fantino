// Creazione, rinomina, spostamento ed eliminazione di file e cartelle dall'albero (REQ-273 - REQ-296).
import type { Repo } from "../api";
import { confirm } from "../dialogs/confirm";
import type { Files } from "../files/session";
import { showAlert } from "../git/alert";
import { type MenuItem, openMenu } from "../menu/context";
import { type Done, type Move, asEntryError, countEntries, createEntry, inside } from "./entryapi";
import { type Verdict, askEntry } from "./entryform";
import { Names, join, linkedName, nameError, nameOf, parentOf } from "./names";
import type { Entry, Tree } from "./tree";

export interface EntriesEvents {
  repo: () => Repo;
  files: Files;
  tree: Tree;
  refresh: () => Promise<void>;
  /** Porta in vista e sceglie un elemento dell'albero. */
  reveal: (path: string, folder: boolean) => Promise<void>;
  /** `run`: il messaggio si può cliccare. */
  status: (text: string, run?: () => void) => void;
}

const PROJECT = /\.(?:cs|vb|fs)proj$/i;
const SOLUTION = /\.slnx?$/i;
const SAME_TEXT = "Il contenuto dei file non cambia: nomi di classi e riferimenti restano come sono.";

export class Entries {
  constructor(private on: EntriesEvents) {}

  /** Si crea dentro una cartella, un progetto .NET o la radice della vista Cartelle, non su un file o sulla soluzione. */
  private fresh(e: Entry): MenuItem[] {
    return !e.dir || e.key === "sln" ? [] : [
      { label: "Nuovo file...", run: () => void this.create(e, false) },
      { label: "Nuova cartella...", run: () => void this.create(e, true) },
    ];
  }

  /** Voci del menu del clic destro (REQ-273). */
  items(e: Entry): MenuItem[] {
    const fresh = this.fresh(e);
    return [...fresh, ...(e.fixed ? [] : [
      { label: "Rinomina...", keys: "Maiusc+F6", separator: fresh.length > 0, run: () => void this.rename(e) },
      { label: "Sposta...", keys: "F6", run: () => void this.move(e) },
      { label: "Elimina", keys: "Canc", run: () => void this.remove(e) },
    ])];
  }

  /** Alt+Ins, Maiusc+F6, F6 e Canc sulla riga attiva; vero se il tasto è stato usato. */
  key(k: KeyboardEvent): boolean {
    const keys = [k.ctrlKey && "Ctrl", k.altKey && "Alt", k.shiftKey && "Shift", k.metaKey && "Meta", k.key].filter(Boolean).join("+");
    const act = { "Shift+F6": this.rename, F6: this.move, Delete: this.remove }[keys];
    if (!act && keys !== "Alt+Insert") return false;
    const e = this.on.tree.entry();
    if (e && act) {
      if (!e.fixed) void act.call(this, e);
    } else if (e) {
      const row = this.on.tree.activeRow();
      const items = this.fresh(e);
      if (row && items.length) openMenu(row, row, items, () => {}, true);
    }
    return true;
  }

  private async create(e: Entry, folder: boolean): Promise<void> {
    const { root } = this.on.repo().project;
    const names = new Names(root);
    let done!: Done;
    const path = await askEntry<string>({
      title: folder ? "Nuova cartella" : "Nuovo file", text: `in ${join(nameOf(root.replaceAll("\\", "/")), e.folder)}`, ok: "Crea",
      input: { label: "Nome", value: "" },
      check: (text) => names.fresh(e.folder, text),
      run: (to) => this.attempt(folder ? "creare la cartella" : "creare il file", async () => {
        done = await createEntry(root, to, folder, await this.on.files.locked());
      }),
    });
    if (path === undefined || !(await this.refreshed(root))) return;
    await this.on.reveal(path, folder);
    if (!folder) await this.on.files.open(path);
    const { files, dirs } = this.on.repo();
    if (!files.includes(path) && !dirs.includes(path)) this.on.status(`${nameOf(path)} è fuori indice`);
    this.report(root, done);
  }

  private async rename(e: Entry): Promise<void> {
    const names = new Names(this.on.repo().project.root);
    const [dir, name] = [parentOf(e.path), nameOf(e.path)];
    const dot = name.lastIndexOf(".");
    const renamed = (p: string, to: string): Move => ({ from: p, to: join(dir, linkedName(name, to, nameOf(p))) });
    const valid = (to: string) => to !== name && !nameError(to);
    await this.relocate(e, "rinominare", {
      title: "Rinomina", ok: "Rinomina",
      input: { label: "Nome", value: name, select: e.dir || dot < 1 ? name.length : dot },
      check: async (to, linked) => {
        if (to === name) return {};
        const error = to.includes("/") ? "Per cambiare cartella usa Sposta" : nameError(to);
        if (error) return { error };
        return this.verdict(names, [{ from: e.path, to: join(dir, to) }, ...(linked ? e.group.map((p) => renamed(p, to)).filter((m) => m.from !== m.to) : [])]);
      },
      linked: (to) => e.group.map((p) => {
        const next = valid(to) ? nameOf(renamed(p, to).to) : nameOf(p);
        return next === nameOf(p) ? next : `${nameOf(p)} → ${next}`;
      }),
    });
  }

  private async move(e: Entry): Promise<void> {
    const names = new Names(this.on.repo().project.root);
    const from = parentOf(e.path);
    const folders = this.on.tree.folders.filter((d) => d && !(e.dir && inside(d, e.path)));
    const parts = (text: string) => text.split("/").filter((p) => p && p !== ".");
    await this.relocate(e, "spostare", {
      title: `Sposta ${nameOf(e.path)}`, ok: "Sposta",
      input: {
        label: "Nella cartella", value: from, placeholder: "Cartella del progetto",
        suggest: (text) => {
          const t = text.toLowerCase();
          const found = folders.filter((d) => d !== text && d.toLowerCase().includes(t));
          return [...found.filter((d) => d.toLowerCase().startsWith(t)), ...found.filter((d) => !d.toLowerCase().startsWith(t))].slice(0, 50);
        },
      },
      check: async (text, linked) => {
        if (/^([a-z]:|[\\/])/i.test(text) || parts(text).includes("..")) return { error: "La cartella deve essere dentro il progetto" };
        const { dir, missing, error } = await names.walk("", parts(text));
        if (error) return { error };
        if (e.dir && inside(dir, e.path)) return { error: "Una cartella non si può spostare dentro sé stessa" };
        if (dir === from) return { error: "È già in questa cartella" };
        const moves = [e.path, ...(linked ? e.group : [])].map((p) => ({ from: p, to: join(dir, nameOf(p)) }));
        return missing ? { go: moves, hint: "La cartella verrà creata" } : this.verdict(names, moves);
      },
      linked: (text) => e.group.map((p) => join(parts(text).join("/"), nameOf(p))),
    });
  }

  /** Parte comune di rinomina e spostamento. */
  private async relocate(e: Entry, verb: string, form: Omit<Parameters<typeof askEntry<Move[]>>[0], "run">): Promise<void> {
    const { root } = this.on.repo().project;
    let done!: Done;
    const notes = [/\.(?:cs|razor|cshtml)$/i.test(e.path) && !e.dir ? SAME_TEXT : "", this.solutionNote(e)].filter(Boolean);
    const moves = await askEntry({
      ...form, linked: e.group.length ? form.linked : undefined, notes: () => notes,
      run: (go) => this.attempt(verb, async () => {
        done = await this.on.files.relocate(go);
        this.on.tree.moved(go);
      }),
    });
    if (!moves || !(await this.refreshed(root))) return;
    await this.on.reveal(moves[0].to, e.dir);
    this.report(root, done);
  }

  private async verdict(names: Names, moves: Move[]): Promise<Verdict<Move[]>> {
    for (const { from, to } of moves) {
      const same = parentOf(from) === parentOf(to);
      const error = await names.taken(parentOf(to), nameOf(to), same ? nameOf(from) : undefined);
      if (error) return { error };
    }
    return { go: moves };
  }

  private async remove(e: Entry): Promise<void> {
    const { files, tree } = this.on;
    const { root } = this.on.repo().project;
    const name = nameOf(e.path);
    // REQ-284: nel Cestino deve finire l'ultima versione; resta fuori solo il testo che non si può salvare.
    await files.locked();
    const count = e.dir ? await countEntries(root, e.path).catch(() => undefined) : 0;
    if (count === undefined) return showAlert(root, { title: 'Impossibile spostare ' + name + ' nel Cestino: contenuto non leggibile' });
    if (!this.active(root) || document.querySelector("dialog[open]")) return;
    const { paths: unsaved, accepts } = files.deletionConsent();
    const what = !e.dir ? name : `la cartella ${name}${count ? ` e ${count === 1 ? "il suo file" : `i suoi ${count} file`}` : ""}`;
    const all = (linked: boolean) => [e.path, ...(linked ? e.group : [])];
    let paths = await askEntry<string[]>({
      title: `Spostare ${what} nel Cestino?`, ok: "Sposta nel Cestino",
      check: async (_, linked) => ({ go: all(linked) }),
      linked: e.group.length ? () => e.group.map(nameOf) : undefined,
      notes: (linked) => [
        ...unsaved.filter((p) => all(linked).some((x) => inside(p, x))).map((p) => `Il testo non salvato di ${nameOf(p)} si perde.`),
        this.solutionNote(e),
      ].filter(Boolean),
    });
    const next = tree.neighbour(e.key);
    for (let permanent = false; paths; ) {
      try {
        if (!this.active(root)) return;
        const done = await files.erase(paths, permanent, accepts, e.dir ? count : undefined);
        tree.choose(next);
        if (!(await this.refreshed(root))) return;
        tree.choose(next);
        this.on.status(`${name} ${permanent ? "eliminato" : "spostato nel Cestino"}`);
        return this.report(root, done, true);
      } catch (error) {
        const err = asEntryError(error);
        if (err.kind === "noTrash") {
          const groups = e.group.length ? [{ items: err.left }] : undefined;
          if (!(await confirm({ groups, title: `Il Cestino non è disponibile per ${name}: eliminarlo definitivamente?`, text: "Non si potrà recuperare.", ok: "Elimina definitivamente" }))) {
            if (err.left.length < paths.length) await this.refreshed(root);
            return;
          }
          paths = err.left;
          permanent = true;
          continue;
        }
        await this.refreshed(root);
        const why = err.kind === "failed" ? err.message : err.name;
        const left = err.kind === "failed" ? err.left : [];
        return showAlert(root, {
          title: `Impossibile ${permanent ? `eliminare ${name}` : `spostare ${name} nel Cestino`}: ${why}`,
          text: left.length ? "Sono rimasti al loro posto:" : undefined, items: left,
        });
      }
    }
  }

  /** Esegue l'operazione della finestra; restituisce l'errore da mostrare sotto la casella. */
  private async attempt(verb: string, work: () => Promise<void>): Promise<string | undefined> {
    const { root } = this.on.repo().project;
    try {
      await work();
    } catch (e) {
      const err = asEntryError(e);
      if (err.kind === "exists") return `Esiste già ${err.name}`;
      if (err.left.length) {
        showAlert(root, { title: "Alcuni file non sono tornati al loro posto", items: err.left });
        void this.refreshed(root);
      }
      return `Impossibile ${verb}${err.kind === "failed" ? `: ${err.message}` : ""}`;
    }
  }

  private active(root: string): boolean {
    return this.on.repo().project.root === root;
  }

  /** Rilegge elenco e stato Git; falso se intanto si è passati a un altro progetto. */
  private async refreshed(root: string): Promise<boolean> {
    if (this.active(root)) await this.on.refresh().catch((e) => this.on.status(`Aggiornamento non riuscito - ${e}`));
    return this.active(root);
  }

  /** REQ-295: la soluzione elenca i progetti con il loro percorso. */
  private solutionNote(e: Entry): string {
    const { files, solution } = this.on.repo();
    const touched = [e.path, ...(e.dir ? files.filter((p) => inside(p, e.path)) : [])];
    return touched.some((p) => SOLUTION.test(p) || (solution && PROJECT.test(p)))
      ? "La soluzione non viene aggiornata: il progetto .NET potrebbe sparire dalla vista Soluzione." : "";
  }

  /** REQ-293, REQ-294. */
  private report(root: string, done: Done, removed = false): void {
    const [w, ...more] = done.warnings;
    if (w) {
      const files = done.warnings.map((x) => x.file);
      const many = new Set(files).size > 1;
      showAlert(root, {
        title: `Il file di progetto ${w.project} non è stato aggiornato: ${w.reason}`,
        text: removed ? `Contiene ancora ${many ? "i file eliminati" : w.file}.`
          : `${many ? "Questi file non faranno" : `${w.file} non farà`} parte della compilazione finché non ${many ? "li" : "lo"} aggiungi al progetto.`,
        items: more.length ? files : undefined,
      });
    }
    const c = done.cites[0];
    if (c) this.on.status(`Il file di progetto ${c.project} cita ancora ${c.path}`, () => void this.on.files.open(c.file, c.line));
  }
}
