// Operazioni Git in corso, una per progetto (REQ-192): segno di attività nella barra di stato e sulle schede, «Annulla»
// quando si può interrompere, attesa o interruzione prima di chiudere (REQ-201).
import { el } from "../api";
import { runGuard } from "../build/runner";
import { confirm } from "../dialogs/confirm";
import { clearAlert } from "./alert";
import { BUSY, gitCancel } from "./api";

interface Running {
  /** Nome nella barra di stato, per esempio «Push». */
  name: string;
  cancellable: boolean;
  /** Non si può più annullare: il motivo, per il suggerimento di «Annulla» (REQ-247). */
  locked?: string;
  percent?: number;
  project: string;
  done: Promise<void>;
}

const running = new Map<string, Running>();
let active = (): string | undefined => undefined;
let changed = () => {};

/** `root`: progetto attivo; `changed`: inizia o finisce un'operazione. */
export function setupOps(on: { root: () => string | undefined; changed: () => void }): void {
  active = on.root;
  changed = on.changed;
  el("gitop").querySelector("button")!.onclick = () => {
    const root = active();
    const r = root ? running.get(root) : undefined;
    if (root && r?.cancellable && !r.locked) void gitCancel(root);
  };
}

/** Esegue `work` come operazione del progetto `root`; il riquadro di avviso precedente sparisce (REQ-193). `work` riceve
 * l'avanzamento e `lock`, da chiamare quando l'operazione non si può più annullare. */
export async function track<T>(root: string, project: string, name: string, cancellable: boolean,
  work: (progress: (p: number) => void, lock: (why: string) => void) => Promise<T>): Promise<T> {
  if (running.has(root)) throw BUSY;
  let end = () => {};
  const r: Running = { name, cancellable, project, done: new Promise((ok) => (end = ok)) };
  running.set(root, r);
  clearAlert(root);
  paintOp();
  changed();
  try {
    return await work((p) => {
      r.percent = p;
      paintOp();
    }, (why) => {
      r.locked = why;
      r.percent = undefined;
      paintOp();
    });
  } finally {
    running.delete(root);
    end();
    paintOp();
    changed();
  }
}

export const busy = (root: string | undefined) => !!root && running.has(root);
export const busyRoots = () => new Set(running.keys());

/** Barra di stato: «Push in corso... 45%» con il segno di attività e, se si può, «Annulla». */
export function paintOp(): void {
  const r = running.get(active() ?? "");
  const box = el("gitop");
  box.hidden = !r;
  if (!r) return;
  box.querySelector(".text")!.textContent = `${r.name} in corso...${r.percent === undefined ? "" : ` ${r.percent}%`}`;
  const cancel = box.querySelector("button")!;
  cancel.hidden = !r.cancellable;
  cancel.disabled = !!r.locked;
  cancel.title = r.locked ?? "";
}

/** REQ-201: prima di chiudere i progetti `asked`, o la finestra, si attende o si interrompe la loro operazione. Prima
 * ancora si fermano le compilazioni in corso, che appartengono al percorso del progetto (REQ-319). */
export async function closeGuard(asked?: { root: string; path: string }[]): Promise<boolean> {
  if (!(await runGuard(asked?.map((p) => p.path)))) return false;
  for (const root of asked?.map((p) => p.root) ?? [...running.keys()]) {
    const r = running.get(root);
    if (!r) continue;
    const what = r.name.toLowerCase();
    if (!r.cancellable || r.locked) {
      if (!(await confirm({ title: `Attendi la fine del ${what}`, text: `Progetto ${r.project}`, ok: "", wait: r.done }))) return false;
      continue;
    }
    if (!(await confirm({ title: `È in corso il ${what} nel progetto ${r.project}`, ok: "Interrompi e chiudi" }))) return false;
    if (running.get(root) === r) {
      await gitCancel(root);
      await r.done;
    }
  }
  return true;
}
