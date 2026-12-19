import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { NO_STATUS, type Repo, el, gitStatus } from "./api";
import { blameChanged, blameShown, setupBlame } from "./blame/blame";
import { ChangesList, type ChangesState, totals } from "./changes/list";
import { OtherProjects } from "./changes/others";
import { closing, confirm } from "./dialogs/confirm";
import { columnOpen, setColumnOpen, setupColumn } from "./explorer/column";
import { Entries } from "./explorer/entries";
import { FilterBox } from "./explorer/filter";
import { Tree, type TreeState } from "./explorer/tree";
import { Files } from "./files/session";
import type { Tab } from "./files/tab";
import { gitMessage } from "./git/api";
import { closeGuard } from "./git/ops";
import { GitView } from "./git/view";
import { HistoryPanel } from "./history/panel";
import { setupSelection } from "./history/selection";
import { buildChanged, closingRuns, forgetBuild, setupBuild } from "./build/runner";
import { nugetItems, setupNuget } from "./nuget/panel";
import { forgetRun, setupRun } from "./run/runner";
import { setupKeys } from "./keys";
import { forgetTour, setupAgents } from "./agents/agents";
import { setupAppMenu } from "./menu/appmenu";
import { setupNavigation } from "./nav/goto";
import { markdownDiskChanged, markdownFind, markdownShown, setupMarkdown } from "./markdown/host";
import { steps } from "./open/api";
import { OpenDialog } from "./open/dialog";
import { hideEmpty, lockControls } from "./projects/empty";
import { ProjectMenu } from "./projects/menu";
import { launch } from "./projects/launch";
import { Tabs } from "./projects/tabs";
import { SearchDialog } from "./search/dialog";
import { NameSearch } from "./search/names";
import { scopesOf } from "./search/scope";
import { showPath, status } from "./statusbar";
import { setupWindow } from "./window";

/** Come si era lasciato un progetto aperto in un'altra scheda; le schede dei file le ricorda `Files`. */
interface Left { view: string; projectView: string; all: boolean; tree: TreeState; list: ChangesState }
const left = new Map<string, Left>();

