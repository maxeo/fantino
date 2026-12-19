// Avvio delle app del progetto attivo (REQ-318 - REQ-325, REQ-341 - REQ-364): selettore della configurazione e
// «Avvia» nella barra di esecuzione, menu «Esegui», scorciatoie, pannello «Avvio», segno sulla scheda, browser per le app
// web e conferme. Come la compilazione, un'app appartiene al progetto aperto con un certo percorso.
import { listen } from "@tauri-apps/api/event";
import { type Repo, el, fullPath, openUrl, span } from "../api";
import { building, build, buildChanged, holdBuild, openLink, runItems, setAppHooks } from "../build/runner";
import { confirm } from "../dialogs/confirm";
import type { Files } from "../files/session";
import { buildAlert, showAlert } from "../git/alert";
import type { MenuItem } from "../menu/context";
import { NUGET_BUSY, nugetBusy } from "../nuget/ops";
import type { Tabs } from "../projects/tabs";
import { type Batch, type Browser, type Configs, type Entry, type Exit, plain, runBegin, runConfigs, runForget, runRelease, runSave, runStart, runStop } from "./api";
import { askValues } from "./ask";
import { editConfigs } from "./configs";
import { RunPanel } from "./panel";
import { Selector } from "./selector";
import "./run.css";

export interface RunEvents {
  repo: () => Repo | undefined;
  files: Files;
  tabs: Tabs;
  status: (text: string) => void;
}

/** Avvio chiesto: prima si compila (`build`), poi parte il programma (`start`) e resta avviato (`running`). `run`: il
 * numero dell'avvio, unico nella sessione, registrato nel programma prima della compilazione; `stopped`: «Ferma» è
 * arrivato prima della partenza. */
interface Launch { name: string; config: string; stage: "build" | "start" | "running"; run?: number; stopped?: boolean }

const NOT_NET = "Il progetto non contiene progetti .NET";
const NONE = "Nessun progetto da avviare: crea una configurazione";
const PLAY = '<svg width="16" height="16" viewBox="0 0 16 16"><path d="M4.5 2.8v10.4l8.3-5.2z" fill="currentColor"/></svg>';
const isProject = (f: string) => /\.(cs|fs|vb)proj$/i.test(f);

let on: RunEvents;
let panel: RunPanel;
let selector: Selector;
let launchButton: HTMLButtonElement;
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

/** Perché ora non si può avviare (REQ-310, REQ-315, REQ-323, REQ-350, REQ-363, REQ-364, REQ-434). */
function launchBlock(): string | undefined {
  const r = on.repo();
  if (!r) return "Nessun progetto aperto";
  if (!net(r)) return NOT_NET;
  const project = r.project.path;
  if (building(project) || launches.get(project)?.stage === "build") return "È in corso una compilazione";
  if (nugetBusy(project)) return NUGET_BUSY;
  const e = chosen(project);
  if (!e) return NONE;
  return e.blocked ?? undefined;
}

function say(project: string, name: string, text: string): void {
  on.status(on.repo()?.project.path === project ? text : `${name} - ${text}`);
}

export function setupRun(events: RunEvents): void {
  on = events;
  panel = new RunPanel({ link: (l) => void openLink(l), back: () => on.files.focus() });
  selector = new Selector({ configs: () => configs.get(on.repo()?.project.path ?? ""), choose: (name, start) => void choose(name, start), edit });
  launchButton = document.createElement("button");
  launchButton.ariaLabel = "Avvia";
  launchButton.className = "launch";
  launchButton.innerHTML = PLAY;
  launchButton.onmousedown = (e) => e.preventDefault();
  launchButton.onclick = () => void launch();
  const bar = el("runbar");
  const holder = span("", "");
  holder.append(launchButton);
  bar.children[0].after(holder);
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
  selector.paint(e?.name, "Configurazione da avviare");
  launchButton.disabled = !!why;
  (launchButton.parentElement as HTMLElement).title = why && why !== NOT_NET ? why : `Avvia ${e?.name ?? ""} (Maiusc+F10)`;
  on.tabs.setRunning(new Map([...launches].filter(([, l]) => l.stage === "running").map(([project, l]) => [project, `${l.config} avviata`])));
}

