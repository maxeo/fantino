// Schede che seguono i file rinominati o spostati da Fantino (REQ-288).
import { type Followed, type Move, movedPath } from "../explorer/entryapi";
import type { Tab } from "./tab";

/** Sposta la scheda sul nuovo percorso; falso se non la riguarda. La versione dipende anche dal percorso: il testo è lo
 * stesso, quindi non deve sembrare cambiato da un altro programma. */
export function follow(t: Tab, moves: Move[], followed: Followed[]): boolean {
  const to = movedPath(t.path, moves);
  if (to === undefined) return false;
  if (t.kind === "diff") {
    if (t.change.kind !== "added") t.change = { ...t.change, kind: "renamed", oldPath: t.change.oldPath ?? t.path };
  } else {
    const f = followed.find((x) => x.from === t.path);
    if (f?.before) {
      if (t.version === f.before) t.version = f.after;
      if (t.problem?.kind === "changed" && t.problem.version === f.before) t.problem = { kind: "changed", version: f.after };
    }
  }
  t.path = to;
  return true;
}
