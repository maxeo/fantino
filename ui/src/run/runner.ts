// Avvio delle app del progetto attivo (REQ-318 - REQ-325, REQ-341 - REQ-371): selettore della configurazione, «Avvia»
// e «Avvia con debugger» nella barra di esecuzione, menu «Esegui», scorciatoie, pannello «Avvio», segno sulla scheda,
// browser per le app web, conferme e app ferma nel debugger. Come la compilazione, un'app appartiene al progetto aperto con un certo percorso.
import { listen } from "@tauri-apps/api/event";
import { type Repo, el, fullPath, openUrl, span } from "../api";
import { type Built, building, buildChanged, compileFor, holdBuild, openLink, runItems, setAppHooks } from "../build/runner";
import { confirm } from "../dialogs/confirm";
import type { Files } from "../files/session";
import { buildAlert, showAlert } from "../git/alert";
import type { MenuItem } from "../menu/context";
import { NUGET_BUSY, nugetBusy } from "../nuget/ops";
import type { Tabs } from "../projects/tabs";
import { type Batch, type Browser, type Configs, type Entry, type Exit, type HaltEvent, plain, runBegin, runConfigs, runContinue, runForget, runRelease, runSave, runStart, runStop } from "./api";
export type { Entry } from "./api";
import { askValues } from "./ask";
import { editConfigs } from "./configs";
import { markLine } from "./halt";
import { RunPanel } from "./panel";
import { type Launching, Selector } from "./selector";
import "./run.css";

export interface RunEvents {
  repo: () => Repo | undefined;
  files: Files;
  tabs: Tabs;
  status: (text: string) => void;
}

/** Avvio chiesto: prima si compila (`build`), poi parte il programma (`start`) e resta avviato (`running`). `run`: il
 * numero dell'avvio, unico nella sessione, registrato nel programma prima della compilazione; `stopped`: «Ferma» è
 * arrivato prima della partenza; `debug`: con il debugger (REQ-365). */
interface Launch { name: string; config: string; stage: "build" | "start" | "running"; debug: boolean; run?: number; stopped?: boolean; pid?: number }

/** Esito di un avvio per gli agenti (REQ-401): `pid` se l'app è partita, `built` l'esito della compilazione, `reason`
 * perché non è partita, `stopped` se l'ha fermato «Ferma». */
export interface Launched { pid?: number; built?: Built; reason?: string; stopped?: boolean }

const NOT_NET = "Il progetto non contiene progetti .NET";
const NONE = "Nessun progetto da avviare: crea una configurazione";
const NO_DEBUGGER = "Debugger non trovato: reinstalla Fantino";
const PLAY = '<svg width="16" height="16" viewBox="0 0 16 16"><path d="M4.5 2.8v10.4l8.3-5.2z" fill="currentColor"/></svg>';
const BUG = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><ellipse cx="8" cy="9.6" rx="3.3" ry="4"/><path d="M8 6v7.5M6 5.9a2 2 0 0 1 4 0M5.6 4.6 4.2 3.2M10.4 4.6l1.4-1.4M4.7 8.4H2.4M11.3 8.4h2.3M4.8 11.4H2.8M11.2 11.4h2"/></svg>';
const isProject = (f: string) => /\.(cs|fs|vb)proj$/i.test(f);

let on: RunEvents;
let panel: RunPanel;
let selector: Selector;
let launchButton: HTMLButtonElement;
let debugButton: HTMLButtonElement;
/** Configurazioni per progetto, lette all'attivazione e quando cambiano i file. */
const configs = new Map<string, Configs>();
/** Avvisi già mostrati per progetto, per non ripeterli a ogni lettura (REQ-343). */
const warned = new Map<string, string>();
const launches = new Map<string, Launch>();
/** Numero dell'ultimo avvio finito per progetto: la sua fine, se arriva dopo, non conta più. */
const ended = new Map<string, number>();
let reading = 0;

