import { invoke } from "@tauri-apps/api/core";

export interface Project { name: string; dir: string; folders: string[] }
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
