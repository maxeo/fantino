// Schede dei file: cosa si ricorda di ognuna.
import type { EditorSelection, Text } from "@codemirror/state";
import { type Change, type Format, type Recent, commitTexts, committedText, readFile } from "../api";
import type { Scroll, Stash } from "../editor/editor";
import type { Sides } from "../editor/split";
import type { InfoSide } from "./info";
import { short } from "../history/api";

/** Perché il testo della scheda non è salvato. */
export type Problem = { kind: "failed"; reason: string } | { kind: "changed"; version: string } | { kind: "deleted" };

interface Common {
  /** Cartella del progetto del file. */
  root: string;
  /** Percorso dentro il progetto, con `/`. */
  path: string;
  scroll?: Scroll;
}

export interface FileTab extends Common {
  kind: "file";
  /** Falso finché il file non è stato letto: le schede ritrovate all'avvio si leggono quando si mostrano. */
  loaded: boolean;
  /** REQ-30: testo conservato finché non si riapre il progetto. */
  missing?: boolean;
  /** Vero se il testo sta nell'editor montato; altrimenti sta in `stash`. */
  live: boolean;
  stash?: Stash;
  /** Testo uguale alla versione `version` su disco. */
  saved?: Text;
  version: string;
  format: Format;
  readonly: boolean;
  /** Motivo della sola lettura che non dipende dal disco, per esempio un file molto grande. */
  note?: string;
  /** Perché il file non si mostra come testo: la scheda ha le sue informazioni e nessun testo (REQ-103). */
  binary?: string;
  problem?: Problem;
  /** Aperta da un agente o da una tappa: si rilegge solo dentro il progetto (REQ-387, REQ-396). */
  confined?: boolean;
  /** Percorso reale con cui il testo è stato letto. */
  real?: string;
  /** Le operazioni sul disco di una scheda vanno una dopo l'altra. */
  queue: Promise<unknown>;
  timer: number;
}

/** Commit di cui si confronta un file: con quello prima o, con `disk`, con il file su disco. */
export interface CommitRef { hash: string; parent: string; disk: boolean }

/** Confronto con l'ultimo commit, aperto dalla vista Modifiche, o di un commit della cronologia. */
export interface DiffTab extends Common {
  kind: "diff";
  change: Change;
  /** Nome dell'altro progetto, se il file non è del progetto attivo. */
  project?: string;
  commit?: CommitRef;
  /** Testo del lato su disco, che si modifica; è quello della scheda del file, se è aperta. */
  file?: FileTab;
  /** Confronto chiesto da un agente (REQ-389, REQ-390). */
  agent?: AgentSides;
}

/** Lati di un confronto chiesto da un agente: con `after` è in sola lettura, senza a destra c'è il file su disco. */
export interface AgentSides { label: string; before: { title: string; text: string | null }; after?: { title: string; text: string | null }; proposal?: boolean }

export type Tab = FileTab | DiffTab;

/** Scheda chiusa dall'utente, da riaprire dov'era (REQ-185). */
export interface Closed { path: string; at: number; scroll?: Scroll; selection?: EditorSelection }

/** Schede di un progetto. */
export interface Session { project: Recent; tabs: Tab[]; active?: Tab; closed: Closed[] }

export const fileTabs = (s: Session) => s.tabs.filter((t): t is FileTab => t.kind === "file");

/** Testo che si modifica nella scheda. */
export const textOf = (t: Tab | undefined) => (t?.kind === "diff" ? t.file : t?.binary ? undefined : t);

/** Testi del progetto da salvare: quelli delle schede dei file e del confronto. */
export const texts = (s: Session) => [...new Set(s.tabs.map(textOf).filter((t) => !!t))];

/** Testi del confronto con l'ultimo commit (REQ-229, REQ-231) o di un commit (REQ-266). */
export async function readSides({ root, path, change: c, commit, agent }: DiffTab): Promise<Sides> {
  if (agent) return { path, before: agent.before, after: agent.after ?? { title: "Su disco", text: await readFile(root, path, true) } };
  if (commit) {
    const [old, now] = await commitTexts(root, commit.hash, c);
    const here = { title: `Commit ${short(commit.hash)}`, text: c.kind === "deleted" ? null : now };
    if (commit.disk) return { path, before: here, after: { title: "Su disco", text: await readFile(root, path, true) } };
    const before = c.kind === "added" ? null : old;
    return { path, before: { title: `Commit ${short(commit.parent)}${c.oldPath ? ` - ${c.oldPath}` : ""}`, text: before }, after: here };
  }
  const after = c.kind === "deleted" ? null : await readFile(root, path, true);
  const before = c.kind === "added" ? null : await committedText(root, c.oldPath ?? path);
  return { path, before: { title: `Ultimo commit${c.oldPath ? ` - ${c.oldPath}` : ""}`, text: before }, after: { title: "Su disco", text: after } };
}

/** Versioni di un file binario nel confronto (REQ-165), come i lati di `readSides`; manca quella che non c'è. */
export function infoSides({ root, path, change: c, commit }: DiffTab): InfoSide[] {
  const before = c.kind === "added" ? [] : [{ root, path: c.oldPath ?? path }];
  if (commit?.disk) return [...(c.kind === "deleted" ? [] : [{ root, path: c.path, rev: commit.hash, title: `Commit ${short(commit.hash)}` }]), { root, path, title: "Su disco" }];
  if (commit) {
    const after = c.kind === "deleted" ? [] : [{ root, path, rev: commit.hash, title: `Commit ${short(commit.hash)}` }];
    return [...before.map((b) => ({ ...b, rev: commit.parent, title: `Commit ${short(commit.parent)}` })), ...after];
  }
  return [...before.map((b) => ({ ...b, rev: "HEAD", title: "Ultimo commit" })), ...(c.kind === "deleted" ? [] : [{ root, path, title: "Su disco" }])];
}

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

export function newFile(root: string, path: string): FileTab {
  return { kind: "file", root, path, loaded: false, live: false, version: "", format: { encoding: "utf-8", bom: false, eol: "\n" }, readonly: false, queue: Promise.resolve(), timer: 0 };
}

/** Perché il file non si può modificare (REQ-102), con il motivo se non dipende dal disco. */
export const readonlyReason = (t: FileTab) => (t.note ? `File in sola lettura: ${t.note}` : "File in sola lettura");

/** Motivo da mostrare nel suggerimento e nelle conferme. */
export function reason(p: Problem | undefined): string {
  if (p?.kind === "changed") return "il file è cambiato su disco";
  if (p?.kind === "deleted") return "il file è stato eliminato dal disco";
  return p ? `salvataggio non riuscito: ${p.reason}` : "salvataggio non riuscito";
}

/** Riga di un elenco di file non salvati. */
export const line = (t: FileTab) => `${t.path}: ${reason(t.problem)}`;
