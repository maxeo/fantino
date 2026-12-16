import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type GitError, type Repo, type Status, el, gitStatus, recents, span } from "./api";
import { ChangesList, type Other, totals } from "./changes/list";
import { confirm } from "./dialogs/confirm";
import { columnOpen, setColumnOpen, setupColumn } from "./explorer/column";
import { FilterBox } from "./explorer/filter";
import { Tree, type TreeState } from "./explorer/tree";
import { Files } from "./files/session";
import type { Tab } from "./files/tab";
import { setupAppMenu } from "./menu/appmenu";
import "./menu/clipboard";
import { ProjectMenu } from "./projects/menu";
import { Tabs } from "./projects/tabs";
import { SearchDialog } from "./search/dialog";
import { setupWindow } from "./window";

/** Ogni quanto, al massimo, si ricontrollano gli altri progetti. */
const OTHERS_AGE = 30_000;
const NO_STATUS: Status = { branch: "", changes: [] };

/** Come si era lasciato un progetto aperto in un'altra scheda; le schede dei file le ricorda `Files`. */
interface Left { view: string; projectView: string; all: boolean; tree: TreeState }
const left = new Map<string, Left>();

const status = (text: string) => { el("status").textContent = text; };
const files = new Files({ shown: (t) => void shown(t), status });
let repo!: Repo;
let git = NO_STATUS;
/** Perché lo stato Git non si legge, da mostrare nella vista Modifiche. */
let gitProblem: string | undefined;
let others: Other[] = [];
let othersAt = 0;
let view = "solution";
/** Ultima vista usata tra Soluzione e Cartelle, per l'icona «Progetto» della striscia. */
let projectView = "solution";
let all = false;
/** Avviso arrivato a finestra nascosta: si aggiorna quando torna visibile. */
let pending: boolean | undefined;
/** Albero com'era all'apertura del filtro, e se intanto si è aperto un file dall'albero filtrato. */
let beforeFilter: TreeState | undefined;
let openedInFilter = false;

/** Percorso del file mostrato nella barra di stato. */
async function shown(t: Tab | undefined): Promise<void> {
  el<HTMLButtonElement>("btn-locate").disabled = !t || t.root !== repo.project.root;
  if (!t) {
    el("file").textContent = "";
    return;
  }
  // Il confronto di un altro progetto comincia con il nome di quel progetto.
  const name = t.kind === "diff" && t.project ? t.project : t.root === repo.project.root ? repo.project.name : t.root.split(/[\\/]/).filter(Boolean).pop()!;
  el("file").replaceChildren(...[name, ...t.path.split("/")].map((p) => span("", p)));
  await reveal();
}

