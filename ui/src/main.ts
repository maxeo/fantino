import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type GitError, type Repo, type Status, el, gitStatus, recents, span } from "./api";
import { blameChanged, blameShown, setupBlame } from "./blame/blame";
import { ChangesList, type ChangesState, type Other, totals } from "./changes/list";
import { closing, confirm } from "./dialogs/confirm";
import { columnOpen, setColumnOpen, setupColumn } from "./explorer/column";
import { FilterBox } from "./explorer/filter";
import { Tree, type TreeState } from "./explorer/tree";
import { Files } from "./files/session";
import type { Tab } from "./files/tab";
import { setupAppMenu } from "./menu/appmenu";
import { hidePanel } from "./menu/context";
import "./menu/clipboard";
import { markdownDiskChanged, markdownFind, markdownShown, setupMarkdown } from "./markdown/host";
import { hideEmpty, lockControls, showEmpty } from "./projects/empty";
import { ProjectMenu } from "./projects/menu";
import { type Launch, setupRequests } from "./projects/requests";
import { Tabs } from "./projects/tabs";
import { SearchDialog } from "./search/dialog";
import { NameSearch } from "./search/names";
import { scopesOf } from "./search/scope";
import { setupWindow } from "./window";

/** Ogni quanto, al massimo, si ricontrollano gli altri progetti. */
const OTHERS_AGE = 30_000;
const NO_STATUS: Status = { branch: "", changes: [] };

/** Come si era lasciato un progetto aperto in un'altra scheda; le schede dei file le ricorda `Files`. */
interface Left { view: string; projectView: string; all: boolean; tree: TreeState; list: ChangesState }
const left = new Map<string, Left>();

const status = (text: string) => { el("status").textContent = text; };
const files = new Files({ shown: (t, restoring) => void shown(t, restoring), status });
/** Assente finché non si apre un progetto (REQ-36). */
let repo!: Repo;
/** REQ-30: il progetto attivo non esiste più su disco e resta aperto solo per il testo non salvato. */
let missing = false;
/** Progetto letto, o che non esiste più ma ha testo non salvato: `gone` è il messaggio per la barra di stato. */
type Opened = Repo & { gone?: string };
let git = NO_STATUS;
/** Perché lo stato Git non si legge, da mostrare nella vista Modifiche. */
let gitProblem: string | undefined;
let others: Other[] = [];
let othersAt = 0;
const recentStatus = new Map<string, { at: number; result: Promise<Status | undefined> }>();
let readingOthers = false;
let expandOthers: boolean | undefined;
let readingStatus = false;
let projectId = 0;
let statusId = 0;
let structureId = 0;
let othersId = 0;
let view = "solution";
/** Ultima vista usata tra Soluzione e Cartelle, per l'icona «Progetto» della striscia. */
let projectView = "solution";
let all = false;
/** Avviso arrivato a finestra nascosta: si aggiorna quando torna visibile. */
let pending: boolean | undefined;
/** Albero com'era all'apertura del filtro, e se intanto si è aperto un file dall'albero filtrato. */
let beforeFilter: { tree: TreeState; list: ChangesState } | undefined;
let openedInFilter = false;

/** Percorso del file mostrato nella barra di stato. */
async function shown(t: Tab | undefined, restoring = false): Promise<void> {
  markdownShown(missing ? undefined : t);
  blameShown(missing ? undefined : t);
  el<HTMLButtonElement>("btn-locate").disabled = missing || !t || t.root !== repo.project.root;
  if (!t) {
    el("file").textContent = "";
    return;
  }
  // Il confronto di un altro progetto comincia con il nome di quel progetto.
  const name = t.kind === "diff" && t.project ? t.project : t.root === repo.project.root ? repo.project.name : t.root.split(/[\\/]/).filter(Boolean).pop()!;
  el("file").replaceChildren(...[name, ...t.path.split("/")].map((p) => span("", p)));
  if (!restoring || !left.has(repo.project.path)) await reveal();
}

