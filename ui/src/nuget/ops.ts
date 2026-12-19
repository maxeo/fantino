// Operazioni NuGet, al massimo una per progetto (REQ-433): nome, segno di attività e secondi nella barra di stato con
// «Annulla» (REQ-435), segno sulla scheda del progetto, esclusione con la compilazione (REQ-434), conferma alla
// chiusura (REQ-443) e richieste di accesso dei gestori delle credenziali (REQ-461). Un'operazione appartiene al
// progetto aperto con un certo percorso, come la compilazione.
import { type Repo, el, span } from "../api";
import type { Tabs } from "../projects/tabs";
import { type Done, type Kind, type NugetError, type Step, nugetCancel, nugetRun } from "./api";
import { hidePrompt, showPrompt } from "./prompt";

export const NUGET_BUSY = "È in corso un'operazione NuGet";

interface Op { name: string; project: string; started: number; id: number; done: Promise<void> }

const running = new Map<string, Op>();
let requests = 0;
let timer = 0;
let on: { repo: () => Repo | undefined; tabs: Tabs; status: (text: string) => void; changed: () => void };

/** Nome dell'operazione nella barra di stato e nelle conferme (REQ-433, REQ-443). */
const NAMES: Record<Kind, string> = { restore: "Restore", check: "Controllo dei feed" };
const ARTICLE: Record<string, string> = { Restore: "il restore", "Controllo dei feed": "il controllo dei feed" };

export function setupOps(events: typeof on): void {
  on = events;
  const box = span("", "");
  box.id = "nugetop";
  box.hidden = true;
  const cancel = document.createElement("button");
  cancel.textContent = "Annulla";
  cancel.onclick = () => { const p = on.repo()?.project.path; if (p) cancelOp(p); };
  box.append(document.createElement("i"), span("text", ""), cancel);
  box.firstElementChild!.className = "spin step";
  el("gitop").after(box);
}

/** Numero di una richiesta nuova, per interromperla con «Annulla». */
export const nextRequest = (): number => ++requests;

/** Progetti in chiusura, o tutti se si chiude la finestra: lì non parte più nessuna operazione (REQ-443). */
const closing = new Map<string, number>();
let closingAll = 0;

/** La chiusura dei progetti `projects`, o della finestra, è cominciata: fino alla funzione restituita non partono
 * operazioni NuGet in quei progetti. */
function holdNuget(projects?: string[]): () => void {
  if (!projects) closingAll++;
  for (const p of projects ?? []) closing.set(p, (closing.get(p) ?? 0) + 1);
  return () => {
    if (!projects) closingAll--;
    for (const p of projects ?? []) {
      const n = (closing.get(p) ?? 1) - 1;
      if (n) closing.set(p, n);
      else closing.delete(p);
    }
  };
}

/** Esegue `close`, la chiusura dei progetti `projects` o della finestra, senza che nel frattempo partano operazioni
 * NuGet in quei progetti (REQ-443). */
export async function closingNuget<T>(projects: string[] | undefined, close: () => Promise<T>): Promise<T> {
  const release = holdNuget(projects);
  let closed = false;
  try {
    const result = await close();
    closed = result === true;
    return result;
  } finally {
    release();
    // Chiusura annullata: i comandi tornano attivi e i controlli sospesi ripartono. Dopo una chiusura riuscita no,
    // perché il progetto chiuso potrebbe non essere ancora dimenticato.
    if (!closed) on.changed();
  }
}

/** Il progetto aperto con `project` si sta chiudendo. */
export const nugetClosing = (project: string): boolean => closingAll > 0 || closing.has(project);

/** Nel progetto aperto con `project` è in corso un'operazione NuGet. */
export const nugetBusy = (project: string | undefined): boolean => !!project && running.has(project);

/** Parte in corso dell'operazione del progetto, per esempio «Restore». */
export const phaseOf = (project: string): string | undefined => running.get(project)?.name;

/** Barra di stato e segni sulle schede. */
export function paintOps(): void {
  on.tabs.setNuget(new Set(running.keys()));
  const op = running.get(on.repo()?.project.path ?? "");
  el("nugetop").hidden = !op;
  clearInterval(timer);
  if (!op) return;
  const tick = () => { el("nugetop").querySelector(".text")!.textContent = `${op.name} in corso... ${Math.floor((Date.now() - op.started) / 1000)} s`; };
  tick();
  timer = window.setInterval(tick, 1000);
}

/** «Annulla» (REQ-435). */
export function cancelOp(project: string): void {
  const op = running.get(project);
  if (op) void nugetCancel(project, op.id);
}

/** Esegue l'operazione `kind` nel progetto `repo`; `step` riceve l'avanzamento. Restituisce la fine o il motivo
 * dell'errore. */
export async function runOp(repo: Repo, kind: Kind, prerelease: boolean, step: (s: Step) => void): Promise<Done | NugetError> {
  const { path: project, root, name } = repo.project;
  let end = () => {};
  const op: Op = { name: NAMES[kind], project: name, started: Date.now(), id: nextRequest(), done: new Promise((ok) => (end = ok)) };
  running.set(project, op);
  paintOps();
  on.changed();
  try {
    return await nugetRun(project, root, kind, prerelease, op.id, (s) => {
      if (s.kind === "phase") {
        op.name = s.name;
        paintOps();
      } else if (s.kind === "prompt") showPrompt(project, name, s.text, () => cancelOp(project), on.status);
      else if (s.kind === "promptEnd") hidePrompt(project);
      step(s);
    });
  } catch (e) {
    return e as NugetError;
  } finally {
    hidePrompt(project);
    running.delete(project);
    end();
    paintOps();
    on.changed();
  }
}

/** Il progetto aperto con `project` è attivo, altrimenti i messaggi cominciano con il suo nome. */
export function sayFor(project: string, name: string): (text: string) => void {
  return (text) => on.status(on.repo()?.project.path === project ? text : `${name} - ${text}`);
}

/** Operazioni da interrompere prima di chiudere i progetti `projects`, o la finestra (REQ-443): progetto, nome del
 * progetto, riga della conferma e interruzione, che aspetta la fine. */
export function nugetGuard(projects?: string[]): { project: string; name: string; title: string; stop: () => Promise<void> }[] {
  return [...running].filter(([p]) => !projects || projects.includes(p)).map(([p, op]) => ({
    project: p,
    name: op.project,
    title: `Nel progetto ${op.project} è in corso ${ARTICLE[op.name] ?? op.name}`,
    stop: async () => { cancelOp(p); await op.done; },
  }));
}
