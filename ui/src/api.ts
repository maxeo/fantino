import { invoke } from "@tauri-apps/api/core";

export interface Project { name: string; dir: string; folders: string[]; file: string }
export interface Solution { name: string; projects: Project[] }
export interface Recent { name: string; path: string; root: string }
/** `dirs`: cartelle vuote, che l'elenco dei file non può dire. */
export interface Repo { project: Recent; files: string[]; dirs: string[]; solution: Solution | null }
export interface Change {
  path: string;
  oldPath: string | null;
  kind: "modified" | "added" | "deleted" | "renamed" | "conflict";
  added: number | null;
  removed: number | null;
  /** Un altro programma ha preparato per il commit una versione diversa sia dall'ultimo commit sia dal disco. */
  prepared: boolean;
  /** Dimensione e data del file su disco quando l'elenco è stato letto. */
  stamp: string;
}
/** `commit`: codice breve del commit corrente; `upstream`: branch remoto collegato; `gone`: collegato ma non esiste più; `operation`: operazione lasciata a metà da un altro programma. */
export interface Status {
  branch: string; detached: boolean; commit: string; upstream: string | null; gone: boolean; ahead: number; behind: number;
  remotes: string[]; operation: string | null; changes: Change[];
}
export const NO_STATUS: Status = { branch: "", detached: false, commit: "", upstream: null, gone: false, ahead: 0, behind: 0, remotes: [], operation: null, changes: [] };
/** Perché lo stato Git non si può leggere. */
export type GitError = { kind: "missing" } | { kind: "notRepo" } | { kind: "failed"; message: string };

/** Come è scritto un file su disco: codifica e fine riga più frequente. */
export interface Format { encoding: string; bom: boolean; eol: string }
/** `real`: percorso reale del file letto, dopo collegamenti e junction. */
export interface Doc { text: string; version: string; format: Format; readonly: boolean; note: string | null; real: string }
export type ReadError = { kind: "binary" } | { kind: "large"; size: number } | { kind: "io"; message: string } | { kind: "unreadable"; message: string };
export type Saved = { kind: "saved"; version: string } | { kind: "changed"; version: string } | { kind: "deleted" };

/** `confined`: il file si legge solo se sta davvero nel progetto (schede aperte da un agente o da una tappa). */
export const readDoc = (root: string, path: string, large = false, confined = false) => invoke<Doc>("read_doc", { root, path, large, confined });
export const fileVersion = (root: string, path: string) => invoke<string | null>("file_version", { root, path });
export const previewLink = (root: string, paths: string[]) => invoke<string | null>("preview_link", { root, paths });
export const filesExist = (root: string, paths: string[]) => invoke<boolean[]>("files_exist", { root, paths });
export const saveFile = (root: string, path: string, text: string, base: string | null, format: Format) =>
  invoke<Saved>("save_file", { root, path, text, base, format });
export const showInFolder = (root: string, path: string) => invoke<void>("show_in_folder", { root, path });

/** Informazioni su un file che non si mostra come testo (REQ-189); `rev`: la sua versione in un commit. */
export interface FileInfo {
  kind: string; size: number; created: number | null; modified: number | null; readonly: boolean;
  rows: { label: string; value: string }[]; picture: string | null;
}
export const fileInfo = (root: string, path: string, rev?: string) => invoke<FileInfo>("file_info", { root, path, rev });
export const filePicture = (root: string, path: string, rev?: string) => invoke<ArrayBuffer>("file_picture", { root, path, rev });
export const fileStamp = (root: string, path: string) => invoke<string | null>("file_stamp", { root, path });
export const openWithDefault = (root: string, path: string) => invoke<void>("open_with_default", { root, path });

/** Commit di una riga del blame: `time` in secondi, data dell'autore. */
export interface Commit { hash: string; author: string; time: number; message: string }
/** Per ogni riga l'indice del commit; `null` per le righe non ancora committate. */
export interface Blame { commits: Commit[]; lines: (number | null)[] }
export type BlameState = "ready" | "untracked" | "notRepo" | "missing";
export type ImageError = { kind: "missing" } | { kind: "refused"; message: string };

export const blameState = (root: string, path: string) => invoke<BlameState>("blame_state", { root, path });
export const blameFile = (root: string, path: string, text: string, format: Format) => invoke<Blame>("blame_file", { root, path, text, format });
export const commitFiles = (root: string, hash: string) => invoke<Change[]>("commit_files", { root, hash });
export const commitTexts = (root: string, hash: string, change: Change) => invoke<[string, string]>("commit_texts", { root, hash, change });
export const readImage = (root: string, path: string) => invoke<ArrayBuffer>("read_image", { root, path });
export const openUrl = (url: string) => invoke<void>("open_url", { url });

/** Anche quando la WebView non offre gli appunti si segnala il problema. */
export async function copyPath(root: string, path: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(fullPath(root, path));
  } catch {
    throw "Impossibile copiare il percorso negli appunti";
  }
}

/** Percorso completo con il separatore del sistema. */
export function fullPath(root: string, path: string): string {
  const sep = root.includes("\\") ? "\\" : "/";
  return path ? `${root.replace(/[\\/]+$/, "")}${sep}${path.replaceAll("/", sep)}` : root;
}

export const readFile = (root: string, path: string, diff = false) => invoke<string>("read_file", { root, path, diff });
export const committedText = (root: string, path: string) => invoke<string>("committed_text", { root, path });
export const gitStatus = (root: string) => invoke<Status>("git_status", { root });
export const recents = () => invoke<Recent[]>("recents");
export const el = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

export function span(className: string, text: string): HTMLElement {
  const s = document.createElement("span");
  s.className = className;
  s.textContent = text;
  return s;
}
