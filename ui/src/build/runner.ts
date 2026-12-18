// Compilazione del progetto attivo (REQ-310 - REQ-340): barra di esecuzione con «Compila» e «Ferma», menu «Esegui»,
// scorciatoie, barra di stato, segno sulla scheda del progetto, riquadro di avviso e conferma alla chiusura.
import { listen } from "@tauri-apps/api/event";
import { type Repo, el, filesExist, fullPath, openUrl, span } from "../api";
import { confirm } from "../dialogs/confirm";
import type { Files } from "../files/session";
import { type Alert, clearAlert, showAlert } from "../git/alert";
import type { MenuItem } from "../menu/context";
import type { Tabs } from "../projects/tabs";
import { type Batch, type BuildError, type Diagnostic, type Finished, buildRun, buildStop } from "./api";
import "./build.css";
import type { Link } from "./output";
import { BuildPanel } from "./panel";

export interface BuildEvents {
  /** Progetto attivo, assente senza progetto o se non esiste più su disco. */
  repo: () => Repo | undefined;
  files: Files;
  tabs: Tabs;
  status: (text: string) => void;
}

interface Run { project: string; started: number; done: Promise<void> }

const NOT_NET = "Il progetto non contiene progetti .NET";
const BUSY = "È in corso una compilazione";
const DOWNLOAD = "https://dotnet.microsoft.com/download";
const CLASSIC = "La soluzione contiene progetti nel formato classico: per compilarla può servire Visual Studio o Build Tools for Visual Studio";
const HAMMER = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><path d="m9.2 6.8-6.6 6.6a1.1 1.1 0 0 0 1.5 1.5l6.6-6.6M7.4 3.6l2.3-2.1 4.9 4.9-2.1 2.3-1.6-1.6-.9.9-2.6-2.6.9-.9z"/></svg>';
const SQUARE = '<svg width="16" height="16" viewBox="0 0 16 16"><rect x="3.5" y="3.5" width="9" height="9" rx="1" fill="currentColor"/></svg>';

const running = new Map<string, Run>();
let on: BuildEvents;
let panel: BuildPanel;
let compileButton: HTMLButtonElement;
let stopButton: HTMLButtonElement;
let timer = 0;

/** Cosa compila «Compila» (REQ-333): la soluzione, o l'unico progetto .NET della cartella; altrimenti il motivo. */
function target(r: Repo): { path?: string; why?: string } {
  if (/\.slnx?$/i.test(r.project.path)) return { path: r.project.path };
  const projects = r.files.filter((f) => /\.(cs|fs|vb)proj$/i.test(f));
  if (!projects.length) return { why: NOT_NET };
  if (projects.length > 1) return { why: "La cartella contiene più progetti .NET: crea una configurazione" };
  return { path: fullPath(r.project.root, projects[0]) };
}

/** Perché ora non si può compilare (REQ-310, REQ-315, REQ-333). */
function compileBlock(): string | undefined {
  const r = on.repo();
  if (!r) return "Nessun progetto aperto";
  return target(r).why ?? (running.has(r.project.root) ? BUSY : undefined);
}

