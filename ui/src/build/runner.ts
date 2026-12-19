// Compilazione del progetto attivo (REQ-310 - REQ-340): barra di esecuzione con «Compila» e «Ferma», menu «Esegui»,
// scorciatoie, barra di stato, segno sulla scheda del progetto, riquadro di avviso e conferma alla chiusura. Una
// compilazione appartiene al progetto aperto con un certo percorso (`project.path`): due soluzioni nella stessa cartella
// sono due progetti.
import { listen } from "@tauri-apps/api/event";
import { type Repo, el, filesExist, fullPath, openUrl, span } from "../api";
import { confirm } from "../dialogs/confirm";
import type { Files } from "../files/session";
import { type Alert, buildAlert, clearAlert, showAlert } from "../git/alert";
import type { MenuItem } from "../menu/context";
import type { Tabs } from "../projects/tabs";
import { type Batch, type BuildError, type Diagnostic, type Finished, type Problems, buildForget, buildProblems, buildRun, buildStop } from "./api";
import "./build.css";
import type { Link } from "./output";
import { BuildPanel } from "./panel";
import { NUGET_BUSY, closingNuget, nugetBusy, nugetGuard } from "../nuget/ops";
import { forgetNuget, nugetChanged } from "../nuget/panel";

export interface BuildEvents {
  /** Progetto attivo, assente senza progetto o se non esiste più su disco. */
  repo: () => Repo | undefined;
  files: Files;
  tabs: Tabs;
  status: (text: string) => void;
}

/** Ciò che aggiunge l'avvio delle app (REQ-319, REQ-333, REQ-341, REQ-358), impostato da `run/runner`. */
export interface AppHooks {
  /** Configurazione dell'app avviata, o in avvio anche mentre compila, nel progetto aperto con il percorso `project`. */
  running: (project: string) => string | undefined;
  /** Progetti con un'app avviata o in avvio, per la conferma alla chiusura; `starting`: l'avvio sta ancora compilando o
   * facendo partire l'app. */
  apps: () => { project: string; name: string; config: string; starting: boolean }[];
  /** Ferma l'app del progetto: niente se si è fermata, altrimenti il motivo, senza mostrarlo (REQ-359). */
  stop: (project: string) => Promise<string | undefined>;
  /** File di progetto .NET della configurazione scelta, relativo alla cartella del progetto. */
  chosen: (project: string) => string | undefined;
  /** È cambiato lo stato della compilazione. */
  paint: () => void;
}

let hooks: AppHooks = { running: () => undefined, apps: () => [], stop: async () => undefined, chosen: () => undefined, paint: () => {} };

export function setAppHooks(h: AppHooks): void {
  hooks = h;
}

/** Compilazione chiesta: `id` è il numero della richiesta; `stopped`: «Ferma» è arrivato, anche durante il salvataggio. */
interface Run { name: string; root: string; started: number; done: Promise<void>; id: number; stopped: boolean }

const NOT_NET = "Il progetto non contiene progetti .NET";
const BUSY = "È in corso una compilazione";
const DOWNLOAD = "https://dotnet.microsoft.com/download";
const CLASSIC = "La soluzione contiene progetti nel formato classico: per compilarla può servire Visual Studio o Build Tools for Visual Studio";
const HAMMER = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><path d="m9.2 6.8-6.6 6.6a1.1 1.1 0 0 0 1.5 1.5l6.6-6.6M7.4 3.6l2.3-2.1 4.9 4.9-2.1 2.3-1.6-1.6-.9.9-2.6-2.6.9-.9z"/></svg>';
const SQUARE = '<svg width="16" height="16" viewBox="0 0 16 16"><rect x="3.5" y="3.5" width="9" height="9" rx="1" fill="currentColor"/></svg>';

