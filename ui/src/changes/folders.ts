// Cartelle della vista Modifiche con «Raggruppa per cartella» (REQ-303, REQ-304).
import type { Change } from "../api";

export interface Folder {
  /** Percorso dell'ultima cartella della catena, dentro il progetto. */
  path: string;
  /** Nomi delle cartelle della catena, separati da «/». */
  name: string;
  /** Percorsi di tutte le cartelle della catena. */
  chain: string[];
  /** File cambiati che contiene, a qualsiasi livello. */
  files: Change[];
}
export type Item = { folder: Folder; depth: number; open: boolean } | { change: Change; depth: number };

interface Dir { subs: Map<string, Dir>; own: Change[]; path: string }

export const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
const order = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base" }) || (a < b ? -1 : 1);

function tree(changes: Change[]): Dir {
  const root: Dir = { subs: new Map(), own: [], path: "" };
  for (const c of changes) {
    let dir = root;
    for (const name of c.path.split("/").slice(0, -1)) {
      let sub = dir.subs.get(name);
      if (!sub) dir.subs.set(name, (sub = { subs: new Map(), own: [], path: dir.path ? `${dir.path}/${name}` : name }));
      dir = sub;
    }
    dir.own.push(c);
  }
  return root;
}

/** Righe dell'albero, con le cartelle prima dei file; una cartella chiusa non mostra il contenuto. */
export function grouped(changes: Change[], isOpen: (f: Folder) => boolean): Item[] {
  const items: Item[] = [];
  /** Aggiunge le righe di una cartella e dice quali file contiene; `shown` è falso dentro una cartella chiusa. */
  const walk = (dir: Dir, depth: number, shown: boolean): Change[] => {
    const all: Change[] = [];
    for (const [first, start] of [...dir.subs].sort(([a], [b]) => order(a, b))) {
      let sub = start;
      const folder: Folder = { path: sub.path, name: first, chain: [sub.path], files: [] };
      while (!sub.own.length && sub.subs.size === 1) {
        const [[name, next]] = sub.subs;
        sub = next;
        folder.name += `/${name}`;
        folder.chain.push((folder.path = sub.path));
      }
      const open = isOpen(folder);
      if (shown) items.push({ folder, depth, open });
      folder.files = walk(sub, depth + 1, shown && open);
      for (const c of folder.files) all.push(c);
    }
    const own = dir.own.sort((a, b) => order(nameOf(a.path), nameOf(b.path)));
    for (const change of own) {
      all.push(change);
      if (shown) items.push({ change, depth });
    }
    return all;
  };
  walk(tree(changes), 0, true);
  return items;
}
