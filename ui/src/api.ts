import { invoke } from "@tauri-apps/api/core";

export interface Project { name: string; dir: string; folders: string[]; file: string }
export interface Solution { name: string; projects: Project[] }
export interface Recent { name: string; path: string; root: string }
export interface Repo { project: Recent; files: string[]; solution: Solution | null }
export interface Change {
  path: string;
  oldPath: string | null;
  kind: "modified" | "added" | "deleted" | "renamed" | "conflict";
  added: number | null;
  removed: number | null;
}
export interface Status { branch: string; changes: Change[] }
/** Perché lo stato Git non si può leggere. */
export type GitError = { kind: "missing" } | { kind: "notRepo" } | { kind: "failed"; message: string };

/** Come è scritto un file su disco: codifica e fine riga più frequente. */
export interface Format { encoding: string; bom: boolean; eol: string }
export interface Doc { text: string; version: string; format: Format; readonly: boolean; note: string | null }
export type ReadError = { kind: "binary" } | { kind: "large"; size: number } | { kind: "io"; message: string };
export type Saved = { kind: "saved"; version: string } | { kind: "changed"; version: string } | { kind: "deleted" };

export const readDoc = (root: string, path: string, large = false) => invoke<Doc>("read_doc", { root, path, large });
export const fileVersion = (root: string, path: string) => invoke<string | null>("file_version", { root, path });
export const filesExist = (root: string, paths: string[]) => invoke<boolean[]>("files_exist", { root, paths });
export const saveFile = (root: string, path: string, text: string, base: string | null, format: Format) =>
  invoke<Saved>("save_file", { root, path, text, base, format });
export const showInFolder = (root: string, path: string) => invoke<void>("show_in_folder", { root, path });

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

export const readFile = (root: string, path: string) => invoke<string>("read_file", { root, path });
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