/** Compilazioni in corso, per percorso del progetto. */
const running = new Map<string, Run>();
/** Chiusure confermate e non ancora finite (REQ-319): i progetti, o tutti per la finestra. Lì non parte più nulla. */
const closing: (string[] | undefined)[] = [];
const isClosing = (project: string) => closing.some((c) => !c || c.includes(project));
let requests = 0;
/** Ultima apertura chiesta da un errore o da un collegamento: una risposta più vecchia non sposta nulla. */
let opening = 0;
let on: BuildEvents;
let panel: BuildPanel;
let compileButton: HTMLButtonElement;
let stopButton: HTMLButtonElement;
let timer = 0;

/** Cosa compila «Compila» (REQ-333): la soluzione, o il progetto .NET della configurazione scelta, o l'unico della
 * cartella; altrimenti il motivo. */
export function target(r: Repo): { path?: string; why?: string } {
  if (/\.slnx?$/i.test(r.project.path)) return { path: r.project.path };
  const projects = r.files.filter((f) => /\.(cs|fs|vb)proj$/i.test(f));
  if (!projects.length) return { why: NOT_NET };
  const chosen = hooks.chosen(r.project.path);
  if (chosen && projects.includes(chosen)) return { path: fullPath(r.project.root, chosen) };
  if (projects.length > 1) return { why: "La cartella contiene più progetti .NET: crea una configurazione" };
  return { path: fullPath(r.project.root, projects[0]) };
}

/** Perché ora non si può compilare (REQ-310, REQ-315, REQ-333, REQ-434). */
function compileBlock(): string | undefined {
  const r = on.repo();
  if (!r) return "Nessun progetto aperto";
  return target(r).why ?? (running.has(r.project.path) ? BUSY : nugetBusy(r.project.path) ? NUGET_BUSY : undefined);
}

/** Conferme aperte che fermano l'app per compilare o riavviare, per progetto: da lì finché la compilazione non parte
 * nel progetto non partono controlli NuGet (REQ-341, REQ-361, REQ-434). */
const holds = new Map<string, number>();

/** Sospende i controlli NuGet nel progetto fino alla funzione restituita. */
export function holdBuild(project: string): () => void {
  holds.set(project, (holds.get(project) ?? 0) + 1);
  let held = true;
  return () => {
    if (!held) return;
    held = false;
    const n = (holds.get(project) ?? 1) - 1;
    if (n) holds.set(project, n);
    else holds.delete(project);
    buildChanged();
  };
}

/** Nel progetto aperto con `project` è in corso una compilazione, anche quella di un avvio, che si conta da quando è
 * chiesto finché l'app non è partita o l'avvio non è fallito, o sta per cominciare (REQ-434). */
export const buildBusy = (project: string): boolean =>
  running.has(project) || holds.has(project) || hooks.apps().some((a) => a.project === project && a.starting);

/** Ferma l'app del progetto e, se non si ferma, mostra il motivo nel suo riquadro di avviso; vero se si è fermata. */
async function stopApp(project: string): Promise<boolean> {
  const why = await hooks.stop(project);
  if (why) showAlert(buildAlert(project), { title: why });
  return !why;
}

/** «Ferma» è attivo solo con una compilazione in corso nel progetto attivo (REQ-321), anche se nel frattempo il
 * progetto non è più .NET. */
function stopBlock(): string | undefined {
  const r = on.repo();
  if (!r) return "Nessun progetto aperto";
  if (running.has(r.project.path) || hooks.running(r.project.path)) return undefined;
  return target(r).why === NOT_NET ? NOT_NET : "Nessuna compilazione o app avviata";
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
    const r = on.repo();
    void panel.enter(r?.project.path, r?.project.root);
    paint();
  });
  void listen<Batch>("build-output", (e) => panel.batch(e.payload));
  paint();
}