/** Il progetto contiene progetti .NET (REQ-310). */
const net = (r: Repo) => /\.slnx?$/i.test(r.project.path) || r.files.some(isProject);

/** File di progetto .NET: quelli della soluzione o della cartella. */
function projectFiles(r: Repo): string[] {
  return (r.solution ? r.solution.projects.map((p) => p.file) : r.files).filter(isProject);
}

/** Configurazione scelta nel progetto. */
function chosen(project: string): Entry | undefined {
  const c = configs.get(project);
  return c && [...c.auto, ...c.mine].find((e) => e.name === c.selected);
}

/** Perché ora non si può avviare, con il debugger se `debug` (REQ-310, REQ-315, REQ-323, REQ-350, REQ-363, REQ-364,
 * REQ-370, REQ-371, REQ-434). */
function launchBlock(debug = false): string | undefined {
  const r = on.repo();
  if (!r) return "Nessun progetto aperto";
  if (!net(r)) return NOT_NET;
  const project = r.project.path;
  if (building(project) || launches.get(project)?.stage === "build") return "È in corso una compilazione";
  if (nugetBusy(project)) return NUGET_BUSY;
  const e = chosen(project);
  if (!e) return NONE;
  if (e.blocked || !debug) return e.blocked ?? undefined;
  return e.debug_blocked ?? (configs.get(project)?.debugger ? undefined : NO_DEBUGGER);
}

function say(project: string, name: string, text: string): void {
  on.status(on.repo()?.project.path === project ? text : `${name} - ${text}`);
}

export function setupRun(events: RunEvents): void {
  on = events;
  panel = new RunPanel({
    link: (l) => void openLink(l),
    back: () => on.files.focus(),
    halt: { open: (l) => void openLine(l), resume, stop: stopActive },
  });
  selector = new Selector({ configs: () => configs.get(on.repo()?.project.path ?? ""), choose: (name, start) => void choose(name, start), edit });
  const button = (label: string, icon: string, debug: boolean) => {
    const b = document.createElement("button");
    b.ariaLabel = label;
    b.className = "launch";
    b.innerHTML = icon;
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => void launch(debug);
    return b;
  };
  launchButton = button("Avvia", PLAY, false);
  debugButton = button("Avvia con debugger", BUG, true);
  const bar = el("runbar");
  const holder = span("", "");
  holder.append(launchButton);
  const debugHolder = span("", "");
  debugHolder.append(debugButton);
  bar.children[0].after(holder, debugHolder);
  bar.prepend(selector.button);
  setAppHooks({
    running: (project) => launches.get(project)?.config,
    apps: () => [...launches].map(([project, l]) => ({ project, name: l.name, config: l.config, starting: l.stage !== "running" })),
    stop,
    chosen: (project) => chosen(project)?.project,
    paint,
  });
  on.tabs.activated(() => {
    const r = on.repo();
    void panel.enter(r?.project.path, r?.project.root);
    void load();
  });
  void listen<Batch>("run-output", (e) => panel.batch(e.payload));
  void listen<Exit>("run-exit", (e) => exited(e.payload));
  void listen<HaltEvent>("run-halt", (e) => halted(e.payload));
  void listen<Browser>("run-browser", (e) => void openUrl(e.payload.url).catch((x) => on.status(String(x))));
  // REQ-343: le configurazioni seguono i file di progetto e i launchSettings.json, anche cambiati fuori da Fantino.
  void listen<boolean>("repo-changed", () => void load());
  paint();
}

/** Rilegge le configurazioni del progetto attivo. */
async function load(): Promise<void> {
  const r = on.repo();
  if (!r) return;
  const id = ++reading;
  const files = projectFiles(r);
  const c = files.length ? await runConfigs(r.project.path, r.project.root, files).catch(() => undefined) : undefined;
  if (id !== reading || on.repo()?.project.path !== r.project.path) return;
  if (c) configs.set(r.project.path, c);
  else configs.delete(r.project.path);
  const warning = c?.warnings.join(" · ") ?? "";
  if (warning && warned.get(r.project.path) !== warning) on.status(warning);
  warned.set(r.project.path, warning);
  buildChanged();
}