const files = new Files({ shown: (t, restoring) => void shown(t, restoring), status, history: (path) => history.item(path, false) });
/** Assente finché non si apre un progetto (REQ-36). */
let repo!: Repo;
/** REQ-30: il progetto attivo non esiste più su disco e resta aperto solo per il testo non salvato. */
let missing = false;
/** Progetto letto, o che non esiste più ma ha testo non salvato: `gone` è il messaggio per la barra di stato. */
type Opened = Repo & { gone?: string };
let git = NO_STATUS;
/** Perché lo stato Git non si legge, da mostrare nella vista Modifiche. */
let gitProblem: string | undefined;
const others = new OtherProjects(() => tabs.opened, () => {
  if (view === "changes") {
    showChanges();
    if (expandOthers) list.expandAll(expandOthers.open, expandOthers.known);
  }
  if (!others.reading) expandOthers = undefined;
});
let expandOthers: { open: boolean; known: Set<string> } | undefined;
let readingStatus = false;
let projectId = 0;
let statusId = 0;
let structureId = 0;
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
  if (!t) return showPath([]);
  // Il confronto di un altro progetto comincia con il nome di quel progetto.
  const name = t.kind === "diff" && t.project ? t.project : t.root === repo.project.root ? repo.project.name : t.root.split(/[\\/]/).filter(Boolean).pop()!;
  showPath([name, ...t.path.split("/")]);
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
  items: (e) => [...entries.items(e), ...nugetItems(e), ...(e.fixed ? [] : [{ ...history.item(e.path, e.dir), separator: true }])],
  several: (paths) => [history.several(paths)], status,
});
const entries = new Entries({
  repo: () => repo, files, tree, status,
  refresh: () => onChanged(true),
  reveal: async (path, folder) => { if (view !== "changes") await tree.reveal(path, view, all, folder); },
});
const otherName = (root: string) => (root === repo.project.root ? undefined : others.list.find((o) => o.project.root === root)?.project.name);
const list = new ChangesList(el("tree"), {
  open: (root, change) => void files.openDiff(root, change, otherName(root)),
  switchTo: (p) => void openProject(p.path), status, others,
  picked: () => gitView.paint(),
  history: (path, folder) => history.item(path, folder),
  discard: (c) => void gitView.discard(c),
  discardBlock: () => gitView.discardBlock(),
});
/** File della scheda attiva, se è del progetto attivo. */
const activePath = () => (files.active?.root === repo.project.root ? files.active.path : undefined);
const search = new SearchDialog(() => repo.project.root, openFile, () => scopesOf(repo, view === "changes" ? list.selection : tree.selection, activePath()), (path) => files.tabTexts().get(path));
const navigation = await setupNavigation(files, status, () => search.close());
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
  close: (projects, next) => closingRuns(projects.map((p) => p.path), async () => {
    // REQ-201: prima l'operazione Git in corso, poi il testo non salvato.
    if (!(await closeGuard(projects))) return false;
    if (!(await files.canCloseProject(projects))) return false;
    const started = performance.now();
    const ready = next ? await readProject(next) : undefined;
    if (next && !ready) return false;
    for (const { path } of projects) files.forgetProject(path);
    if (ready) switching = showProject(ready, started).catch((e) => status(String(e)));
    for (const { path } of projects) left.delete(path);
    return true;
  }),
  status, dropped: (path) => { forgetBuild(path); forgetRun(path); forgetTour(path); others.retab(); },
  branch: (at) => gitView.branchMenu(at),
});
const gitView = new GitView({
  repo: () => (repo && !missing ? { root: repo.project.root, name: repo.project.name, path: repo.project.path } : undefined),
  status: () => git,
  problem: () => gitProblem,
  list, tabs,
  save: (paths) => files.saveFiles(paths),
  prepareDiscard: (c) => files.prepareDiscard(c),
  say: status,
  refresh: () => onChanged(true),
  openChanges: () => openColumn("changes"),
  changesShown: () => columnOpen() && view === "changes",
});
const history = new HistoryPanel({
  root: () => (repo && !missing ? repo.project.root : undefined),
  changes: () => git.changes,
  openDiff: (root, c, commit, line) => files.openDiff(root, c, undefined, commit, line),
  save: async (path) => (await files.saveFiles([path])).failed[0],
  openFile, status, back: () => files.focus(),
});
setupSelection(files, history, () => (repo && !missing ? repo.project.root : undefined));
for (const setup of [setupBuild, setupNuget, setupRun]) setup({ repo: () => (repo && !missing ? repo : undefined), files, tabs, status });
/** REQ-16: con un file qualsiasi si apre la sua cartella e poi il file. */
const opening = new OpenDialog(async (path, file) => {
  await openProject(path);
  if (file && repo && !missing && steps(repo.project.root, file)) openFile(steps(repo.project.root, file)!.join("/"));
});
const pick = () => void opening.start();
const projects = new ProjectMenu(() => repo?.project.path ?? "", (path) => void openProject(path), pick);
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
  el("btn-group").hidden = view !== "changes";
  paintStrip();
  if (view !== "changes") {
    if (await tree.show(view, all) && locate) await reveal();
    return;
  }
  tree.cancel();
  others.refresh(repo.project.path);
  showChanges();
}

/** Striscia sul bordo sinistro e totale delle modifiche nella barra di stato a colonna chiusa. */
function paintStrip(): void {
  const open = columnOpen();
  el("strip-project").classList.toggle("on", open && view !== "changes");
  el("strip-changes").classList.toggle("on", open && view === "changes");
  el("st-changes").hidden = open || !git.changes.length;
  gitView.paint();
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
    if (!wasOpen && v === "changes") showChanges();
    else if (!wasOpen) await reveal();
  }
}

function closeColumn(): void { setColumnOpen(false); paintStrip(); }

/** Un clic sull'icona evidenziata chiude la colonna, sull'altra la apre su quella vista. */
function stripClick(project: boolean): void {
  if (columnOpen() && project === (view !== "changes")) closeColumn();
  else void openColumn(project ? projectView : "changes");
}

/** REQ-74, REQ-211: Alt+1 e Alt+0 aprono la colonna sull'albero o sulle modifiche e portano lì lo stato attivo; se è
 * già lì, chiudono la colonna e tornano al file. */
async function altKey(changes: boolean): Promise<void> {
  const host = el("tree");
  const here = changes === (view === "changes");
  if (columnOpen() && here && document.activeElement === host) {
    closeColumn();
    files.focus();
    return;
  }
  if (!columnOpen() || !here) await openColumn(changes ? "changes" : projectView);
  host.focus();
}

function showChanges(): void {
  list.show(repo.project.root, repo.project.name, git.changes, others.list, gitProblem, readingStatus || others.reading);
  // I conteggi dell'area del commit vengono dall'elenco appena mostrato.
  gitView.paint();
}

let reading: Promise<void> | undefined;
/** Rilegge lo stato Git. Se intanto parte una lettura più recente si aspetta quella: alla fine l'elenco è aggiornato. */
const reloadStatus = (): Promise<void> => (reading = readStatus());