/** Mostra nell'albero il file aperto; in Modifiche o a colonna chiusa lo farà tornando all'albero. */
async function reveal(): Promise<void> {
  const t = files.active;
  if (t && !missing && view !== "changes" && columnOpen() && t.root === repo.project.root) await tree.reveal(t.path, view, all);
}

const openFile = (path: string, line?: number, endLine?: number) => void files.open(path, line, endLine);
const tree = new Tree(el("tree"), {
  open: (path) => {
    if (filter.open) openedInFilter = true;
    openFile(path);
  },
  status,
});
const otherName = (root: string) => (root === repo.project.root ? undefined : others.find((o) => o.project.root === root)?.project.name);
const list = new ChangesList(el("tree"), {
  open: (root, change) => void files.openDiff(root, change, otherName(root)),
  switchTo: (p) => void openProject(p.path),
  status,
});
/** File della scheda attiva, se è del progetto attivo. */
const activePath = () => (files.active?.root === repo.project.root ? files.active.path : undefined);
const search = new SearchDialog(() => repo.project.root, openFile, () => scopesOf(repo, view === "changes" ? list.selection : tree.selection, activePath()));
const names = new NameSearch(() => repo?.files ?? [], openFile, () => files.focus());
/** Ctrl+Shift+F e «Cerca nei file»: senza progetto non c'è nulla da cercare. */
function openSearch(): void {
  if (!repo || missing) return;
  names.close();
  search.show(files.selectedText());
}
setupMarkdown({ open: openFile, status });
setupBlame({ status });
const tabs = new Tabs(el("tabs"), {
  open: openProject,
  closing: (action) => closing(async () => { await switching; await action(); }),
  close: async (projects, next) => {
    if (!(await files.canCloseProject(projects))) return false;
    const started = performance.now();
    const ready = next ? await readProject(next) : undefined;
    if (next && !ready) return false;
    for (const { path } of projects) files.forgetProject(path);
    if (ready) switching = showProject(ready, started).catch((e) => status(String(e)));
    for (const { path } of projects) left.delete(path);
    return true;
  },
  status,
});
const projects = new ProjectMenu(() => repo?.project.path ?? "", (path) => void openProject(path));
const filter = new FilterBox({
  opened: () => {
    beforeFilter = { tree: tree.snapshot(), list: list.snapshot() };
    openedInFilter = false;
  },
  changed: (text) => {
    expandOthers = undefined;
    tree.setFilter(text);
    list.setFilter(text);
    void draw();
  },
  closed: () => {
    endFilter();
    void draw(openedInFilter);
  },
});

/** L'albero torna com'era prima del filtro. */
function endFilter(): void {
  expandOthers = undefined;
  tree.setFilter("");
  list.setFilter("");
  if (beforeFilter) {
    tree.restore(beforeFilter.tree);
    list.restore(beforeFilter.list);
  }
  beforeFilter = undefined;
}

function setView(v: string): void {
  if (v !== view) expandOthers = undefined;
  view = v;
  if (v !== "changes") projectView = v;
}

const buttons = [...document.querySelectorAll<HTMLButtonElement>("[data-view]")];
async function draw(locate = false): Promise<void> {
  if (!repo || missing) return paintStrip();
  for (const b of buttons) b.classList.toggle("on", b.dataset.view === view);
  el("btn-all").classList.toggle("on", all);
  el("btn-all").hidden = el("btn-locate").hidden = view === "changes";
  paintStrip();
  if (view !== "changes") {
    if (await tree.show(view, all) && locate) await reveal();
    return;
  }
  tree.cancel();
  if (!readingOthers && Date.now() - othersAt > OTHERS_AGE) void reloadOthers();
  showChanges();
}

/** Striscia sul bordo sinistro e totale delle modifiche nella barra di stato a colonna chiusa. */
function paintStrip(): void {
  const open = columnOpen();
  el("strip-project").classList.toggle("on", open && view !== "changes");
  el("strip-changes").classList.toggle("on", open && view === "changes");
  el("st-changes").hidden = open || !git.changes.length;
}