/** Barra di esecuzione, selettore e segni sulle schede; la chiama la compilazione a ogni cambiamento. */
function paint(): void {
  if (!on) return;
  const r = on.repo();
  const e = r && chosen(r.project.path);
  const why = launchBlock();
  const debugWhy = launchBlock(true);
  selector.paint(e?.name, "Configurazione da avviare");
  launchButton.disabled = !!why;
  (launchButton.parentElement as HTMLElement).title = why && why !== NOT_NET ? why : `Avvia ${e?.name ?? ""} (Maiusc+F10)`;
  debugButton.disabled = !!debugWhy;
  (debugButton.parentElement as HTMLElement).title = debugWhy && debugWhy !== NOT_NET ? debugWhy : `Avvia ${e?.name ?? ""} con debugger (Maiusc+F9)`;
  const running = [...launches].filter(([, l]) => l.stage === "running");
  on.tabs.setRunning(new Map(running.map(([project, l]) => [project, { title: `${l.config} avviata${l.debug ? " con debugger" : ""}`, debug: l.debug }])));
}

/** Sceglie la configurazione `name` del progetto attivo (REQ-322); `start`: la avvia anche, con il debugger se vale
 * `debug` (REQ-324). */
async function choose(name: string, start?: Launching): Promise<void> {
  const r = on.repo();
  const c = r && configs.get(r.project.path);
  if (!r || !c) return;
  c.selected = name;
  buildChanged();
  await runSave(r.project.path, c.mine.map(plain), name).catch((e) => on.status(String(e)));
  if (start) await launch(start === "debug");
}

/** «Modifica configurazioni...» (REQ-345). */
function edit(): void {
  const r = on.repo();
  if (!r || !net(r)) return;
  const project = r.project.path;
  const c = configs.get(project) ?? { auto: [], mine: [], selected: null, projects: [], warnings: [], debugger: false };
  editConfigs(c, r.project.root, {
    save: async (mine, selected) => {
      await runSave(project, mine, selected).catch((e) => on.status(String(e)));
      await load();
    },
    open: (path) => void on.files.open(path),
  });
}

/** Nel progetto è in corso una compilazione o un'operazione NuGet. */
const busy = (project: string) => building(project) || nugetBusy(project);

/** Prima di «Avvia»: con un'app già avviata chiede di fermarla e la ferma (REQ-361), poi chiede i valori (REQ-351).
 * Niente se l'avvio non va avanti. */
async function prepare(project: string, name: string, entry: Entry): Promise<Record<string, string> | undefined> {
  const before = launches.get(project);
  if (before) {
    if (!(await confirm({ title: `${before.config} è già avviata`, ok: "Ferma e riavvia", primary: true }))) return undefined;
    // Si ricontrolla prima di fermare l'app: se ora non si può avviare l'app resta avviata.
    if (busy(project)) return undefined;
    const why = await stop(project);
    if (why) return void showAlert(buildAlert(project), { title: why });
    if (launches.get(project) === before) {
      launches.delete(project);
      if (before.run) ended.set(project, before.run);
      say(project, name, `${before.config} fermata`);
    }
  }
  const asked = entry.vars.filter((v) => v.ask).map((v) => v.name);
  return asked.length ? await askValues(entry.name, asked) : {};
}

/** «Avvia» (REQ-353) e, con `debug`, «Avvia con debugger» (REQ-365): con un'app già avviata chiede di fermarla
 * (REQ-361), chiede i valori (REQ-351), compila e avvia. */
