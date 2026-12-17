// Comandi del motore per il pannello Git (REQ-260 - REQ-272).
import { Channel, invoke } from "@tauri-apps/api/core";

/** `path`: file o cartella (`folder`) a cui restringere l'elenco; `text`: parole cercate. */
export interface Query { all: boolean; path: string | null; folder: boolean; text: string }
export interface Progress { count: number; done: boolean; error: string | null }
export interface CommitRow {
  hash: string; time: number; author: string; subject: string;
  labels: { kind: "local" | "remote" | "tag"; name: string }[];
  /** Percorso del file in quel commit, nella cronologia di un file. */
  path: string | null;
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

export const short = (hash: string) => hash.slice(0, 8);