/** «Ferma» è attivo solo con una compilazione in corso nel progetto attivo (REQ-321). */
function stopBlock(): string | undefined {
  const r = on.repo();
  if (!r) return "Nessun progetto aperto";
  if (target(r).why === NOT_NET) return NOT_NET;
  return running.has(r.project.root) ? undefined : "Nessuna compilazione in corso";
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
const errors = (n: number) => plural(n, "errore", "errori");
const warnings = (n: number) => plural(n, "avviso", "avvisi");

function duration(ms: number): string {
  if (ms < 60_000) return `${(ms / 1000).toFixed(1).replace(".", ",")} s`;
  return `${Math.floor(ms / 60_000)} min ${Math.round((ms % 60_000) / 1000)} s`;
}

function button(label: string, icon: string, run: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.ariaLabel = label;
  b.innerHTML = icon;
  b.onmousedown = (e) => e.preventDefault();
  b.onclick = run;
  return b;
}

export function setupBuild(events: BuildEvents): void {
  on = events;
  panel = new BuildPanel({ open: (d, focus) => void openDiagnostic(d, focus), link: (l) => void openLink(l), back: () => on.files.focus() });
  compileButton = button("Compila", HAMMER, () => void compile());
  stopButton = button("Ferma", SQUARE, stop);
  stopButton.className = "stop";
  // Il suggerimento sta su un contenitore: un pulsante disattivato non lo mostra.
  const bar = document.createElement("div");
  bar.id = "runbar";
  bar.append(span("", ""), span("", ""));
  bar.children[0].append(compileButton);
  bar.children[1].append(stopButton);
  el("btn-search").before(bar);
  const progress = document.createElement("span");
  progress.id = "buildop";
  progress.hidden = true;
  progress.append(document.createElement("i"), span("text", ""));
  progress.firstElementChild!.className = "spin step";
  el("gitop").after(progress);
  on.tabs.activated(() => {
    void panel.enter(on.repo()?.project.root);
    paint();
  });
  void listen<Batch>("build-output", (e) => panel.batch(e.payload));
  paint();
}

/** Barra di esecuzione, barra di stato e segni sulle schede. */
function paint(): void {
  const r = on.repo();
  const bar = el("runbar");
  bar.hidden = !r || target(r).why === NOT_NET;
  const c = compileBlock();
  const s = stopBlock();
  compileButton.disabled = !!c;
  (compileButton.parentElement as HTMLElement).title = c && c !== NOT_NET ? c : "Compila (Ctrl+F9)";
  stopButton.disabled = !!s;
  (stopButton.parentElement as HTMLElement).title = "Ferma (Ctrl+F2)";
  on.tabs.setBuilding(new Set(running.keys()));
  const run = r && running.get(r.project.root);
  el("buildop").hidden = !run;
  clearInterval(timer);
  if (!run) return;
  const tick = () => { el("buildop").querySelector(".text")!.textContent = `Compilazione in corso... ${Math.floor((Date.now() - run.started) / 1000)} s`; };
  tick();
  timer = window.setInterval(tick, 1000);
}

/** «Compila» (REQ-333): salva i file del progetto (REQ-317) e compila. */
async function compile(): Promise<void> {
  const r = on.repo();
  if (!r || compileBlock()) return;
  const { root, name } = r.project;
  const path = target(r).path!;
  let end = () => {};
  running.set(root, { project: name, started: Date.now(), done: new Promise((ok) => (end = ok)) });
  clearAlert(root);
  paint();
  const say = (text: string) => on.status(on.repo()?.project.root === root ? text : `${name} - ${text}`);
  try {
    const saved = await on.files.saveFiles();
    if (saved.failed.length) {
      showAlert(root, { title: "Compilazione non avviata: alcuni file non sono stati salvati", items: saved.failed });
      return;
    }
    const f = await buildRun(root, path, new Date().toLocaleTimeString("it-IT"));
    report(root, f, say);
  } catch (e) {
    failed(root, e as BuildError, say);
  } finally {
    running.delete(root);
    end();
    paint();
  }
}

/** Barra di stato, pannello e riquadro di avviso alla fine (REQ-334, REQ-339, REQ-340, REQ-314). */
function report(root: string, f: Finished, say: (text: string) => void): void {
  if (f.stopped) return say("Compilazione fermata");
  if (f.ok) return say(`Compilazione riuscita in ${duration(f.millis)}${f.warnings ? `: ${warnings(f.warnings)}` : ""}`);
  say(`Compilazione non riuscita: ${errors(f.errors)}, ${warnings(f.warnings)}`);
  if (on.repo()?.project.root === root) panel.show(false);
  const alert: Alert | undefined = f.locked
    ? { title: "Compilazione non riuscita: alcuni file di output sono usati da un altro programma", items: f.lockers, text: f.classic ? CLASSIC : undefined }
    : f.classic ? { title: "Compilazione non riuscita", text: CLASSIC } : undefined;
  if (alert) showAlert(root, alert);
}

/** La compilazione non è partita (REQ-312, REQ-313). */
function failed(root: string, e: BuildError, say: (text: string) => void): void {
  const download = { label: "Scarica .NET SDK", run: () => void openUrl(DOWNLOAD).catch((x) => say(String(x))) };
  if (e?.kind === "noSdk") showAlert(root, { title: ".NET SDK non trovato: installalo per compilare e avviare", action: download });
  else if (e?.kind === "globalJson") showAlert(root, { title: `La soluzione chiede il .NET SDK ${e.version} (global.json), che non è installato`, details: e.details, action: download });
  else showAlert(root, { title: "Compilazione non avviata", text: e?.kind === "failed" ? e.message : String(e) });
}

/** «Ferma» (REQ-339). */
function stop(): void {
  const root = on.repo()?.project.root;
  if (root && running.has(root)) void buildStop(root);
}

/** Apre il file di un errore alla sua riga e colonna (REQ-337). */
async function openDiagnostic(d: Diagnostic, focus: boolean): Promise<void> {
  if (!d.file) return;
  const r = on.repo();
  if (!r || !d.path) return on.status(`Il file è fuori dal progetto: ${d.file}`);
  const [exists] = await filesExist(r.project.root, [d.path]).catch(() => [false]);
  if (!exists) return on.status(`File non trovato: ${d.file}`);
  await openAt(d.path, d.line ?? undefined, d.column ?? undefined);
  if (!focus) panel.panel.querySelector<HTMLElement>(".list")?.focus();
}

/** Collegamento nell'output (REQ-332): i file li ha già controllati l'output. */
async function openLink(l: Link): Promise<void> {
  if ("url" in l) return void openUrl(l.url).catch((e) => on.status(String(e)));
  await openAt(l.path, l.line, l.column);
}

async function openAt(path: string, line?: number, column?: number): Promise<void> {
  await on.files.open(path, line);
  const view = on.files.view;
  if (!view || !line || !column) return;
  const at = view.state.doc.line(Math.min(line, view.state.doc.lines));
  view.dispatch({ selection: { anchor: Math.min(at.from + column - 1, at.to) }, scrollIntoView: true });
}

/** Menu «Esegui» (REQ-325). */
export function runItems(): MenuItem[] {
  const c = compileBlock();
  const s = stopBlock();
  return [
    { label: "Compila", keys: "Ctrl+F9", disabled: !!c, title: c, run: () => void compile() },
    { label: "Ferma", keys: "Ctrl+F2", disabled: !!s, title: s, run: stop },
  ];
}

/** «Compilazione» nel menu «Visualizza» (REQ-327). */
export function buildViewItem(usable: boolean): MenuItem {
  return { label: "Compilazione", disabled: !usable, run: () => panel.toggle() };
}

/** Ctrl+F9, Ctrl+F2 e, nel pannello, Ctrl+F (REQ-7, REQ-329); vero se il tasto è stato usato. `blocked`: c'è una
 * finestra aperta. */
export function buildKey(e: KeyboardEvent, blocked: boolean): boolean {
  const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey;
  if (!ctrl || !on) return false;
  if (e.key === "F9") { if (!blocked && !compileBlock()) void compile(); }
  else if (e.key === "F2") { if (!blocked && !stopBlock()) stop(); }
  else if ((e.code === "KeyF" || e.code === "KeyR") && panel.has(document.activeElement)) { if (e.code === "KeyF") panel.find(); }
  else return false;
  return true;
}

/** REQ-319: prima di chiudere i progetti `roots`, o la finestra, si fermano le loro compilazioni con una conferma. */
export async function runGuard(roots?: string[]): Promise<boolean> {
  const list = [...running].filter(([root]) => !roots || roots.includes(root));
  if (!list.length) return true;
  const one = (project: string) => `Nel progetto ${project} è in corso una compilazione`;
  const ok = roots?.length === 1
    ? await confirm({ title: one(list[0][1].project), ok: "Ferma e chiudi" })
    : await confirm({ title: "Compilazioni in corso", groups: [{ items: list.map(([, r]) => one(r.project)) }], ok: "Ferma e chiudi" });
  if (!ok) return false;
  for (const [root, r] of list) {
    void buildStop(root);
    await r.done;
  }
  return true;
}