async function launch(debug = false): Promise<void> {
  const r = on.repo();
  if (!r || launchBlock(debug)) return;
  const { path: project, name } = r.project;
  const entry = chosen(project)!;
  // Dalla conferma e dalla richiesta dei valori fino alla registrazione dell'avvio, che conta già come compilazione, non
  // partono controlli NuGet: uno partito nel frattempo impedirebbe di riavviare dopo aver fermato l'app (REQ-434).
  const release = holdBuild(project);
  let me: Launch;
  let values: Record<string, string> | undefined;
  try {
    values = await prepare(project, name, entry);
    // Durante la richiesta dei valori può essere partita una compilazione (REQ-434).
    if (!values || launches.has(project) || busy(project)) return;
    me = { name, config: entry.name, stage: "build", debug };
    launches.set(project, me);
  } finally {
    release();
  }
  await go(r, me, entry, values);
}

/** Compila e avvia l'avvio `me`, già registrato (REQ-353, REQ-365); `agent`: chiesto da un agente (REQ-401). */
async function go(r: Repo, me: Launch, entry: Entry, values: Record<string, string>, agent = false): Promise<Launched> {
  const { path: project, root, name } = r.project;
  try {
    // Registrato prima di compilare: «Ferma», «Compila» o la chiusura del progetto lo annullano anche prima che parta.
    me.run = await runBegin(project, entry.name);
    if (me.stopped || launches.get(project) !== me) return { stopped: true };
    // Il framework si sceglie una volta sola, dopo il salvataggio: la compilazione e l'avvio usano lo stesso.
    const built = await compileFor(r, fullPath(root, entry.project), entry.framework, agent);
    const framework = built.framework;
    if (framework === undefined || launches.get(project) !== me) return { built, stopped: me.stopped || built.stopped };
    if (me.stopped) return (say(project, name, `${entry.name} fermata`), { stopped: true });
    me.stage = "start";
    buildChanged();
    const started = await runStart(project, me.run, root, { ...plain(entry), framework }, values, new Date().toLocaleTimeString("it-IT"), me.debug);
    // Un'app che termina subito è già uscita dall'elenco: è partita lo stesso.
    if (launches.get(project) !== me) return started.pid !== null ? { pid: started.pid } : { stopped: true };
    if (started.debugger !== null) {
      // Il debugger non è partito o non ha avviato l'app (REQ-371).
      showAlert(buildAlert(project), { title: `Avvio con debugger non riuscito: ${started.debugger}` });
      say(project, name, `${entry.name} non avviata: ${started.debugger}`);
      if (on.repo()?.project.path === project) panel.show(false);
      return { reason: `Avvio con debugger non riuscito: ${started.debugger}` };
    }
    if (started.pid === null) return (say(project, name, `${entry.name} fermata`), { stopped: true });
    me.stage = "running";
    me.pid = started.pid;
    if (on.repo()?.project.path === project) panel.show(false);
    return { pid: started.pid };
  } catch (e) {
    say(project, name, `${entry.name} non avviata: ${e}`);
    if (on.repo()?.project.path === project) panel.show(false);
    return { reason: `${entry.name} non avviata: ${e}` };
  } finally {
    if (me.stage !== "running" && me.run !== undefined) void runRelease(project, me.run).catch(() => {});
    if (launches.get(project) === me && me.stage !== "running") launches.delete(project);
    buildChanged();
  }
}

/** Configurazioni del progetto `r`, anche non attivo, lette ora (REQ-401); niente senza progetti .NET. */
export async function configsOf(r: Repo): Promise<Configs | undefined> {
  const files = projectFiles(r);
  const c = files.length ? await runConfigs(r.project.path, r.project.root, files).catch(() => undefined) : undefined;
  if (c) configs.set(r.project.path, c);
  return c;
}

/** App del progetto, avviata o in avvio: `stage` dice a che punto è. */
export function appOf(project: string): { config: string; pid?: number; stage: Launch["stage"] } | undefined {
  const l = launches.get(project);
  return l && { config: l.config, pid: l.pid, stage: l.stage };
}