/** Barra di esecuzione, barra di stato e segni sulle schede. */
function paint(): void {
  const r = on.repo();
  const bar = el("runbar");
  bar.hidden = !r || (target(r).why === NOT_NET && !running.has(r.project.path) && !hooks.running(r.project.path));
  const c = compileBlock();
  const s = stopBlock();
  compileButton.disabled = !!c;
  (compileButton.parentElement as HTMLElement).title = c && c !== NOT_NET ? c : "Compila (Ctrl+F9)";
  stopButton.disabled = !!s;
  (stopButton.parentElement as HTMLElement).title = "Ferma (Ctrl+F2)";
  on.tabs.setBuilding(new Set(running.keys()));
  nugetChanged();
  const run = r && running.get(r.project.path);
  el("buildop").hidden = !run;
  hooks.paint();
  clearInterval(timer);
  if (!run) return;
  const tick = () => { el("buildop").querySelector(".text")!.textContent = `Compilazione in corso... ${Math.floor((Date.now() - run.started) / 1000)} s`; };
  tick();
  timer = window.setInterval(tick, 1000);
}

/** C'è una compilazione in corso nel progetto aperto con il percorso `project`. */
export const building = (project: string): boolean => running.has(project);

/** «Compila» (REQ-333): con un'app avviata chiede di fermarla (REQ-341), poi compila. */
async function compile(): Promise<void> {
  const r = on.repo();
  if (!r || compileBlock()) return;
  const project = r.project.path;
  const app = hooks.running(project);
  if (!app) return void (await build(r, target(r).path!));
  // Dalla conferma alla partenza della compilazione non partono controlli NuGet: uno partito nel frattempo
  // impedirebbe di compilare dopo aver fermato l'app.
  const release = holdBuild(project);
  try {
    if (!(await confirm({ title: `${app} è avviata: per compilare va fermata`, ok: "Ferma e compila", primary: true }))) return;
    // Si ricontrolla prima di fermare l'app: se ora non si può compilare l'app resta avviata.
    if (on.repo()?.project.path !== project || compileBlock()) return;
    if (!(await stopApp(project))) return;
    if (on.repo()?.project.path !== project || compileBlock()) return;
    // `build` registra la compilazione prima di attendere: da qui il blocco non serve più.
    const done = build(r, target(r).path!);
    release();
    await done;
  } finally {
    release();
  }
}

/** Esito di `compileFor`: `framework` se è riuscita, vuoto per «Compila»; `finished` se è arrivata alla fine;
 * `stopped` se l'ha fermata «Ferma»; `reason` perché non è partita; `problems` errori e avvisi per gli agenti. */
export interface Built { framework?: string; finished?: Finished; stopped?: boolean; reason?: string; problems?: Problems }

/** Come `compileFor`, con il solo framework compilato. */
export const build = async (r: Repo, path: string, framework?: string): Promise<string | undefined> => (await compileFor(r, path, framework)).framework;

/** Salva i file del progetto (REQ-317) e compila `path`: la soluzione, o il progetto .NET da avviare (REQ-353). Per
 * l'avvio `framework` è quello della configurazione, vuoto per il primo del progetto, scelto dopo il salvataggio.
 * `agent`: chiesta da un agente, che lo vede nella prima riga e riceve errori e avvisi (REQ-399). */
