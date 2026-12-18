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
export interface Snapshot { running: boolean; lines: Lines; diagnostics: Diagnostic[]; finished: Finished | null }
/** Righe ed errori nuovi; `from`: numero del primo errore; `reset`: è iniziata una nuova compilazione. */
export interface Batch { root: string; lines: Lines; diagnostics: Diagnostic[]; from: number; reset: boolean }
export type BuildError = { kind: "noSdk" } | { kind: "globalJson"; version: string; details: string } | { kind: "failed"; message: string };

export const buildRun = (root: string, target: string, time: string) => invoke<Finished>("build_run", { root, target, time });
export const buildStop = (root: string) => invoke<void>("build_stop", { root });
export const buildClear = (root: string) => invoke<void>("build_clear", { root });
export const buildState = (root: string) => invoke<Snapshot>("build_state", { root });