async function readStatus(): Promise<void> {
  const id = ++statusId;
  const project = projectId;
  const root = repo.project.root;
  let problem: string | undefined;
  const now = await gitStatus(root).catch((e) => {
    problem = gitMessage(e);
    return NO_STATUS;
  });
  // Dopo il cambio di progetto la nuova lettura appartiene a un'altra scheda.
  if (project !== projectId) return;
  if (id !== statusId) return reading;
  const first = readingStatus;
  readingStatus = false;
  if (!first && problem === gitProblem && JSON.stringify(now) === JSON.stringify(git)) return;
  git = now;
  gitProblem = problem;
  // REQ-207: un file uscito dall'elenco, se ricompare, torna scelto per il commit.
  if (!problem) list.prune(root, git.changes);
  gitView.update();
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
    if (!same) buildChanged();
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
  void history.changed();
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
  repo = next;
  others.reset(repo.project.root);
  git = NO_STATUS;
  gitProblem = undefined;
  expandOthers = undefined;
  readingStatus = true;
  pending = undefined;
  missing = !!next.gone;
  navigation.enter(missing ? undefined : repo.project.root);
  search.reset();
  tabs.activate(repo.project, missing);
  showPath([]);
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
  gitView.enter();
  history.enter();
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
    if (kept) return { project: kept, files: [], dirs: [], solution: null, gone: String(e) };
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
el("btn-locate").onclick = () => { const path = activePath(); if (path) void tree.reveal(path, view, all); };
function expand(open: boolean): void {
  if (view !== "changes") return void (open ? tree.expandAll() : tree.collapseAll());
  if (others.reading) expandOthers = { open, known: new Set(others.list.map((o) => o.project.path)) };
  list.expandAll(open);
}
el("btn-expand").onclick = () => expand(true); el("btn-collapse").onclick = () => expand(false);
el("btn-search").onclick = openSearch;
el("strip-project").onclick = () => stripClick(true); el("strip-changes").onclick = () => stripClick(false);
el("strip-history").onclick = () => history.toggle();
el("st-changes").onclick = () => void openColumn("changes");
// REQ-77: tastiera nell'albero e nella vista Modifiche; Esc torna al file senza chiudere la colonna.
el("tree").addEventListener("keydown", (e) => {
  if (!missing && e.target === el("tree") && view === "changes" && e.ctrlKey && e.altKey && !e.shiftKey && e.code === "KeyZ") {
    e.preventDefault();
    return list.discardSelected();
  }
  if (!missing && e.target === el("tree") && view !== "changes" && entries.key(e)) return e.preventDefault();
  if (missing || e.target !== el("tree") || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === "Escape") files.focus();
  else if (!(view === "changes" ? list.key(e.key) : tree.key(e.key, e.shiftKey))) return;
  e.preventDefault();
});
const find = (replace: boolean) => { markdownFind(); files.find(replace); };
const recentProjects = setupAppMenu({
  files, tabs, pick,
  recents: (at, bar, onClose) => void projects.show(at, bar, onClose),
  usable: () => !!repo && !missing,
  search: openSearch, names: () => names.show(), find,
  tree: () => void altKey(false), changes: () => void altKey(true), history: () => history.toggle(),
  navigate: navigation.menu,
  git: () => [...gitView.items(), { label: "Mostra cronologia", keys: "Alt+9", separator: true, disabled: !repo || missing || !!gitProblem, run: () => history.show() }],
  exit: () => void getCurrentWindow().close(),
});
setupKeys({
  open: (recents) => (recents ? recentProjects() : pick()),
  search: openSearch,
  names: () => { if (repo && !missing) names.show(); },
  save: () => void files.saveAll().then(status),
  reopen: () => void files.reopen(), closeTab: () => void files.closeActive(), find,
  column: (changes) => void altKey(changes), history: () => history.key(),
  git: (e) => gitView.key(e),
});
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
await setupWindow(() => closingRuns(undefined, async () => {
  try {
    await switching;
    // REQ-201: prima le operazioni Git in corso, poi il testo non salvato.
    return (await closeGuard()) && (await files.closeWindow());
  } catch (e) {
    return confirm({ title: "Non è stato possibile salvare i file", text: String(e), ok: "Chiudi senza salvare" });
  }
}));
await listen<boolean>("repo-changed", (e) => void switching.then(() => onChanged(e.payload)));
await launch({
  open: openProject, opened: () => !!repo, status, pick,
  // REQ-30: il percorso non esiste più, ma la sua scheda ha testo non salvato da poter ancora leggere.
  kept: (asked) => tabs.find(asked, (p) => !!files.keeps(p))?.path,
});
// REQ-372: comandi degli agenti, dopo il progetto dell'avvio.
await setupAgents({ repo: () => (repo && !missing ? repo : undefined), open: openProject, opened: () => tabs.opened, files, search, git: () => git, status, entered: (l) => tabs.activated(l) });