/** Apre la colonna sulla vista `v`; riaprendola il file della scheda attiva torna evidenziato. */
async function openColumn(v: string): Promise<void> {
  const wasOpen = columnOpen();
  const changed = v !== view;
  setColumnOpen(true);
  setView(v);
  if (changed) await draw(true);
  else {
    paintStrip();
    if (!wasOpen) await reveal();
  }
}

function closeColumn(): void {
  setColumnOpen(false);
  paintStrip();
}

/** Un clic sull'icona evidenziata chiude la colonna, sull'altra la apre su quella vista. */
function stripClick(project: boolean): void {
  if (columnOpen() && project === (view !== "changes")) closeColumn();
  else void openColumn(project ? projectView : "changes");
}

/** REQ-74: Alt+1 apre la colonna, porta lo stato attivo nell'albero o, se è già lì, chiude la colonna. */
async function altOne(): Promise<void> {
  const host = el("tree");
  if (columnOpen() && document.activeElement === host) {
    closeColumn();
    files.focus();
    return;
  }
  if (!columnOpen() || view === "changes") await openColumn(projectView);
  host.focus();
}

/** Uno alla volta e solo a richiesta: gli altri progetti non devono pesare. */
async function reloadOthers(): Promise<void> {
  readingOthers = true;
  const id = ++othersId;
  othersAt = Date.now();
  const project = repo.project.path;
  const found: Other[] = [];
  const projects = await recents();
  if (id !== othersId) return;
  for (const root of recentStatus.keys()) if (!projects.some((p) => p.root === root)) recentStatus.delete(root);
  for (const p of projects.filter((p) => p.path !== project)) {
    let entry = recentStatus.get(p.root);
    if (!entry || Date.now() - entry.at > OTHERS_AGE) {
      entry = { at: Date.now(), result: gitStatus(p.root).catch(() => undefined) };
      recentStatus.set(p.root, entry);
    }
    const s = await entry.result;
    if (id !== othersId) return;
    if (s) found.push({ project: p, status: s });
  }
  others = found;
  readingOthers = false;
  if (view === "changes") {
    showChanges();
    if (expandOthers !== undefined) list.expandAll(expandOthers);
  }
  expandOthers = undefined;
}

function showChanges(): void {
  list.show(repo.project.root, git.changes, others, gitProblem, readingStatus || readingOthers);
}

function gitMessage(e: unknown): string {
  const g = e as GitError;
  if (g?.kind === "missing") return "Git non è installato o non si trova";
  if (g?.kind === "notRepo") return "Il progetto non è sotto Git";
  return g?.kind === "failed" ? g.message : String(e);
}

async function reloadStatus(): Promise<void> {
  const id = ++statusId;
  const root = repo.project.root;
  let problem: string | undefined;
  const now = await gitStatus(root).catch((e) => {
    problem = gitMessage(e);
    return NO_STATUS;
  });
  if (id !== statusId) return;
  const first = readingStatus;
  readingStatus = false;
  if (!first && problem === gitProblem && JSON.stringify(now) === JSON.stringify(git)) return;
  git = now;
  gitProblem = problem;
  tabs.setBranch(git.branch);
  el("n-changes").replaceChildren(...totals(git.changes));
  el("st-changes").replaceChildren(...totals(git.changes));
  paintStrip();
  tree.mark(git.changes);
  if (view === "changes") await draw();
}

async function onChanged(structure: boolean): Promise<void> {
  if (missing) return;
  if (!repo || document.hidden) {
    pending = pending || structure;
    return;
  }
  const project = projectId;
  if (structure) {
    const id = ++structureId;
    const now = await invoke<Repo>("current");
    if (id !== structureId || now.project.path !== repo.project.path) return;
    const same = JSON.stringify(now) === JSON.stringify(repo);
    repo = now;
    if (!same || all) {
      if (!same && names.isOpen) names.refresh();
      tree.load(repo, false);
      if (view !== "changes") await draw();
    }
  }
  if (project !== projectId) return;
  await reloadStatus();
  if (project !== projectId) return;
  await files.diskChanged(structure, gitProblem ? undefined : git.changes);
  if (project !== projectId) return;
  markdownDiskChanged();
  blameChanged();
}

