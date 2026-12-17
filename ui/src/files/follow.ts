// Schede che seguono i file rinominati o spostati da Fantino (REQ-288).
import { type Followed, type Move, inside, movedPath } from "../explorer/entryapi";
import type { Saver } from "./saver";
import { fileTabs, type Session, type Tab } from "./tab";

/** Solo il testo indicato nella conferma si può perdere. Chi digita nel frattempo conserva la scheda. */
export function deletionConsent(s: Session, saver: Saver) {
  const warned = new Map(fileTabs(s).filter((t) => saver.dirty(t)).map((t) => [t, saver.doc(t)]));
  return {
    paths: [...warned.keys()].map((t) => t.path),
    accepts: (t: Tab) => t.kind !== "file" || !saver.dirty(t) || warned.get(t) === saver.doc(t),
  };
}

export function checkOpen(s: Session, moves: Move[]): void {
  for (const t of fileTabs(s)) {
    if (movedPath(t.path, moves)) continue;
    if (moves.some((m) => inside(t.path.toLowerCase(), m.to.toLowerCase()))) {
      throw new Error("il percorso di destinazione è già aperto in una scheda");
    }
  }
}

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