/** Perché ora un agente non può avviare `entry` nel progetto `r`, senza fermare nulla (REQ-400, REQ-401, REQ-434). */
export function agentBlock(r: Repo, entry: Entry, debug: boolean): string | undefined {
  const { path: project, name } = r.project;
  const l = launches.get(project);
  if (building(project) || l?.stage === "build") return `È in corso una compilazione nel progetto ${name}`;
  if (nugetBusy(project)) return NUGET_BUSY;
  if (l?.stage === "running") return `${l.config} è aperto (PID ${l.pid}): chiudilo e riprova`;
  if (l) return `È in corso l'avvio di ${l.config} nel progetto ${name}`;
  if (entry.blocked || !debug) return entry.blocked ?? undefined;
  return entry.debug_blocked ?? (configs.get(project)?.debugger ? undefined : NO_DEBUGGER);
}

/** «Avvia» chiesto da un agente (REQ-401, REQ-402): i valori li scrive l'utente, con Fantino in primo piano (`front`);
 * poi si ricontrolla, anche con `check` (REQ-400), e si compila e avvia. */
export async function agentLaunch(r: Repo, entry: Entry, debug: boolean, front: () => void, check: () => Promise<string | undefined>): Promise<Launched> {
  const { path: project, name } = r.project;
  const release = holdBuild(project);
  let me: Launch;
  let values: Record<string, string> | undefined = {};
  try {
    const asked = entry.vars.filter((v) => v.ask).map((v) => v.name);
    if (asked.length) {
      front();
      values = await askValues(entry.name, asked);
      if (!values) return { reason: "Avvio annullato dall'utente" };
      const late = await check();
      if (late) return { reason: late };
    }
    const why = agentBlock(r, entry, debug);
    if (why) return { reason: why };
    me = { name, config: entry.name, stage: "build", debug };
    launches.set(project, me);
  } finally {
    release();
  }
  return go(r, me, entry, values, true);
}

/** L'app è terminata, da sola o con «Ferma» (REQ-358, REQ-360, REQ-362). */
function exited(e: Exit): void {
  if (e.run <= (ended.get(e.project) ?? 0)) return;
  ended.set(e.project, e.run);
  const l = launches.get(e.project);
  if (l?.run === e.run) launches.delete(e.project);
  const name = l?.name ?? e.project;
  panel.ended(e.project, e.run);
  if (e.debugger) {
    showAlert(buildAlert(e.project), { title: `Avvio con debugger non riuscito: ${e.debugger}` });
    say(e.project, name, `${e.config} fermata: il debugger si è chiuso`);
  } else if (e.failed) say(e.project, name, `${e.config} non avviata: ${e.failed}`);
  else if (e.stopped) say(e.project, name, `${e.config} fermata`);
  else say(e.project, name, `${e.config} terminata con codice ${e.code ?? "sconosciuto"}`);
  buildChanged();
}

/** L'app si è fermata nel debugger (REQ-367, REQ-369): la barra nel pannello, che si apre se il progetto è quello
 * attivo, e il motivo nella barra di stato. Con `halt` nullo è ripartita. */
function halted(e: HaltEvent): void {
  panel.halt(e);
  if (!e.halt) return;
  if (on.repo()?.project.path === e.project) panel.show(false);
  say(e.project, launches.get(e.project)?.name ?? e.project, e.halt.exception ? `${e.config}: eccezione non gestita` : `${e.config} è ferma nel debugger`);
}

/** «Continua» della barra (REQ-368). */
function resume(): void {
  const project = on.repo()?.project.path;
  if (project) void runContinue(project).catch((e) => on.status(String(e)));
}

/** «Ferma» della barra: come «Ferma» della barra di esecuzione (REQ-358, REQ-359). */
function stopActive(): void {
  const project = on.repo()?.project.path;
  if (project) void stop(project).then((why) => { if (why) showAlert(buildAlert(project), { title: why }); });
}

/** «Apri riga» (REQ-368): apre il file alla riga della chiamata e la evidenzia in rosso. */
async function openLine(l: { path: string; line: number; column?: number }): Promise<void> {
  await openLink(l);
  const view = on.files.view;
  if (view && on.files.active?.path === l.path) markLine(view, l.line);
}

