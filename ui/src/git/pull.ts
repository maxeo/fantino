// Fetch e pull del progetto attivo (REQ-235 - REQ-240, REQ-247, REQ-248). Il pull salva prima il testo delle schede,
// scarica, e poi aggiorna i file senza più poter annullare; le schede si aggiornano come per i cambiamenti esterni.
import { type Alert, showAlert } from "./alert";
import { LOCKED, type PullError, gitFetch, gitPull, operationText, setIdentity } from "./api";
import { askIdentity } from "./identity";
import { track } from "./ops";

export interface PullEvents {
  active: () => boolean;
  status: (text: string) => void;
  refresh: () => Promise<void>;
  /** REQ-195: salva il testo non salvato di tutte le schede del progetto. */
  save: () => Promise<{ failed: string[] }>;
}

const asError = (e: unknown): PullError =>
  (typeof e === "object" && e && "kind" in e ? e : { kind: "failed", message: String(e), details: "" }) as PullError;

/** Riquadro di avviso per un errore di rete o di Git comune a fetch e pull. */
function alertFor(title: string, e: PullError): Alert {
  const fail = (text: string, more: Partial<Alert> = {}): Alert => ({ title, text, ...more });
  switch (e.kind) {
    case "unreachable": return fail(`Impossibile raggiungere ${e.remote}: ${e.reason}`, { details: e.details });
    case "denied": return fail(`Accesso negato da ${e.remote}: controlla le credenziali configurate in Git`, { details: e.details });
    case "locked": return fail(LOCKED);
    case "operation": return fail(operationText(e.name));
    case "noRemotes": return fail("Il repository non ha remoti");
    case "detached": return fail("Non sei su un branch");
    case "noUpstream": return fail(`Il branch ${e.branch} non ha un branch remoto: fai prima un push`);
    case "gone": return fail(`Il branch remoto ${e.upstream} non esiste più`);
    case "moved": return fail("Un altro programma ha cambiato branch o commit durante il pull: nessun file è cambiato. I commit ricevuti restano scaricati.");
    case "touched": return fail("I commit ricevuti cambiano file che hai modificato. Fai il commit o scarta le modifiche di questi file e riprova.", { items: e.files });
    case "conflict": return fail("I commit ricevuti sono in conflitto con i tuoi. Fantino non risolve i conflitti: usa un altro programma.", { items: e.files });
    case "oldGit": return fail(`Per unire i commit ricevuti con i tuoi serve Git 2.38 o successivo (installato: ${e.version}). Aggiorna Git o fai il pull con un altro programma.`);
    case "identity": return fail("Git non sa con quale nome firmare il commit di merge");
    case "failed": return fail(e.message, { details: e.details || undefined });
    default: return fail(e.kind);
  }
}

/** «Fetch» nel menu del branch e nel menu «Git». */
export async function startFetch(root: string, project: string, on: PullEvents): Promise<void> {
  try {
    const f = await track(root, project, "Fetch", true, (p) => gitFetch(root, project, p));
    const [first, ...others] = f.failed;
    if (first) {
      const a = alertFor("Fetch non riuscito", first);
      showAlert(root, { ...a, items: others.map((e) => alertFor("", e).text ?? "") });
    } else on.status(!f.news ? "Fetch completato: nessuna novità" : f.behind ? `Fetch completato: ${f.behind} commit da ricevere` : "Fetch completato: nessun commit da ricevere");
  } catch (e) {
    const err = asError(e);
    if (err.kind === "cancelled") on.status("Fetch annullato");
    else showAlert(root, alertFor("Fetch non riuscito", err));
  }
  void on.refresh();
}

/** «Pull» (Ctrl+T), anche dalla finestra «Push» e dal riquadro «Push rifiutato». */
export async function startPull(root: string, project: string, on: PullEvents): Promise<void> {
  const saved = await on.save();
  if (saved.failed.length) return showAlert(root, { title: "Pull non fatto", text: "Alcuni file non si possono salvare", items: saved.failed });
  for (;;) {
    if (!on.active()) return;
    try {
      const p = await track(root, project, "Pull", true, (percent, lock) => gitPull(root, project, (s) => {
        if (s === "merging") lock("Il pull sta aggiornando i file: non si può più annullare");
        else percent(s.percent);
      }));
      await on.refresh();
      const n = (k: number, one: string, many: string) => `${k} ${k === 1 ? one : many}`;
      on.status(p.received ? `Pull completato: ${n(p.received, "commit ricevuto", "commit ricevuti")}, ${n(p.files, "file cambiato", "file cambiati")}` : "Già aggiornato");
      return;
    } catch (e) {
      const err = asError(e);
      if (err.kind === "identity" && on.active()) {
        const id = await askIdentity(err.name, err.email, "Salva e fai il pull");
        if (!id || !on.active()) return;
        try {
          await setIdentity(root, id.name, id.email);
        } catch (x) {
          return showAlert(root, { title: "Pull non riuscito", text: `Impossibile salvare nome ed email: ${x}` });
        }
        continue;
      }
      await on.refresh();
      if (err.kind === "cancelled") return on.status("Pull annullato");
      const title = err.kind === "touched" || err.kind === "conflict" ? "Pull non fatto" : "Pull non riuscito";
      showAlert(root, alertFor(title, err));
      return;
    }
  }
}
