// Comandi del motore per il pannello Git (REQ-260 - REQ-272).
import { Channel, invoke } from "@tauri-apps/api/core";

/** Righe di un file nel commit `rev`. */
export interface Lines { rev: string; from: number; to: number }
/** `paths`: file e cartelle a cui restringere l'elenco; con `folder` falso è un solo file, seguito tra i cambi di nome,
 * o alcune sue righe (`lines`). `text`: parole cercate. */
export interface Query { all: boolean; paths: string[]; folder: boolean; lines: Lines | null; text: string }
export interface Progress { count: number; done: boolean; error: string | null }
export interface CommitRow {
  hash: string; time: number; author: string; subject: string;
  labels: { kind: "local" | "remote" | "tag"; name: string }[];
  /** Percorso del file in quel commit, nella cronologia di un file. */
  path: string | null;
  /** Prima riga cambiata, nella cronologia di una selezione. */
  line: number | null;
}
export interface Details { hash: string; parents: string[]; author: string; email: string; time: number; message: string }

export function historyOpen(id: number, root: string, query: Query, on: (p: Progress) => void): Promise<void> {
  const progress = new Channel<Progress>();
  progress.onmessage = on;
  return invoke("history_open", { id, root, query, progress });
}
export const historyClose = (id: number) => invoke<void>("history_close", { id });
export const historyRows = (id: number, from: number, to: number) => invoke<CommitRow[]>("history_rows", { id, from, to });
export const historyFind = (id: number, hashes: string[]) => invoke<(number | null)[]>("history_find", { id, hashes });
export const historyDetails = (root: string, hash: string) => invoke<Details>("history_details", { root, hash });
export const historyStamp = (root: string) => invoke<string>("history_stamp", { root });
export const historyKnown = (root: string, path: string) => invoke<boolean>("history_known", { root, path });

/** Righe dell'ultimo commit corrispondenti a quelle del file su disco, là chiamato `old`; niente se sono tutte nuove. */
export const historyLines = (root: string, old: string, path: string, from: number, to: number) => invoke<Lines | null>("history_lines", { root, old, path, from, to });

export const short = (hash: string) => hash.slice(0, 8);