export async function compileFor(r: Repo, path: string, framework?: string, agent = false): Promise<Built> {
  const { root, name, path: project } = r.project;
  // REQ-434: mai durante un'operazione NuGet, anche per «Avvia».
  if (running.has(project)) return { reason: `${BUSY} nel progetto ${name}` };
  if (isClosing(project)) return { reason: `Il progetto ${name} si sta chiudendo` };
  if (nugetBusy(project)) return { reason: NUGET_BUSY };
  let end = () => {};
  const run: Run = { name, root, started: Date.now(), done: new Promise((ok) => (end = ok)), id: ++requests, stopped: false };
  running.set(project, run);
  clearAlert(buildAlert(project));
  paint();
  const say = (text: string) => on.status(on.repo()?.project.path === project ? text : `${name} - ${text}`);
  try {
    const saved = await on.files.saveFiles();
    // «Ferma» durante il salvataggio: la compilazione non parte.
    if (run.stopped) {
      say("Compilazione fermata");
      return { stopped: true };
    }
    if (saved.failed.length) {
      const title = "Compilazione non avviata: alcuni file non sono stati salvati";
      showAlert(buildAlert(project), { title, items: saved.failed });
      return { reason: `${title}: ${saved.failed.join(", ")}` };
    }
    const time = new Date().toLocaleTimeString("it-IT") + (agent ? " · chiesta da un agente" : "");
    const f = await buildRun(project, root, path, time, run.id, framework);
    report(project, f, say);
    // Errori e avvisi si leggono prima che un'altra compilazione possa partire nel progetto.
    const problems = agent && !f.stopped ? await buildProblems(project).catch(() => undefined) : undefined;
    return { framework: f.ok && !f.stopped ? f.framework : undefined, finished: f, stopped: f.stopped, problems };
  } catch (e) {
    return { reason: failed(project, e as BuildError, say) };
  } finally {
    running.delete(project);
    end();
    paint();
  }
}

/** Barra di stato, pannello e riquadro di avviso alla fine (REQ-334, REQ-339, REQ-340, REQ-314). */
function report(project: string, f: Finished, say: (text: string) => void): void {
  if (f.stopped) return say("Compilazione fermata");
  if (f.ok) return say(`Compilazione riuscita in ${duration(f.millis)}${f.warnings ? `: ${warnings(f.warnings)}` : ""}`);
  say(`Compilazione non riuscita: ${errors(f.errors)}, ${warnings(f.warnings)}`);
  if (on.repo()?.project.path === project) panel.show(false);
  const alert: Alert | undefined = f.locked
    ? { title: "Compilazione non riuscita: alcuni file di output sono usati da un altro programma", items: f.lockers, text: f.classic ? CLASSIC : undefined }
    : f.classic ? { title: "Compilazione non riuscita", text: CLASSIC } : undefined;
  if (alert) showAlert(buildAlert(project), alert);
}

/** La compilazione non è partita (REQ-312, REQ-313): il riquadro di avviso, e il motivo. */
function failed(project: string, e: BuildError, say: (text: string) => void): string {
  const download = { label: "Scarica .NET SDK", run: () => void openUrl(DOWNLOAD).catch((x) => say(String(x))) };
  const key = buildAlert(project);
  const title = e?.kind === "noSdk" ? ".NET SDK non trovato: installalo per compilare e avviare"
    : e?.kind === "globalJson" ? `La soluzione chiede il .NET SDK ${e.version} (global.json), che non è installato` : "Compilazione non avviata";
  const text = e?.kind === "failed" ? e.message : e?.kind ? undefined : String(e);
  showAlert(key, e?.kind === "noSdk" || e?.kind === "globalJson" ? { title, details: e.kind === "globalJson" ? e.details : undefined, action: download } : { title, text });
  return text ? `${title}: ${text}` : title;
}

/** «Ferma» (REQ-339, REQ-358): la compilazione, anche durante il salvataggio e mentre la richiesta va al programma, o
 * l'app avviata. */
function stop(): void {
  const project = on.repo()?.project.path;
  const run = project ? running.get(project) : undefined;
  // Ferma anche un avvio ancora in compilazione o non ancora registrato: non partirà più.
  if (project && hooks.running(project)) void stopApp(project);
  if (!project || !run) return;
  run.stopped = true;
  void buildStop(project, run.id).catch((e) => on.status(String(e)));
}

/** Apertura chiesta ora nel progetto attivo: vera finché non cambiano progetto o richiesta. */
function request(): { root: string; current: () => boolean } | undefined {
  const r = on.repo();
  if (!r) return undefined;
  const id = ++opening;
  const project = r.project.path;
  return { root: r.project.root, current: () => id === opening && on.repo()?.project.path === project };
}

