// Commit dei file scelti nella vista Modifiche (REQ-195, REQ-213 - REQ-219): prima si salva il loro testo, si chiede
// conferma per le versioni preparate da altri programmi, poi Git fa il commit fuori dal thread dell'interfaccia.
import type { Change } from "../api";
import { confirm } from "../dialogs/confirm";
import { type Alert, showAlert } from "./alert";
import { type CommitError, LOCKED, gitCommit, operationText, setIdentity } from "./api";
import { askIdentity } from "./identity";
import { track } from "./ops";

export interface CommitRequest {
  root: string;
  project: string;
  branch: string;
  message: string;
  files: Change[];
}

export interface CommitEvents {
  /** Salva il testo dei file; restituisce quelli scritti e quelli rimasti non salvati, con il motivo. */
  save: (paths: string[]) => Promise<{ written: Map<string, string>; failed: string[] }>;
  status: (text: string) => void;
  /** Rilegge lo stato Git: elenco, colori, schede. */
  refresh: () => Promise<void>;
  active: () => boolean;
  /** Commit riuscito: il messaggio del progetto si svuota. */
  done: () => void;
}

const failed = (text: string, more: Partial<Alert> = {}): Alert => ({ title: "Commit non riuscito", text, ...more });

function alertFor(e: CommitError | string): Alert {
  if (typeof e === "string") return failed(e);
  switch (e.kind) {
    case "changed": return failed("I file selezionati sono cambiati su disco: controlla le modifiche e ripeti il commit", { items: e.files });
    case "locked": return failed(LOCKED);
    case "operation": return failed(operationText(e.name));
    case "hook": return failed("Un controllo del repository lo ha rifiutato", { details: e.details });
    case "moved": return failed("Un altro programma ha cambiato branch o commit mentre si preparava il commit: nessun file è stato committato");
    case "identity": return failed("Git non sa con quale nome firmare i commit");
    default: return failed(e.message, { details: e.details || undefined });
  }
}

export async function runCommit(r: CommitRequest, on: CommitEvents): Promise<void> {
  const saved = await on.save(r.files.map((c) => c.path));
  if (saved.failed.length) return showAlert(r.root, failed("Alcuni file non si possono salvare", { items: saved.failed }));
  if (!on.active()) return;
  const prepared = r.files.filter((c) => c.prepared);
  if (prepared.length && !(await confirm({
    title: "Alcuni file hanno una versione preparata da un altro programma",
    groups: [{ items: prepared.map((c) => c.path) }],
    note: "Il commit conterrà i file come sono su disco; la versione preparata da un altro programma andrà persa.",
    ok: "Committa la versione su disco",
  }))) return;
  // Dopo il salvataggio vale la versione scritta, anche se la conferma arriva più tardi.
  const picks = r.files.map((c) => ({ path: c.path, oldPath: c.oldPath, kind: c.kind, stamp: saved.written.has(c.path) ? "version:" + saved.written.get(c.path) : c.stamp }));
  for (;;) {
    if (!on.active()) return;
    try {
      const done = await track(r.root, r.project, "Commit", false, () => gitCommit(r.root, r.project, r.branch, r.message, picks));
      on.done();
      await on.refresh();
      const during = done.changed.length ? `, ${done.changed.join(", ")} ${done.changed.length > 1 ? "sono cambiati" : "è cambiato"} durante il commit: controlla la cronologia` : "";
      const index = done.index ? `; l'indice di Git non è stato aggiornato: ${done.index}` : "";
      on.status(`Commit ${done.hash}: ${picks.length} file${during}${index}`);
      return;
    } catch (e) {
      const err = e as CommitError;
      if (err?.kind === "identity" && on.active()) {
        const id = await askIdentity(err.name, err.email);
        if (!id || !on.active()) return;
        try {
          await setIdentity(r.root, id.name, id.email);
        } catch (x) {
          return showAlert(r.root, failed(`Impossibile salvare nome ed email: ${x}`));
        }
        continue;
      }
      // I file cambiati da un hook o da un altro programma compaiono aggiornati (REQ-214, REQ-217).
      await on.refresh();
      showAlert(r.root, alertFor(typeof e === "object" && e && "kind" in e ? err : String(e)));
      return;
    }
  }
}
