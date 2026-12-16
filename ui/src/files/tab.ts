// Schede dei file: cosa si ricorda di ognuna.
import type { Text } from "@codemirror/state";
import type { Change, Format } from "../api";
import type { Stash } from "../editor/editor";

/** Perché il testo della scheda non è salvato. */
export type Problem = { kind: "failed"; reason: string } | { kind: "changed"; version: string } | { kind: "deleted" };

interface Common {
  /** Cartella del progetto del file. */
  root: string;
  /** Percorso dentro il progetto, con `/`. */
  path: string;
  scroll: number;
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
  left?: number;
  /** Testo uguale alla versione `version` su disco. */
  saved?: Text;
  version: string;
  format: Format;
  readonly: boolean;
  /** Motivo della sola lettura che non dipende dal disco, per esempio un file molto grande. */
  note?: string;
  problem?: Problem;
  /** Le operazioni sul disco di una scheda vanno una dopo l'altra. */
  queue: Promise<unknown>;
  timer: number;
}

/** Confronto con l'ultimo commit, aperto dalla vista Modifiche. */
export interface DiffTab extends Common {
  kind: "diff";
  change: Change;
  /** Nome dell'altro progetto, se il file non è del progetto attivo. */
  project?: string;
}

export type Tab = FileTab | DiffTab;

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

export function newFile(root: string, path: string): FileTab {
  return { kind: "file", root, path, scroll: 0, loaded: false, live: false, version: "", format: { encoding: "utf-8", bom: false, eol: "\n" }, readonly: false, queue: Promise.resolve(), timer: 0 };
}

/** Perché il file non si può modificare (REQ-102), con il motivo se non dipende dal disco. */
export const readonlyReason = (t: FileTab) => (t.note ? `File in sola lettura: ${t.note}` : "File in sola lettura");

/** Motivo da mostrare nel suggerimento e nelle conferme. */
export function reason(p: Problem | undefined): string {
  if (p?.kind === "changed") return "il file è cambiato su disco";
  if (p?.kind === "deleted") return "il file è stato eliminato dal disco";
  return p ? `salvataggio non riuscito: ${p.reason}` : "salvataggio non riuscito";
}