/** Apre il file di un errore alla sua riga e colonna (REQ-337). */
async function openDiagnostic(d: Diagnostic, focus: boolean): Promise<void> {
  if (!d.file) return;
  const asked = request();
  if (!asked) return;
  if (!d.path) return on.status(`Il file è fuori dal progetto: ${d.file}`);
  const [exists] = await filesExist(asked.root, [d.path]).catch(() => [false]);
  if (!asked.current()) return;
  if (!exists) return on.status(`File non trovato: ${d.file}`);
  if (await openAt(asked, d.path, d.line ?? undefined, d.column ?? undefined) && !focus) panel.panel.querySelector<HTMLElement>(".list")?.focus();
}

/** Collegamento nell'output (REQ-332): i file li ha già controllati il programma. */
export async function openLink(l: Link): Promise<void> {
  if ("url" in l) return void openUrl(l.url).catch((e) => on.status(String(e)));
  const asked = request();
  if (asked) await openAt(asked, l.path, l.line, l.column);
}

/** Apre il file e, se nel frattempo non è cambiato nulla, porta il cursore alla posizione; vero se ci è riuscito. */
async function openAt(asked: { root: string; current: () => boolean }, path: string, line?: number, column?: number): Promise<boolean> {
  await on.files.open(path, line);
  const view = on.files.view;
  const active = on.files.active;
  if (!asked.current() || !view || active?.root !== asked.root || active.path !== path) return false;
  if (!line || !column) return true;
  const at = view.state.doc.line(Math.min(line, view.state.doc.lines));
  view.dispatch({ selection: { anchor: Math.min(at.from + column - 1, at.to) }, scrollIntoView: true });
  return true;
}

/** L'elenco dei file del progetto attivo è cambiato: «Compila» può cambiare (REQ-310, REQ-333). */
export function buildChanged(): void {
  if (on) paint();
}

/** Il progetto aperto con `project` è stato chiuso: il suo output e il suo stato NuGet non servono più (REQ-330,
 * REQ-454). */
