// Messaggi sui file non salvati: esito del salvataggio e conferme prima di chiudere progetti o la finestra (REQ-26,
// REQ-27, REQ-178), una sola con tutti i file che si perderebbero.
import type { Recent } from "../api";
import { confirm } from "../dialogs/confirm";
import type { Saver } from "./saver";
import { type Session, line, texts } from "./tab";

export interface Unsaved { name: string; items: string[] }

/** `groups`: file non salvati, per progetto. */
export function leaveProjects(projects: Recent[], groups: Unsaved[]): Promise<boolean> {
  if (projects.length === 1) {
    const { name } = projects[0];
    if (groups.length) return confirm({ title: `Il progetto ${name} ha file non salvati`, groups: [{ items: groups[0].items }], ok: "Chiudi senza salvare" });
    return confirm({ title: `Chiudere il progetto ${name}?`, ok: "Chiudi" });
  }
  return confirm({ title: `Chiudere gli altri ${projects.length} progetti?`, groups: [{ items: projects.map((p) => p.name) }, ...groups], ok: groups.length ? "Chiudi senza salvare" : "Chiudi" });
}

export const leaveWindow = async (groups: Unsaved[]): Promise<boolean> =>
  !groups.length || confirm({ title: "Ci sono file non salvati", groups, ok: "Chiudi senza salvare" });

export async function unsavedGroups(sessions: Iterable<Session | undefined>, saver: Saver): Promise<Unsaved[]> {
  const groups = await Promise.all([...sessions].flatMap((s) => s ? [s] : []).map(async (s) => {
    const tabs = texts(s);
    await Promise.all(tabs.map((t) => saver.save(t)));
    return { name: s.project.name, items: tabs.filter((t) => saver.dirty(t)).map(line) };
  }));
  return groups.filter((g) => g.items.length);
}

/** Esito di Ctrl+S: salvati `saved` file su `all`. */
export function savedText(saved: number, all: number): string {
  const failed = all - saved;
  const done = saved > 1 ? `Salvati ${saved} file` : "Salvato";
  if (!failed) return done;
  const fail = failed === 1 ? "1 file non salvato" : `${failed} file non salvati`;
  return saved ? `${done}, ${fail}` : fail;
}
