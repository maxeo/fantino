// Comandi della compilazione (REQ-333 - REQ-340).
import { invoke } from "@tauri-apps/api/core";

/** Errore o avviso; `path`: il file relativo al progetto di Fantino, se è dentro. */
export interface Diagnostic {
  error: boolean; code: string; message: string; file: string | null; path: string | null;
  line: number | null; column: number | null; project: string | null; tool: string | null;
}
/** Righe da `start`, il numero della prima dall'inizio dell'output; `trimmed`: tolte perché oltre il massimo; `styles`:
 * aspetto di ogni riga, assente se sono tutte normali. */
export interface Lines { start: number; lines: string[]; trimmed: number; styles?: number[] }
export interface Finished {
  ok: boolean; stopped: boolean; errors: number; warnings: number; locked: boolean; lockers: string[];
  millis: number; classic: boolean;
  /** Framework compilato prima dell'avvio, quello con cui l'app parte (REQ-353). */
  framework: string;
}
/** Una pagina dello stato di un progetto: `from` è il numero del primo errore, `more` dice che ce ne sono altre. */
export interface Snapshot { running: boolean; build: number; lines: Lines; diagnostics: Diagnostic[]; from: number; more: boolean; finished: boolean }
/** Righe ed errori nuovi del progetto aperto con il percorso `project`; `from`: numero del primo errore; `reset`: è
 * iniziata la compilazione numero `build`. */
export interface Batch { project: string; build: number; lines: Lines; diagnostics: Diagnostic[]; from: number; reset: boolean }
/** Collegamento in una riga dell'output, in unità UTF-16: un sito o un file del progetto con la posizione. */
export interface Span { from: number; to: number; url: string | null; path: string | null; line: number | null; column: number | null }
/** Errori e avvisi dell'ultima compilazione per gli agenti (REQ-399): tutti gli errori, i primi 200 avvisi, i totali e
 * le loro righe in `testo`. */
export interface Problems { errori: unknown[]; avvisi: unknown[]; totale_errori: number; totale_avvisi: number; testo: string }
export type BuildError = { kind: "noSdk" } | { kind: "globalJson"; version: string; details: string } | { kind: "failed"; message: string };

// Un progetto si riconosce dal percorso con cui è aperto (`project`); `root` è la sua cartella, per i file.
export const buildRun = (project: string, root: string, target: string, time: string, id: number, framework?: string) =>
  invoke<Finished>("build_run", { project, root, target, time, id, framework: framework ?? null });
export const buildStop = (project: string, id: number) => invoke<void>("build_stop", { project, id });
export const buildClear = (project: string) => invoke<void>("build_clear", { project });
export const buildState = (project: string, line: number, from: number) => invoke<Snapshot>("build_state", { project, line, from });
export const buildProblems = (project: string) => invoke<Problems>("build_problems", { project });
export const buildForget = (project: string) => invoke<void>("build_forget", { project });
export const buildLinks = (root: string, lines: string[]) => invoke<Span[][]>("build_links", { root, lines });