export function forgetBuild(project: string): void {
  clearAlert(buildAlert(project));
  void buildForget(project).catch(() => {});
  forgetNuget(project);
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

/** REQ-319, REQ-443: prima di chiudere i progetti aperti con i percorsi `projects`, o la finestra, si fermano le loro
 * compilazioni, le loro app e le loro operazioni NuGet con un'unica conferma. */
export async function runGuard(projects?: string[]): Promise<boolean> {
  const mine = (project: string) => !projects || projects.includes(project);
  const list = [...running].filter(([project]) => mine(project));
  const apps = hooks.apps().filter((a) => mine(a.project));
  const nuget = nugetGuard(projects);
  // Un avvio che sta compilando è già nella riga della compilazione; prima che la compilazione parta ha la sua riga.
  const items = [
    ...list.map(([, r]) => `Nel progetto ${r.name} è in corso una compilazione`),
    ...apps.filter((a) => !a.starting || !running.has(a.project)).map((a) => `Nel progetto ${a.name} è avviata ${a.config}`),
    ...nuget.map((n) => n.title),
  ];
  if (!items.length) {
    closing.push(projects);
    return true;
  }
  const button = nuget.length ? "Interrompi e chiudi" : "Ferma e chiudi";
  const ok = projects?.length === 1 && items.length === 1
    ? await confirm({ title: items[0], ok: button })
    : await confirm({ title: nuget.length ? "Operazioni in corso" : "Compilazioni e app in corso", groups: [{ items }], ok: button });
  if (!ok) return false;
  // Da qui non parte più nulla nei progetti da chiudere, finché la chiusura non finisce (`closingRuns`; per NuGet
  // `closingNuget`). Si rivaluta ciò che è in corso: mentre la conferma era aperta un avvio può aver cominciato a
  // compilare, o un controllo dei feed in attesa della compilazione può essere partito. Gli arresti partono tutti
  // insieme; se una compilazione, un'app o un'operazione NuGet non si ferma entro 5 secondi, o non risponde, la chiusura
  // si interrompe, con i motivi nel riquadro di avviso del loro progetto (REQ-359).
  closing.push(projects);
  const builds = [...running].filter(([project]) => mine(project));
  for (const [, r] of builds) r.stopped = true;
  /** Arresto non riuscito: progetto, motivo e riga del riepilogo, con il nome del progetto. */
  type Failure = { project: string; reason: string; line: string };
  const stops: Promise<Failure | undefined>[] = [
    ...hooks.apps().filter((a) => mine(a.project)).map(async (a) => {
      const why = await within(hooks.stop(a.project), STOP_WAIT + 1000);
      if (why === undefined) return undefined;
      return {
        project: a.project,
        reason: why ?? `Impossibile fermare ${a.config}: nessuna risposta dopo 6 secondi`,
        line: `Nel progetto ${a.name}: ${a.config} ${why === null ? "non risponde all'arresto" : "non si è fermata"}`,
      };
    }),
    ...builds.map(async ([project, r]) => {
      void buildStop(project, r.id).catch(() => {});
      if (await within(r.done.then(() => true), STOP_WAIT)) return undefined;
      return {
        project,
        reason: `Impossibile fermare la compilazione del progetto ${r.name}: non è terminata dopo 5 secondi`,
        line: `Nel progetto ${r.name}: la compilazione non si è fermata dopo 5 secondi`,
      };
    }),
    ...nugetGuard(projects).map(async (n) => {
      if (await within(n.stop().then(() => true), STOP_WAIT)) return undefined;
      return {
        project: n.project,
        reason: `Impossibile interrompere l'operazione NuGet del progetto ${n.name}: non è terminata dopo 5 secondi`,
        line: `Nel progetto ${n.name}: l'operazione NuGet non si è fermata dopo 5 secondi`,
      };
    }),
  ];
  const failed = (await Promise.all(stops)).filter((f) => !!f);
  // Un solo riquadro per progetto con tutti i suoi motivi; il progetto attivo, se qualcosa non si è fermato altrove,
  // dice anche perché la chiusura si è interrotta, con i suoi motivi e le righe degli altri progetti.
  const active = on.repo()?.project.path;
  const elsewhere = !!active && failed.some((f) => f.project !== active);
  for (const project of new Set(failed.map((f) => f.project))) {
    const reasons = failed.filter((f) => f.project === project).map((f) => f.reason);
    if (project === active && elsewhere) continue;
    showAlert(buildAlert(project), reasons.length === 1 ? { title: reasons[0] } : { title: STOPPED, items: reasons });
  }
  if (elsewhere) showAlert(buildAlert(active), { title: STOPPED, items: failed.map((f) => (f.project === active ? f.reason : f.line)) });
  return !failed.length;
}

/** Attesa dell'arresto di compilazioni, app e operazioni NuGet (REQ-359). */
const STOP_WAIT = 5000;
const STOPPED = "Chiusura interrotta: alcune compilazioni, app o operazioni NuGet non si sono fermate";

/** Il valore di `work`, o `null` se non arriva entro `ms` millisecondi o se `work` fallisce. */
const within = <T>(work: Promise<T>, ms: number): Promise<T | null> =>
  Promise.race([work.catch(() => null), new Promise<null>((done) => setTimeout(() => done(null), ms))]);

/** Chiusura dei progetti aperti con i percorsi `projects`, o della finestra, che passa da `runGuard`: finché dura, dopo
 * la conferma, nei progetti da chiudere non partono compilazioni né app, e dall'inizio nemmeno operazioni NuGet
 * (`closingNuget`, REQ-443); alla fine, riuscita o no, si può di nuovo compilare, avviare e usare NuGet. */
export function closingRuns<T>(projects: string[] | undefined, work: () => Promise<T>): Promise<T> {
  return closingNuget(projects, () => work().finally(() => { closing.length = 0; }));
}
