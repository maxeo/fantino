// Comandi e percorsi della finestra «Apri» (REQ-16, REQ-17).
import { invoke } from "@tauri-apps/api/core";

/** Posto dell'utente o disco; `space`: byte liberi e totali. */
export interface Place { name: string; path: string; disk: boolean; space: [number, number] | null }
/** `odd`: nome non Unicode, che non si può aprire. */
export interface Item { name: string; dir: boolean; hidden: boolean; odd: boolean }
/** `name`: elemento da scegliere, se il percorso scritto è di un file. */
export interface Target { dir: string; name: string | null }
/** `above`: repository che contiene la cartella; `below`: repository nelle sue sottocartelle. */
export interface Around { above: string | null; below: string[] }

export const browsePlaces = () => invoke<Place[]>("browse_places");
export const browseSolutions = (dir: string, names: string[]) => invoke<string[]>("browse_solutions", { dir, names });
/** Senza testo è la cartella personale. */
export const browseTarget = (text: string) => invoke<Target>("browse_target", { text });
export const browseAround = (dir: string) => invoke<Around>("browse_around", { dir });

const collator = new Intl.Collator("it", { sensitivity: "base", numeric: true });

/** Prima le cartelle e poi i file, in ordine alfabetico. */
export async function browseList(dir: string): Promise<Item[]> {
  const items = await invoke<Item[]>("browse_list", { dir });
  return items.sort((a, b) => Number(b.dir) - Number(a.dir) || collator.compare(a.name, b.name));
}

const windows = (path: string) => /^([a-z]:|\\\\)/i.test(path);
const bare = (path: string) => path.replace(windows(path) ? /[\\/]+$/ : /\/+$/, "");

export const join = (dir: string, name: string) => `${bare(dir)}${windows(dir) ? "\\" : "/"}${name}`;
export const same = (a: string, b: string) => (windows(a) ? bare(a).toLowerCase() === bare(b).toLowerCase() : bare(a) === bare(b));

/** Nomi delle cartelle da `root` a `path`; assente se `path` sta altrove. */
export function steps(root: string, path: string): string[] | undefined {
  const a = bare(root), b = bare(path);
  if (!(windows(root) ? b.toLowerCase().startsWith(a.toLowerCase()) : b.startsWith(a))) return undefined;
  const rest = b.slice(a.length);
  if (rest && !/^[\\/]/.test(rest)) return undefined;
  return rest.split(windows(root) ? /[\\/]+/ : "/").filter(Boolean);
}

/** Cartella superiore; assente per un disco, una cartella condivisa in rete e la radice. */
export function parent(path: string): string | undefined {
  const p = bare(path);
  if (/^\\\\[^\\]+\\[^\\]+$/.test(p) || /^[a-z]:$/i.test(p) || !p) return undefined;
  const up = p.slice(0, Math.max(p.lastIndexOf("/"), windows(p) ? p.lastIndexOf("\\") : -1));
  return /^[a-z]:$/i.test(up) ? `${up}\\` : up || "/";
}

export const nameOf = (path: string) => bare(path).split(windows(path) ? /[\\/]/ : "/").pop() || path;
