// Push del branch corrente (REQ-241 - REQ-248): finestra con destinazione e commit da inviare, poi l'invio, che si può
// annullare dalla barra di stato. Il push non è mai forzato.
import { span } from "../api";
import { dayTime } from "../blame/column";
import { type Alert, showAlert } from "./alert";
import { LOCKED, type Plan, type PushError, gitPush, operationText, pushPlan } from "./api";
import { track } from "./ops";

export interface PushEvents {
  active: () => boolean;
  status: (text: string) => void;
  refresh: () => Promise<void>;
  /** «Pull» del riquadro «Push rifiutato» (REQ-244). */
  pull: () => void;
}

/** Ctrl+Shift+K, «Push...» nel menu del branch e nel menu «Git». «pull»: scelto «Pull» nella finestra (REQ-243). */
export async function startPush(root: string, project: string, on: PushEvents): Promise<"pull" | void> {
  let plan: Plan;
  try {
    plan = await pushPlan(root, null);
  } catch (e) {
    return report(root, "origin", e, on);
  }
  // REQ-243: niente da inviare, la finestra non si apre.
  if (!on.active()) return;
  if (!plan.new && !plan.link && !plan.total && !plan.behind) return on.status(`Niente da inviare: ${plan.branch} è allineato a ${plan.remote}/${plan.target}`);
  const chosen = await pushDialog(root, plan);
  if (!chosen || !on.active()) return;
  if (chosen === "pull") return "pull";
  try {
    await track(root, project, "Push", true, (p) => gitPush(root, project, chosen, p));
    on.status(`Push completato: ${chosen.total} commit su ${chosen.remote}/${chosen.target}`);
  } catch (e) {
    report(root, chosen.remote, e, on);
  }
  // Lo stato viene riletto anche dal watcher. Il risultato è già disponibile e si può riprovare.
  void on.refresh();
}

function report(root: string, remote: string, e: unknown, on: PushEvents): void {
  const err = (typeof e === "object" && e && "kind" in e ? e : { kind: "failed", message: String(e), details: "" }) as PushError;
  const fail = (text: string, more: Partial<Alert> = {}) => showAlert(root, { title: "Push non riuscito", text, ...more });
  switch (err.kind) {
    case "noRemotes": return on.status("Il repository non ha remoti");
    case "detached": return on.status("Non sei su un branch");
    case "cancelled":
      on.status("Push annullato");
      return showAlert(root, { title: "Push annullato", text: "Controlla con un fetch se il remoto ha ricevuto i commit" });
    case "behind": return showAlert(root, { title: "Push rifiutato", text: "Il branch remoto ha commit che non hai. Fai prima un pull.", details: err.details, action: { label: "Pull", run: on.pull } });
    case "rejected": return showAlert(root, { title: `Push rifiutato da ${remote}`, text: err.reason, details: err.details });
    case "unreachable": return fail(`Impossibile raggiungere ${remote}: ${err.reason}`, { details: err.details });
    case "denied": return fail(`Accesso negato da ${remote}: controlla le credenziali configurate in Git`, { details: err.details });
    case "locked": return fail(LOCKED);
    case "operation": return fail(operationText(err.name));
    default: return fail(err.message, { details: err.details || undefined });
  }
}

/** Finestra «Push» (REQ-241, REQ-242, REQ-243): il piano scelto, «pull» o `undefined` con «Annulla». */
function pushDialog(root: string, first: Plan): Promise<Plan | "pull" | undefined> {
  let plan = first;
  const dialog = document.createElement("dialog");
  dialog.className = "confirm push";
  const dest = document.createElement("div");
  dest.className = "dest";
  const warn = document.createElement("div");
  warn.className = "warn";
  const warnText = span("text", "");
  // REQ-243: chiude la finestra e avvia il pull.
  const pull = document.createElement("button");
  pull.textContent = "Pull";
  pull.onclick = () => dialog.close("pull");
  warn.append(warnText, pull);
  const list = document.createElement("div");
  list.className = "list";
  const ok = document.createElement("button");
  ok.className = "primary";
  ok.textContent = "Push";
  ok.onclick = () => dialog.close("ok");
  const cancel = document.createElement("button");
  cancel.textContent = "Annulla";
  cancel.onclick = () => dialog.close("");
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(ok, cancel);
  // Con più remoti e nessuno chiamato origin si sceglie il remoto; i commit da inviare dipendono dalla scelta.
  const select = document.createElement("select");
  select.append(...first.remotes.map((r) => new Option(r, r)));
  select.onchange = async () => {
    ok.disabled = pull.disabled = true;
    const asked = select.value;
    const next = await pushPlan(root, asked).catch(() => undefined);
    if (select.value === asked && dialog.open) {
      ok.disabled = !next;
      if (!next) {
        warn.hidden = false;
        pull.hidden = true;
        warnText.textContent = "Impossibile aggiornare la destinazione. Riapri la finestra Push.";
        return;
      }
      plan = next;
      draw();
    }
  };
  const draw = () => {
    const target = `${plan.target}${plan.new ? " (nuovo)" : ""}`;
    if (plan.choose) {
      select.value = plan.remote;
      dest.replaceChildren(`${plan.branch} → `, select, ` / ${target}`);
    } else dest.textContent = `${plan.branch} → ${plan.remote}/${target}`;
    warnText.textContent = plan.behind ? `Il branch remoto ha ${plan.behind} commit che non hai: il push sarà rifiutato. Fai prima un pull.` : "";
    warn.hidden = !plan.behind;
    pull.hidden = !plan.behind;
    pull.disabled = plan.link;
    pull.title = plan.link ? `Il branch ${plan.branch} non ha un branch remoto: fai prima un push` : "";
    list.replaceChildren(...plan.commits.map((c) => {
      const row = document.createElement("div");
      row.className = "commit-row";
      row.append(span("hash", c.hash), span("subject", c.subject), span("author", c.author), span("when", dayTime(c)));
      return row;
    }));
    if (plan.total > plan.commits.length) list.append(span("more", `e altri ${plan.total - plan.commits.length} commit`));
    list.hidden = !plan.total;
  };
  draw();
  dialog.append(span("title", "Push"), dest, warn, list, buttons);
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(dialog.returnValue === "ok" ? plan : dialog.returnValue === "pull" ? "pull" : undefined);
    });
    dialog.showModal();
    ok.focus();
  });
}
