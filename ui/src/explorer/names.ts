// Regole dei nomi di file e cartelle (REQ-278), uguali a quelle del motore, e controllo di ciò che esiste già su disco.
import { invoke } from "@tauri-apps/api/core";

interface Item { name: string; dir: boolean }
/** Cartella scritta dall'utente: `missing` se va creata. */
interface Place { dir: string; missing: boolean; error?: string }

export const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);
export const parentOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf("/"), 0));
export const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);

export function nameError(name: string): string | undefined {
  if (name.toLowerCase() === ".git") return "La cartella .git è riservata a Git";
  if (!name || name === "." || name === "..") return "Scrivi un nome";
  if (/[<>:"|?*\\/\x00-\x1f\x7f-\x9f]/.test(name)) return 'Il nome non può contenere < > : " | ? * \\';
  if (/[ .]$/.test(name)) return "Il nome non può finire con uno spazio o un punto";
  if (/^(con|prn|aux|nul|(com|lpt)[1-9¹²³])\s*(\.|$)/i.test(name)) return `${name} è un nome riservato di Windows`;
}

const existing = (name: string) => `Esiste già ${name} in questa cartella`;

/** Contenuto delle cartelle, letto una volta per finestra aperta: alla fine decide comunque il motore. */
export class Names {
  private read = new Map<string, Promise<Item[]>>();

  constructor(private root: string) {}

  private list(dir: string): Promise<Item[]> {
    let l = this.read.get(dir);
    if (!l) this.read.set(dir, (l = invoke<Item[]>("list_dir", { root: this.root, path: dir }).catch(() => [])));
    return l;
  }

  /** Elemento con quel nome, senza distinguere maiuscole e minuscole; `self` non conta. */
  private async find(dir: string, name: string, self?: string): Promise<Item | undefined> {
    const same = (await this.list(dir)).filter((i) => i.name !== self && i.name.toLowerCase() === name.toLowerCase());
    return same.find((i) => i.name === name) ?? same[0];
  }

  async taken(dir: string, name: string, self?: string): Promise<string | undefined> {
    const i = await this.find(dir, name, self);
    return i && existing(i.name);
  }

  /** Cartella `parts` sotto `dir`, con i nomi come sono scritti su disco. */
  async walk(dir: string, parts: string[]): Promise<Place> {
    let missing = false;
    for (const part of parts) {
      const found: Item | undefined = missing ? undefined : await this.find(dir, part);
      if (found && !found.dir) return { dir, missing, error: existing(found.name) };
      const error = found && part.toLowerCase() !== ".git" ? undefined : nameError(part);
      if (error) return { dir, missing, error };
      missing ||= !found;
      dir = join(dir, found?.name ?? part);
    }
    return { dir, missing };
  }

  /** Percorso di un elemento nuovo; il testo può avere cartelle intermedie. */
  async fresh(dir: string, text: string): Promise<{ error: string } | { go: string }> {
    const parts = text.split("/");
    const name = parts.pop()!;
    const at = await this.walk(dir, parts);
    const error = at.error ?? nameError(name) ?? (at.missing ? undefined : await this.taken(at.dir, name));
    return error ? { error } : { go: join(at.dir, name) };
  }
}

/** Nuovo nome di un file collegato quando il principale passa da `from` a `to` (REQ-286). */
export function linkedName(from: string, to: string, name: string): string {
  const stem = (n: string) => n.slice(0, n.lastIndexOf(".") > 0 ? n.lastIndexOf(".") : n.length);
  const starts = (start: string) => name.toLowerCase().startsWith(`${start.toLowerCase()}.`);
  return starts(from) ? to + name.slice(from.length) : starts(stem(from)) ? stem(to) + name.slice(stem(from).length) : name;
}
