// Comandi del motore per creare, rinominare, spostare ed eliminare file e cartelle (REQ-273 - REQ-296).
import { invoke } from "@tauri-apps/api/core";

export interface Move { from: string; to: string }
/** Scheda che segue il suo file: versione con il vecchio e con il nuovo percorso, vuote se il file non si legge. */
export interface Followed { from: string; to: string; before: string; after: string }
export interface Done {
  followed: Followed[];
  /** File di progetto non aggiornati (REQ-293). */
  warnings: { project: string; reason: string; file: string }[];
  /** File di progetto che citano ancora un vecchio percorso (REQ-294). */
  cites: { project: string; file: string; path: string; line: number }[];
}
export type EntryError = { kind: "exists"; name: string } | { kind: "noTrash"; left: string[] } | { kind: "failed"; message: string; left: string[] };

export const asEntryError = (e: unknown): EntryError =>
  (typeof e === "object" && e && "kind" in e ? e : { kind: "failed", message: String(e), left: [] }) as EntryError;

export const createEntry = (root: string, path: string, folder: boolean, locked: string[]) => invoke<Done>("entry_create", { root, path, folder, locked });
export const relocateEntries = (root: string, moves: Move[], open: string[], locked: string[]) => invoke<Done>("entry_relocate", { root, moves, open, locked });
export const countEntries = (root: string, path: string) => invoke<number>("entry_count", { root, path });
export const removeEntries = (root: string, paths: string[], permanent: boolean, locked: string[], folderCount?: number) => invoke<Done>("entry_remove", { root, paths, permanent, locked, folderCount });

export const inside = (path: string, of: string) => path === of || path.startsWith(`${of}/`);

/** Nuovo percorso di un file, se lo spostamento riguarda lui o una cartella che lo contiene. */
export function movedPath(path: string, moves: Move[]): string | undefined {
  const m = moves.find((x) => inside(path, x.from));
  return m && m.to + path.slice(m.from.length);
}
