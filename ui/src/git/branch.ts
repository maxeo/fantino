// Cambio di branch (REQ-195, REQ-253 - REQ-255, REQ-258) e finestra «Nuovo branch» (REQ-256, REQ-257).
import { type Status, span } from "../api";
import { dayTime } from "../blame/column";
import { choose } from "../dialogs/confirm";
import { type Alert, showAlert } from "./alert";
import { type BranchError, LOCKED, type Target, gitBranches, gitNewBranch, gitSwitch, operationText } from "./api";
import { track } from "./ops";

export interface BranchEvents {
  active: () => boolean;
  status: (text: string) => void;
  refresh: () => Promise<void>;
  save: () => Promise<{ failed: string[] }>;
}

const NAME = "Nome non valido: niente spazi né i caratteri ~ ^ : ? * [ \\, non può iniziare con - né finire con . o con .lock, né contenere ..";
const asError = (e: unknown): BranchError =>
  (typeof e === "object" && e && "kind" in e ? e : { kind: "failed", message: String(e), details: "" }) as BranchError;

function alertFor(title: string, e: BranchError): Alert {
  const fail = (text: string, more: Partial<Alert> = {}): Alert => ({ title, text, ...more });
  switch (e.kind) {
    case "operation": return fail(operationText(e.name));
    case "locked": return fail(LOCKED);
    case "moved": return fail("Un altro programma ha cambiato branch o commit: il branch e i file sono rimasti come li ha lasciati");
    case "notLinked": return fail(`Esiste già un branch locale ${e.name} non collegato a ${e.remote}`);
    case "elsewhere": return fail(`Il branch ${e.name} è già aperto in un'altra cartella: ${e.path}`);
    case "exists": return fail(`Esiste già il branch ${e.name}`);
    case "invalid": return fail(NAME);
    case "failed": return fail(e.message, { details: e.details || undefined });
    default: return fail(e.kind);
  }
}

/** «new»: l'utente vuole prima un branch per i commit che resterebbero senza (REQ-258). */
export async function startSwitch(root: string, project: string, to: Target, on: BranchEvents): Promise<"new" | void> {
  const saved = await on.save();
  if (saved.failed.length) return showAlert(root, { title: "Cambio di branch non fatto", text: "Alcuni file non si possono salvare", items: saved.failed });
  for (let leave: string | null = null; ;) {
    if (!on.active()) return;
    try {
      const s = await track(root, project, "Cambio di branch", false, () => gitSwitch(root, project, to, leave));
      await on.refresh();
      const kept = s.kept ? ", le modifiche non committate sono rimaste" : "";
      const behind = to.kind === "remote" && s.behind ? `. ${s.name} ha ${s.behind} commit da ricevere: fai un pull` : "";
      on.status((s.created ? `Creato ${s.name} da ${to.name}` : `Passato a ${s.name}`) + kept + behind);
      return;
    } catch (e) {
      const err = asError(e);
      if (err.kind === "orphans" && on.active()) {
        const more = err.total - err.commits.length;
        const answer = await choose({
          title: "Alcuni commit non sono su nessun branch",
          groups: [{ items: [...err.commits.map((c) => `${c.hash}  ${c.subject}  (${c.author}, ${dayTime(c)})`), ...(more ? [`e altri ${more} commit`] : [])] }],
          note: `Passando a ${to.name} non saranno più visibili in Fantino. Per tenerli crea prima un branch.`,
          ok: "Crea un branch...", other: "Cambia comunque",
        });
        if (answer === "ok") return "new";
        if (answer !== "other") return;
        leave = err.head;
        continue;
      }
      await on.refresh();
      showAlert(root, err.kind === "touched" ? {
        title: "Cambio di branch non fatto",
        text: `${to.name} ha versioni diverse di file che hai modificato. Fai il commit o scarta le modifiche di questi file e riprova.`,
        items: err.files,
      } : alertFor("Cambio di branch non fatto", err));
      return;
    }
  }
}

/** Le regole di `git check-ref-format`: si controllano mentre si scrive. */
const invalid = (n: string) =>
  /[~^:?*[\\\x00-\x20\x7f]|\.\.|@\{|\/\/|^[-/.]|\/\.|[/.]$|\.lock(\/|$)/.test(n) || n === "HEAD";

export async function newBranch(root: string, project: string, status: Status, on: BranchEvents): Promise<void> {
  const from = status.branch || status.commit;
  const names = await gitBranches(root, false).then((b) => b.locals.map((l) => l.name), () => []);
  if (!on.active()) return;
  const made = await askBranch(from, names);
  if (!made || !on.active()) return;
  if (made.go) {
    const saved = await on.save();
    if (saved.failed.length) return showAlert(root, { title: "Branch non creato", text: "Alcuni file non si possono salvare", items: saved.failed });
    if (!on.active()) return;
  }
  try {
    await track(root, project, "Creazione del branch", false, () => gitNewBranch(root, project, made.name, made.go));
    await on.refresh();
    on.status(`Creato ${made.name} da ${from}`);
  } catch (e) {
    await on.refresh();
    showAlert(root, alertFor("Branch non creato", asError(e)));
  }
}

function askBranch(from: string, names: string[]): Promise<{ name: string; go: boolean } | undefined> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm identity new-branch";
  const box = document.createElement("label");
  const input = document.createElement("input");
  input.spellcheck = false;
  input.autocomplete = "off";
  const error = span("error", "");
  box.append(span("label", "Nome"), input, error);
  const go = document.createElement("input");
  go.type = "checkbox";
  go.checked = true;
  const goBox = document.createElement("label");
  goBox.className = "go";
  goBox.append(go, "Passa al nuovo branch");
  const button = (text: string, value: string) => {
    const b = document.createElement("button");
    b.textContent = text;
    b.onclick = () => dialog.close(value);
    return b;
  };
  const ok = button("Crea", "ok");
  ok.className = "primary";
  const check = () => {
    const n = input.value;
    const same = names.find((b) => b.toLowerCase() === n.toLowerCase());
    error.textContent = !n ? "Scrivi il nome del branch" : invalid(n) ? NAME : same ? `Esiste già il branch ${same}` : "";
    ok.disabled = !!error.textContent;
  };
  input.oninput = check;
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  buttons.append(ok, button("Annulla", ""));
  dialog.append(span("title", "Nuovo branch"), span("text", `Parte da ${from}`), box, goBox, buttons);
  dialog.addEventListener("keydown", (k) => {
    if (k.key !== "Enter" || !(k.target instanceof HTMLInputElement)) return;
    k.preventDefault();
    if (!ok.disabled) dialog.close("ok");
  });
  check();
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(dialog.returnValue === "ok" ? { name: input.value, go: go.checked } : undefined);
    });
    dialog.showModal();
    input.focus();
  });
}