function enter(next: Opened): void {
  // Le azioni dei menu e il confronto del commit appartengono al progetto lasciato.
  for (const menu of document.querySelectorAll<HTMLElement>(":popover-open")) menu.hidePopover();
  document.querySelector<HTMLDialogElement>("dialog.commit[open]")?.close();
  hideEmpty();
  names.close();
  projectId++;
  structureId++;
  statusId++;
  othersId++;
  repo = next;
  recentStatus.delete(repo.project.root);
  git = NO_STATUS;
  gitProblem = undefined;
  others = [];
  othersAt = 0;
  readingOthers = false;
  expandOthers = undefined;
  readingStatus = true;
  pending = undefined;
  missing = !!next.gone;
  search.reset();
  tabs.activate(repo.project, missing);
  el("file").textContent = "";
  el("n-changes").replaceChildren();
  el("st-changes").replaceChildren();
  lockControls(missing);
  buttons[0].disabled = !repo.solution;
  // L'albero vuoto non cambia come si era lasciato il progetto: tornando a esistere lo si ritrova.
  const before = missing ? undefined : left.get(repo.project.path);
  const start = repo.solution ? "solution" : "folders";
  view = before?.view ?? start;
  projectView = before?.projectView ?? start;
  all = before?.all ?? false;
  tree.load(repo, true);
  if (before) tree.restore(before.tree);
  list.restore(before?.list);
}

let switching = Promise.resolve();
function openProject(path: string): Promise<void> {
  switching = switching.then(() => switchProject(path)).catch((e) => status(String(e)));
  return switching;
}

async function switchProject(path: string): Promise<void> {
  const started = performance.now();
  // Cambiando progetto il testo delle schede si salva.
  await files.saveCurrent();
  const next = await readProject(path);
  if (next) await showProject(next, started);
}

async function readProject(path: string): Promise<Opened | undefined> {
  try {
    return await invoke<Repo>("open_project", { path });
  } catch (e) {
    // REQ-30: con testo non salvato la scheda resta e il progetto si apre vuoto, per leggere e copiare quel testo.
    const kept = files.keeps(path);
    if (kept) return { project: kept, files: [], solution: null, gone: String(e) };
    // Il progetto attivo resta, anche se non esiste più: un'altra scheda lo sostituirà chiudendolo.
    if (path !== repo?.project.path) tabs.drop(path);
    status(String(e));
    return;
  }
}

async function showProject(next: Opened, started: number): Promise<void> {
  // Cambiando progetto il filtro si chiude e l'albero lasciato torna com'era prima del filtro.
  if (filter.hide()) endFilter();
  if (repo && !missing) left.set(repo.project.path, { view, projectView, all, tree: tree.snapshot(), list: list.snapshot() });
  enter(next);
  if (next.gone) {
    await invoke("leave_project");
    paintStrip();
    await files.enter(repo.project, true);
    status(next.gone);
    return;
  }
  await Promise.all([draw(), files.enter(repo.project)]);
  status(`${repo.files.length} file, pronto in ${Math.round(performance.now() - started)} ms`);
  void reloadStatus();
}