/** Mostra nell'albero il file aperto; in Modifiche o a colonna chiusa lo farà tornando all'albero. */
async function reveal(): Promise<void> {
  const t = files.active;
  if (t && view !== "changes" && columnOpen() && t.root === repo.project.root) await tree.reveal(t.path, view, all);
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
const search = new SearchDialog(() => repo.project.root, openFile);
const tabs = new Tabs(el("tabs"), { open: (path) => openProject(path), closed: (path) => left.delete(path), canClose: (path) => files.closeProject(path), status });
const projects = new ProjectMenu(() => repo.project.path, (path) => void openProject(path));
const filter = new FilterBox({
  opened: () => {
    beforeFilter = tree.snapshot();
    openedInFilter = false;
  },
  changed: (text) => {
    tree.setFilter(text);
    list.setFilter(text);
    void draw();
  },
  closed: () => {
    endFilter();
    void draw().then(() => (openedInFilter ? reveal() : undefined));
  },
});

/** L'albero torna com'era prima del filtro. */
function endFilter(): void {
  tree.setFilter("");
  list.setFilter("");
  if (beforeFilter) tree.restore(beforeFilter);
  beforeFilter = undefined;
}

function setView(v: string): void {
  view = v;
  if (v !== "changes") projectView = v;
}

const buttons = [...document.querySelectorAll<HTMLButtonElement>("[data-view]")];
async function draw(): Promise<void> {
  for (const b of buttons) b.classList.toggle("on", b.dataset.view === view);
  el("btn-all").classList.toggle("on", all);
  el("btn-all").hidden = el("btn-locate").hidden = view === "changes";
  paintStrip();
  if (view !== "changes") {
    await tree.show(view, all);
    return;
  }
  tree.cancel();
  list.show(repo.project.root, git.changes, others, gitProblem);
  if (Date.now() - othersAt > OTHERS_AGE) void reloadOthers();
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
  if (changed) await draw();
  else paintStrip();
  if (changed || !wasOpen) await reveal();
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
  othersAt = Date.now();
  const project = repo.project.path;
  const found: Other[] = [];
  for (const p of (await recents()).filter((p) => p.path !== project)) {
    const s = await gitStatus(p.root).catch(() => undefined);
    if (repo.project.path !== project) return;
    if (s) found.push({ project: p, status: s });
  }
  others = found;
  if (view === "changes") list.show(repo.project.root, git.changes, others, gitProblem);
}

function gitMessage(e: unknown): string {
  const g = e as GitError;
  if (g?.kind === "missing") return "Git non è installato o non si trova";
  if (g?.kind === "notRepo") return "Il progetto non è sotto Git";
  return g?.kind === "failed" ? g.message : String(e);
}

async function reloadStatus(): Promise<void> {
  const root = repo.project.root;
  let problem: string | undefined;
  const now = await gitStatus(root).catch((e) => {
    problem = gitMessage(e);
    return NO_STATUS;
  });
  if (repo.project.root !== root || (problem === gitProblem && JSON.stringify(now) === JSON.stringify(git))) return;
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
  if (document.hidden) {
    pending = pending || structure;
    return;
  }
  if (structure) {
    const now = await invoke<Repo>("current");
    if (now.project.path !== repo.project.path) return;
    const same = JSON.stringify(now) === JSON.stringify(repo);
    repo = now;
    if (!same) {
      tree.load(repo, false);
      if (view !== "changes") await draw();
    }
  }
  await reloadStatus();
  await files.diskChanged(structure, git.changes);
}

function enter(next: Repo): void {
  repo = next;
  git = NO_STATUS;
  gitProblem = undefined;
  others = [];
  othersAt = 0;
  pending = undefined;
  search.reset();
  tabs.activate(repo.project);
  el("file").textContent = "";
  el("n-changes").replaceChildren();
  el("st-changes").replaceChildren();
  buttons[0].disabled = !repo.solution;
  const before = left.get(repo.project.path);
  const start = repo.solution ? "solution" : "folders";
  view = before?.view ?? start;
  projectView = before?.projectView ?? start;
  all = before?.all ?? false;
  tree.load(repo, true);
  if (before) tree.restore(before.tree);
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
  let next: Repo;
  try {
    next = await invoke<Repo>("open_project", { path });
  } catch (e) {
    tabs.drop(path);
    status(String(e));
    return;
  }
  // Cambiando progetto il filtro si chiude e l'albero lasciato torna com'era prima del filtro.
  if (filter.hide()) endFilter();
  if (repo) left.set(repo.project.path, { view, projectView, all, tree: tree.snapshot() });
  enter(next);
  await Promise.all([draw(), files.enter(repo.project)]);
  status(`${repo.files.length} file, pronto in ${Math.round(performance.now() - started)} ms`);
  await reloadStatus();
}

for (const b of buttons) b.onclick = () => { setView(b.dataset.view!); void draw().then(reveal); };
el("file").onclick = () => {
  if (view === "changes") setView(projectView);
  setColumnOpen(true);
  void draw().then(reveal);
};
el("btn-all").onclick = () => { all = !all; void draw(); };
el("btn-locate").onclick = () => {
  const t = files.active;
  if (t && t.root === repo.project.root) void tree.reveal(t.path, view, all);
};
el("btn-expand").onclick = () => (view === "changes" ? list.expandAll(true) : void tree.expandAll());
el("btn-collapse").onclick = () => (view === "changes" ? list.expandAll(false) : void tree.collapseAll());
el("btn-search").onclick = () => search.show(files.selectedText());
el("strip-project").onclick = () => stripClick(true);
el("strip-changes").onclick = () => stripClick(false);
el("st-changes").onclick = () => void openColumn("changes");
// REQ-77: tastiera nell'albero e nella vista Modifiche; Esc torna al file senza chiudere la colonna.
el("tree").addEventListener("keydown", (e) => {
  if (e.target !== el("tree") || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === "Escape") files.focus();
  else if (!(view === "changes" ? list.key(e.key) : tree.key(e.key))) return;
  e.preventDefault();
});
setupAppMenu({
  pickSolution: () => void projects.pick("pick_solution"),
  pickFolder: () => void projects.pick("pick_folder"),
  recents: () => void projects.show(el("btn-menu")),
  search: () => search.show(files.selectedText()),
  closable: () => tabs.closable,
  closeProject: () => void tabs.closeActive(),
  exit: () => void getCurrentWindow().close(),
});
window.addEventListener("keydown", (e) => {
  const ctrl = (e.ctrlKey || e.metaKey) && !e.altKey;
  const modal = !!document.querySelector("dialog[open]");
  if (e.key === "F5" || (ctrl && e.code === "KeyR" && e.shiftKey)) {
    e.preventDefault();
    return;
  }
  if (ctrl && e.shiftKey && e.code === "KeyF") search.show(files.selectedText());
  else if (ctrl && !e.shiftKey && e.code === "KeyS") void files.saveAll().then(status);
  else if (ctrl && !e.shiftKey && e.key === "F4") { if (!modal) void files.closeActive(); }
  else if (ctrl && !e.shiftKey && (e.code === "KeyF" || e.code === "KeyR")) { if (!modal) files.find(e.code === "KeyR"); }
  else if (e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey && e.code === "Digit1") { if (!modal) void altOne(); }
  else return;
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
    return await files.closeWindow();
  } catch (e) {
    return confirm({ title: "Non è stato possibile salvare i file", text: String(e), ok: "Chiudi senza salvare" });
  }
});
await listen<boolean>("repo-changed", (e) => void onChanged(e.payload));
await openProject(await invoke<string>("start_path"));
