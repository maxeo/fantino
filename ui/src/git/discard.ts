// Scarto delle modifiche di un file (REQ-223 - REQ-227).
import type { Change } from "../api";
import { confirm } from "../dialogs/confirm";
import { fileName } from "../files/tab";
import { type Alert, showAlert } from "./alert";
import { type DiscardError, LOCKED, gitDiscard, operationText } from "./api";
import { track } from "./ops";

export interface DiscardEvents {
  active: () => boolean;
  status: (text: string) => void;
  refresh: () => Promise<void>;
  save: (paths: string[]) => Promise<{ written: Map<string, string>; failed: string[] }>;
  /** Il file nell'elenco attuale. */
  change: (path: string) => Change | undefined;
  /** Il file su disco è tornato com'era: si aggiornano le sue schede. */
  done: (c: Change) => Promise<void>;
}

const some = (n: number, one: string, many: string) => (n === 1 ? `1 ${one}` : `${n} ${many}`);

/** «si perdono 17 righe aggiunte e 4 tolte», vuoto se il contenuto non cambia. */
function lost({ added, removed }: Change): string {
  if (!added && !removed) return "";
  const parts = [added ? some(added, "riga aggiunta", "righe aggiunte") : "", removed ? (added ? some(removed, "tolta", "tolte") : some(removed, "riga tolta", "righe tolte")) : ""];
  return `${(added ?? 0) + (removed ?? 0) === 1 ? "si perde" : "si perdono"} ${parts.filter(Boolean).join(" e ")}`;
}

export function consequence(c: Change): string {
  const what = lost(c);
  if (c.kind === "added") return "Il file non è nell'ultimo commit: viene spostato nel Cestino.";
  if (c.kind === "deleted") return "Il file viene ripristinato com'era nell'ultimo commit.";
  if (c.kind === "renamed") return `Il file torna a chiamarsi ${c.oldPath}${c.added === null ? ": la versione attuale si perde" : what && `: ${what}`}.`;
  if (c.added === null) return "Il file torna com'era nell'ultimo commit: la versione attuale si perde.";
  return `Il file torna com'era nell'ultimo commit${what && `: ${what}`}.`;
}

function alertFor(name: string, e: DiscardError): Alert {
  if (e.kind === "changed") return { title: `${name} è cambiato su disco: controlla le modifiche e riprova` };
  const why = e.kind === "locked" ? LOCKED : e.kind === "operation" ? operationText(e.name) : e.kind === "failed" ? e.message : e.kind;
  return { title: `Impossibile scartare le modifiche a ${name}: ${why}`, details: (e.kind === "failed" && e.details) || undefined };
}

export async function startDiscard(root: string, project: string, path: string, on: DiscardEvents): Promise<void> {
  const name = fileName(path);
  // Il testo che si può salvare si salva: la conferma conta così le righe che si perdono davvero.
  const saved = await on.save([path]);
  if (saved.written.size) await on.refresh();
  if (!on.active()) return;
  const c = on.change(path);
  if (!c) return on.status(`${name} non ha più modifiche`);
  const notes = [
    saved.failed.length ? "Si perde anche il testo non salvato della scheda aperta." : "",
    c.prepared ? "Si perde anche la versione preparata da un altro programma." : "",
  ].filter(Boolean).join(" ");
  if (!(await confirm({ title: `Scartare le modifiche a ${name}?`, text: consequence(c), note: notes || undefined, ok: "Scarta" }))) return;
  for (let permanent = false; ;) {
    try {
      await track(root, project, "Ripristino", false, () => gitDiscard(root, project, c, permanent));
      await on.done(c);
      await on.refresh();
      on.status(c.kind !== "added" ? `Modifiche a ${name} scartate` : permanent ? `${name} eliminato` : `${name} spostato nel Cestino`);
    } catch (e) {
      const err = (typeof e === "object" && e && "kind" in e ? e : { kind: "failed", message: String(e), details: "" }) as DiscardError;
      if (err.kind === "noTrash") {
        if (!(await confirm({ title: `Il Cestino non è disponibile per ${name}: eliminarlo definitivamente?`, text: "Non si potrà recuperare.", ok: "Elimina definitivamente" }))) return;
        permanent = true;
        continue;
      }
      await on.refresh();
      showAlert(root, alertFor(name, err));
    }
    return;
  }
}