/** Sceglie la configurazione `name` del progetto attivo (REQ-322); `start`: la avvia anche (REQ-324). */
async function choose(name: string, start: boolean): Promise<void> {
  const r = on.repo();
  const c = r && configs.get(r.project.path);
  if (!r || !c) return;
  c.selected = name;
  buildChanged();
  await runSave(r.project.path, c.mine.map(plain), name).catch((e) => on.status(String(e)));
  if (start) await launch();
}

/** «Modifica configurazioni...» (REQ-345). */
function edit(): void {
  const r = on.repo();
  if (!r || !net(r)) return;
  const project = r.project.path;
  const c = configs.get(project) ?? { auto: [], mine: [], selected: null, projects: [], warnings: [] };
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

/** «Avvia» (REQ-353): con un'app già avviata chiede di fermarla (REQ-361), chiede i valori (REQ-351), compila e avvia. */
async function launch(): Promise<void> {
  const r = on.repo();
  if (!r || launchBlock()) return;
  const { path: project, root, name } = r.project;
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
    me = { name, config: entry.name, stage: "build" };
    launches.set(project, me);
  } finally {
    release();
  }
  try {
    // Registrato prima di compilare: «Ferma», «Compila» o la chiusura del progetto lo annullano anche prima che parta.
    me.run = await runBegin(project, entry.name);
    if (me.stopped || launches.get(project) !== me) return;
    // Il framework si sceglie una volta sola, dopo il salvataggio: la compilazione e l'avvio usano lo stesso.
    const framework = await build(r, fullPath(root, entry.project), entry.framework);
    if (framework === undefined || launches.get(project) !== me) return;
    if (me.stopped) return say(project, name, `${entry.name} fermata`);
    me.stage = "start";
    buildChanged();
    const started = await runStart(project, me.run, root, { ...plain(entry), framework }, values, new Date().toLocaleTimeString("it-IT"));
    if (launches.get(project) !== me) return;
    if (started.pid === null) return say(project, name, `${entry.name} fermata`);
    me.stage = "running";
    if (on.repo()?.project.path === project) panel.show(false);
  } catch (e) {
    say(project, name, `${entry.name} non avviata: ${e}`);
    if (on.repo()?.project.path === project) panel.show(false);
  } finally {
    if (me.stage !== "running" && me.run !== undefined) void runRelease(project, me.run).catch(() => {});
    if (launches.get(project) === me && me.stage !== "running") launches.delete(project);
    buildChanged();
  }
}

/** L'app è terminata, da sola o con «Ferma» (REQ-358, REQ-360, REQ-362). */
function exited(e: Exit): void {
  if (e.run <= (ended.get(e.project) ?? 0)) return;
  ended.set(e.project, e.run);
  const l = launches.get(e.project);
  if (l?.run === e.run) launches.delete(e.project);
  const name = l?.name ?? e.project;
  if (e.failed) say(e.project, name, `${e.config} non avviata: ${e.failed}`);
  else if (e.stopped) say(e.project, name, `${e.config} fermata`);
  else say(e.project, name, `${e.config} terminata con codice ${e.code ?? "sconosciuto"}`);
  buildChanged();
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

/** Menu «Esegui» (REQ-325): «Compila», «Avvia», «Ferma», poi «Avvia...» e «Modifica configurazioni...». */
export function runMenu(): MenuItem[] {
  const [compile, stopItem] = runItems();
  const why = launchBlock();
  const r = on.repo();
  const dotnet = !!r && net(r);
  return [
    compile,
    { label: "Avvia", keys: "Maiusc+F10", disabled: !!why, title: why, run: () => void launch() },
    stopItem,
    { label: "Avvia...", keys: "Alt+Maiusc+F10", separator: true, disabled: !dotnet, title: dotnet ? undefined : NOT_NET, run: () => selector.open(true) },
    { label: "Modifica configurazioni...", disabled: !dotnet, title: dotnet ? undefined : NOT_NET, run: edit },
  ];
}

/** «Avvio» nel menu «Visualizza» (REQ-325). */
export function runViewItem(usable: boolean): MenuItem {
  return { label: "Avvio", keys: "Alt+4", disabled: !usable, run: () => panel.toggle() };
}

/** Maiusc+F10, Alt+Maiusc+F10, Alt+4 e Ctrl+F nel pannello (REQ-7, REQ-324, REQ-327); vero se il tasto è stato usato.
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
    if (e.altKey) setTimeout(() => selector.open(true));
    else if (!launchBlock()) void launch();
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
