// Comandi della compilazione (REQ-333 - REQ-340).
import { invoke } from "@tauri-apps/api/core";

/** Errore o avviso; `path`: il file relativo al progetto di Fantino, se è dentro. */
export interface Diagnostic {
  error: boolean; code: string; message: string; file: string | null; path: string | null;
  line: number | null; column: number | null; project: string | null; tool: string | null;
}
/** Righe da `start`, il numero della prima dall'inizio dell'output; `trimmed`: tolte perché oltre il massimo. */
export interface Lines { start: number; lines: string[]; trimmed: number }
export interface Finished {
  ok: boolean; stopped: boolean; errors: number; warnings: number; locked: boolean; lockers: string[];
  millis: number; classic: boolean;
}
/** `build`: numero progressivo della compilazione del progetto. */
export interface Snapshot { running: boolean; build: number; lines: Lines; diagnostics: Diagnostic[]; finished: Finished | null }
/** Righe ed errori nuovi del progetto aperto con il percorso `project`; `from`: numero del primo errore; `reset`: è
 * iniziata la compilazione numero `build`. */
export interface Batch { project: string; build: number; lines: Lines; diagnostics: Diagnostic[]; from: number; reset: boolean }
/** Collegamento in una riga dell'output, in unità UTF-16: un sito o un file del progetto con la posizione. */
export interface Span { from: number; to: number; url: string | null; path: string | null; line: number | null; column: number | null }
export type BuildError = { kind: "noSdk" } | { kind: "globalJson"; version: string; details: string } | { kind: "failed"; message: string };

// Un progetto si riconosce dal percorso con cui è aperto (`project`); `root` è la sua cartella, per i file.
export const buildRun = (project: string, root: string, target: string, time: string, id: number) => invoke<Finished>("build_run", { project, root, target, time, id });
export const buildStop = (project: string, id: number) => invoke<void>("build_stop", { project, id });
export const buildClear = (project: string) => invoke<void>("build_clear", { project });
export const buildState = (project: string) => invoke<Snapshot>("build_state", { project });
export const buildForget = (project: string) => invoke<void>("build_forget", { project });
export const buildLinks = (root: string, lines: string[]) => invoke<Span[][]>("build_links", { root, lines });
