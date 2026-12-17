// Schede che seguono i file rinominati, spostati, eliminati o scartati da Fantino (REQ-225, REQ-284, REQ-288).
import type { Change } from "../api";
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

/** REQ-225: `dirty` dice se il file ha testo non salvato; `done`, a modifiche scartate, aggiorna o chiude le schede. */
export function prepareDiscard(s: Session, saver: Saver, c: Change, remove: (s: Session, t: Tab) => void) {
  // Solo il confronto fra due commit è indipendente dal file su disco.
  const matches = (x: Tab) => x.root === s.project.root && x.path === c.path && !(x.kind === "diff" && x.commit && !x.commit.disk);
  const file = fileTabs(s).find(matches);
  const doc = file?.loaded && saver.dirty(file) ? saver.doc(file) : undefined;
  return { dirty: !!doc, done: async () => {
    for (const t of s.tabs.filter(matches)) {
      if (!s.tabs.includes(t) || !matches(t)) continue;
      // Durante lo scarto si può continuare a scrivere, anche in una scheda riaperta.
      if (t.kind === "file" && saver.dirty(t) && (t !== file || saver.doc(t) !== doc)) await saver.check(t);
      else if (c.kind === "added" || c.kind === "renamed") remove(s, t);
      else if (t.kind === "file" && t.loaded) await saver.discarded(t);
    }
  } };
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
  // Il lato su disco segue il file, il percorso storico resta in change.
  if (t.kind === "diff" && t.commit) {
    if (!t.commit.disk) return false;
    t.path = to;
    return true;
  }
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