for (const b of buttons) b.onclick = () => { setView(b.dataset.view!); void draw(true); };
el("file").onclick = () => {
  if (view === "changes") setView(projectView);
  setColumnOpen(true);
  void draw(true);
};
el("btn-all").onclick = () => { all = !all; void draw(); };
el("btn-locate").onclick = () => {
  const t = files.active;
  if (t && t.root === repo.project.root) void tree.reveal(t.path, view, all);
};
function expand(open: boolean): void {
  if (view !== "changes") return void (open ? tree.expandAll() : tree.collapseAll());
  if (readingOthers) expandOthers = open;
  list.expandAll(open);
}
el("btn-expand").onclick = () => expand(true);
el("btn-collapse").onclick = () => expand(false);
el("btn-search").onclick = openSearch;
el("strip-project").onclick = () => stripClick(true);
el("strip-changes").onclick = () => stripClick(false);
el("st-changes").onclick = () => void openColumn("changes");
// REQ-77: tastiera nell'albero e nella vista Modifiche; Esc torna al file senza chiudere la colonna.
el("tree").addEventListener("keydown", (e) => {
  if (missing || e.target !== el("tree") || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === "Escape") files.focus();
  else if (!(view === "changes" ? list.key(e.key) : tree.key(e.key))) return;
  e.preventDefault();
});
function find(replace: boolean): void {
  markdownFind();
  files.find(replace);
}
setupAppMenu({
  files, tabs,
  pick: (command) => void projects.pick(command),
  recents: (at, bar, onClose) => void projects.show(at, bar, onClose),
  usable: () => !!repo && !missing,
  search: openSearch, names: () => names.show(), find,
  tree: () => void altOne(), changes: () => void openColumn("changes"),
  exit: () => void getCurrentWindow().close(),
});
window.addEventListener("keydown", (e) => {
  const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;
  const modal = !!document.querySelector("dialog[open]");
  const busy = document.body.inert || !!document.querySelector("dialog.confirm[open]");
  // L'annulla nativo della pagina può cambiare l'ultimo editor anche quando è nascosto.
  if (ctrl && (e.code === "KeyZ" || e.code === "KeyY") &&
      !(e.target instanceof HTMLElement && (e.target.isContentEditable || e.target.matches("input, textarea")))) {
    e.preventDefault();
    return;
  }
  if (e.key === "F5" || (ctrl && e.code === "KeyR" && e.shiftKey)) {
    e.preventDefault();
    return;
  }
  if (busy && ctrl && ["KeyS", "KeyF", "KeyR", "KeyW", "KeyT", "F4"].includes(e.code)) e.preventDefault();
  else if (ctrl && e.shiftKey && e.code === "KeyF") openSearch();
  // REQ-156: ricerca dei file per nome.
  else if (ctrl && e.shiftKey && e.code === "KeyN") { if (repo && !missing && !modal && !busy) names.show(); }
  else if (ctrl && !e.shiftKey && e.code === "KeyS") void files.saveAll().then(status);
  else if (ctrl && e.shiftKey && e.code === "KeyT") { if (!modal) void files.reopen(); }
  else if (ctrl && !e.shiftKey && (e.key === "F4" || e.code === "KeyW")) { if (!modal) void files.closeActive(); }
  else if (ctrl && !e.shiftKey && (e.code === "KeyF" || e.code === "KeyR")) { if (!modal) find(e.code === "KeyR"); }
  else if (e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey && e.code === "Digit1") { if (!modal && !busy) void altOne(); }
  else return;
  hidePanel();
  e.preventDefault();
  e.stopPropagation();
}, true);
// La finestra non più attiva salva il testo delle schede.
window.addEventListener("blur", () => void files.saveCurrent());
document.addEventListener("visibilitychange", () => {
  if (document.hidden || pending === undefined) return;
  const structure = pending;
  pending = undefined;
  void onChanged(structure);
});
setupColumn();
paintStrip();
await setupWindow(async () => {
  try {
    await switching;
    return await files.closeWindow();
  } catch (e) {
    return confirm({ title: "Non è stato possibile salvare i file", text: String(e), ok: "Chiudi senza salvare" });
  }
});
await listen<boolean>("repo-changed", (e) => void switching.then(() => onChanged(e.payload)));
// REQ-33 - REQ-38: progetto indicato, recente più nuovo o nessun progetto; il messaggio resta nella barra di stato.
const start = await invoke<Launch>("start");
if (start.path) await openProject(start.path);
if (!repo) showEmpty({ pickSolution: () => void projects.pick("pick_solution"), pickFolder: () => void projects.pick("pick_folder") });
if (start.warning) status(start.warning);
// REQ-39: progetti indicati da lanci successivi, nella stessa finestra.
await setupRequests(async (l) => {
  // REQ-30: il percorso non esiste più, ma la sua scheda ha testo non salvato da poter ancora leggere.
  const kept = !l.path && l.asked ? tabs.find(l.asked, (p) => !!files.keeps(p)) : undefined;
  if (kept) return openProject(kept.path);
  if (l.path) await openProject(l.path);
  if (l.warning) status(l.warning);
});
