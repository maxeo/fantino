// Comandi delle configurazioni e dell'avvio (REQ-342 - REQ-364).
import { invoke } from "@tauri-apps/api/core";
import type { Lines } from "../build/api";

/** Variabile d'ambiente; `ask`: il valore si chiede a ogni avvio (REQ-351). */
export interface Var { name: string; value: string; ask: boolean }
/** Configurazione di avvio (REQ-346); `project` è il file di progetto .NET relativo alla cartella del progetto; `base`:
 * indirizzi del profilo di `launchSettings.json`, per un `url` relativo (REQ-355). */
export interface Config { name: string; project: string; framework: string; args: string; workdir: string; vars: Var[]; browser: boolean; url: string; base: string }
/** Nell'elenco: `source` è il file da cui è letta una configurazione automatica; `blocked` perché non si avvia. */
export type Entry = Config & { source: string | null; blocked: string | null };
export interface ExeProject { name: string; file: string; frameworks: string[]; windows: boolean; classic: boolean }
export interface Configs { auto: Entry[]; mine: Entry[]; selected: string | null; projects: ExeProject[]; warnings: string[] }
export interface AppInfo { config: string; pid: number }
export interface Snapshot { app: AppInfo | null; run: number; lines: Lines; more: boolean }
/** Righe nuove dell'app del progetto aperto con il percorso `project`; `reset`: è iniziato l'avvio numero `run`. */
export interface Batch { project: string; run: number; lines: Lines; reset: boolean }
/** Fine dell'app: `failed` se non è riuscita a partire (REQ-362). */
export interface Exit { project: string; run: number; config: string; code: number | null; stopped: boolean; failed: string | null }
export interface Browser { project: string; url: string }

export const runConfigs = (project: string, root: string, files: string[]) => invoke<Configs>("run_configs", { project, root, files });
export const runSave = (project: string, mine: Config[], selected: string | null) => invoke<void>("run_save", { project, mine, selected });
/** Registra l'avvio prima della compilazione e ne dà il numero, unico nella sessione: da qui «Ferma» lo raggiunge. */
export const runBegin = (project: string, config: string) => invoke<number>("run_begin", { project, config });
/** L'avvio `id` non parte più; se è già partito non cambia nulla. */
export const runRelease = (project: string, id: number) => invoke<void>("run_release", { project, id });
export const runStart = (project: string, id: number, root: string, config: Config, values: Record<string, string>, time: string) =>
  invoke<{ pid: number | null; run: number }>("run_start", { project, id, root, config, values, time });
export const runStop = (project: string) => invoke<void>("run_stop", { project });
export const runClear = (project: string) => invoke<void>("run_clear", { project });
export const runState = (project: string, line: number) => invoke<Snapshot>("run_state", { project, line });
export const runForget = (project: string) => invoke<void>("run_forget", { project });

/** Solo i campi della configurazione, senza quelli dell'elenco. */
export function plain(e: Config): Config {
  const { name, project, framework, args, workdir, vars, browser, url, base } = e;
  return { name, project, framework, args, workdir, vars: vars.map((v) => ({ ...v })), browser, url, base: base ?? "" };
}