/** «Ferma» sull'app (REQ-358, REQ-359), anche prima che parta: niente se si è fermata, altrimenti il motivo, per
 * esempio se dopo 5 secondi non è terminata. */
async function stop(project: string): Promise<string | undefined> {
  const l = launches.get(project);
  if (l) l.stopped = true;
  return runStop(project).then(() => undefined, (e) => String(e));
}

/** Il progetto aperto con `project` è stato chiuso. */
export function forgetRun(project: string): void {
  configs.delete(project);
  warned.delete(project);
  void runForget(project).catch(() => {});
}

/** Menu «Esegui» (REQ-325): «Compila», «Avvia», «Avvia con debugger», «Ferma», poi «Avvia...», «Avvia con
 * debugger...» e «Modifica configurazioni...». */
export function runMenu(): MenuItem[] {
  const [compile, stopItem] = runItems();
  const why = launchBlock();
  const debugWhy = launchBlock(true);
  const r = on.repo();
  const dotnet = !!r && net(r);
  return [
    compile,
    { label: "Avvia", keys: "Maiusc+F10", disabled: !!why, title: why, run: () => void launch() },
    { label: "Avvia con debugger", keys: "Maiusc+F9", disabled: !!debugWhy, title: debugWhy, run: () => void launch(true) },
    stopItem,
    { label: "Avvia...", keys: "Alt+Maiusc+F10", separator: true, disabled: !dotnet, title: dotnet ? undefined : NOT_NET, run: () => selector.open("run") },
    { label: "Avvia con debugger...", keys: "Alt+Maiusc+F9", disabled: !dotnet, title: dotnet ? undefined : NOT_NET, run: () => selector.open("debug") },
    { label: "Modifica configurazioni...", disabled: !dotnet, title: dotnet ? undefined : NOT_NET, run: edit },
  ];
}

/** «Avvio» nel menu «Visualizza» (REQ-325). */
export function runViewItem(usable: boolean): MenuItem {
  return { label: "Avvio", keys: "Alt+4", disabled: !usable, run: () => panel.toggle() };
}

/** Maiusc+F10, Maiusc+F9, Alt+Maiusc+F10, Alt+Maiusc+F9, Alt+4 e Ctrl+F nel pannello (REQ-7, REQ-324, REQ-327); vero
 * se il tasto è stato usato.
 * `blocked`: c'è una finestra aperta. */
export function runKey(e: KeyboardEvent, blocked: boolean): boolean {
  if (!on) return false;
  const ctrl = e.ctrlKey || e.metaKey;
  if (ctrl && !e.altKey && !e.shiftKey && e.code === "KeyF" && panel.has(document.activeElement)) {
    panel.find();
    return true;
  }
  if (ctrl) return false;
  if (e.key === "F10" && e.shiftKey) {
    // Maiusc+F10 non apre mai il menu del clic destro (REQ-325).
    contextKey = performance.now();
    const r = on.repo();
    if (blocked || !r || !net(r)) return true;
    // Dopo la scorciatoia si chiudono i menu aperti: l'elenco si apre subito dopo.
    if (e.altKey) setTimeout(() => selector.open("run"));
    else if (!launchBlock()) void launch();
    return true;
  }
  if (e.key === "F9" && e.shiftKey) {
    const r = on.repo();
    if (blocked || !r || !net(r)) return true;
    if (e.altKey) setTimeout(() => selector.open("debug"));
    else if (!launchBlock(true)) void launch(true);
    return true;
  }
  if (e.altKey && !e.shiftKey && e.code === "Digit4") {
    if (!blocked && on.repo()) panel.key();
    return true;
  }
  return false;
}

/** Ultimo Maiusc+F10: il menu del clic destro che il sistema apre subito dopo non compare. */
let contextKey = 0;
window.addEventListener("contextmenu", (e) => {
  if (performance.now() - contextKey < 1000) {
    e.preventDefault();
    e.stopImmediatePropagation();
  }
}, true);
