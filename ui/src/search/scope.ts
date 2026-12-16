// Ambiti della ricerca nei file (REQ-143): il progetto .NET e la cartella dell'elemento scelto nell'albero.
import type { Repo } from "../api";

export interface Scopes {
  /** Cartella del progetto .NET relativa alla root; assente se il pulsante Progetto è disattivato. */
  project?: string;
  /** Cartella relativa alla root, "" per la root stessa; assente se il pulsante Cartella è disattivato. */
  folder?: string;
}

const parentOf = (p: string) => p.slice(0, Math.max(p.lastIndexOf("/"), 0));

/** `selected`: chiave dell'elemento scelto nell'albero, vuota se non c'è; `active`: file della scheda attiva del progetto. */
export function scopesOf(repo: Repo, selected: string, active?: string): Scopes {
  const at = selected.indexOf(":");
  const kind = at < 0 ? selected : selected.slice(0, at);
  const key = at < 0 ? "" : selected.slice(at + 1);
  /** Cartella dell'elemento e percorso con cui cercare il progetto .NET che lo contiene. */
  let folder: string | undefined;
  let inside: string | undefined;
  if (kind === "file") [folder, inside] = [parentOf(key), key];
  else if (kind === "dir") [folder, inside] = [key, `${key}/`];
  // La chiave di un progetto .NET è `project:<cartella>/<nome>`.
  else if (kind === "project") [folder, inside] = [parentOf(key), `${parentOf(key)}/`];
  // Radice; le cartelle di soluzione («sln:...») non esistono su disco.
  else if ((kind === "sln" || kind === "root") && !key) [folder, inside] = ["", ""];
  else if (!selected && active) [folder, inside] = [parentOf(active), active];
  const sln = repo.solution;
  const project = sln && inside !== undefined
    ? sln.projects.filter((p) => !p.dir || inside.startsWith(`${p.dir}/`)).sort((a, b) => b.dir.length - a.dir.length)[0]
    : undefined;
  return { project: project?.dir, folder };
}
