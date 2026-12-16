import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { type Change, type Repo, type Status, committedText, el, gitStatus, readFile, recents, span } from "./api";
import { ChangesList, type Other, totals } from "./changes/list";
import { Viewer } from "./editor/viewer";
import { Tree, type TreeState } from "./explorer/tree";
import { ProjectMenu } from "./projects/menu";
import { Tabs } from "./projects/tabs";
import { SearchDialog } from "./search/dialog";
import { setupWindow } from "./window";

/** Ogni quanto, al massimo, si ricontrollano gli altri progetti. */
const OTHERS_AGE = 30_000;
const NO_STATUS: Status = { branch: "", changes: [] };

interface Target { root: string; path: string; change?: Change }

/** Come si era lasciato un progetto aperto in un'altra scheda. */
interface Left { view: string; all: boolean; shown?: Target; tree: TreeState }
const left = new Map<string, Left>();

const viewer = new Viewer(el("editor"));
let repo!: Repo;
let status = NO_STATUS;
let others: Other[] = [];
let othersAt = 0;
let view = "solution";
let all = false;
/** Cosa c'è nell'editor, per rileggerlo quando cambia su disco. */
let shown: Target | undefined;
/** Avviso arrivato a finestra nascosta: si aggiorna quando torna visibile. */
let pending: boolean | undefined;

async function load({ root, path, change }: Target): Promise<{ text: string; original?: string }> {
  if (!change) return { text: await readFile(root, path) };
  return {
    text: change.kind === "deleted" ? "" : await readFile(root, path),
    original: change.kind === "added" ? "" : await committedText(root, change.oldPath ?? path),
  };
}

async function open(target: Target, line?: number, endLine?: number): Promise<void> {
  const started = performance.now();
  try {
    const { text, original } = await load(target);
    viewer.show(target.path, text, line, endLine, original);
    shown = target;
    const name = target.root === repo.project.root ? repo.project.name : target.root.split(/[\\/]/).filter(Boolean).pop()!;
    el("file").replaceChildren(...[name, ...target.path.split("/")].map((p) => span("", p)));
    await reveal();
    el("status").textContent = target.change ? "Differenze rispetto all'ultimo commit" : `Aperto in ${Math.round(performance.now() - started)} ms`;
    if (!target.change) viewer.focus();
  } catch (e) {
    el("status").textContent = `${target.path}: ${e}`;
  }
}

/** Mostra nell'albero il file aperto; in Modifiche lo farà tornando all'albero. */
async function reveal(): Promise<void> {
  if (shown && view !== "changes" && shown.root === repo.project.root) await tree.reveal(shown.path, view, all);
}

const openFile = (path: string, line?: number, endLine?: number) => void open({ root: repo.project.root, path }, line, endLine);
const tree = new Tree(el("tree"), openFile);
const list = new ChangesList(el("tree"), (root, change) => void open({ root, path: change.path, change }), (p) => void openProject(p.path));
const search = new SearchDialog(() => repo.project.root, openFile);
const tabs = new Tabs(el("tabs"), (path) => void openProject(path), (path) => left.delete(path));
new ProjectMenu(() => repo.project.path, (path) => void openProject(path));

const buttons = [...document.querySelectorAll<HTMLButtonElement>("[data-view]")];
async function draw(): Promise<void> {
  for (const b of buttons) b.classList.toggle("on", b.dataset.view === view);
  el("btn-all").classList.toggle("on", all);
  el("btn-all").hidden = view === "changes";
  if (view !== "changes") {
    await tree.show(view, all);
    return;
  }
  tree.cancel();
  list.show(repo.project.root, status.changes, others);
  if (Date.now() - othersAt > OTHERS_AGE) void reloadOthers();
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
  if (view === "changes") list.show(repo.project.root, status.changes, others);
}

async function reloadStatus(): Promise<void> {
  const root = repo.project.root;
  const now = await gitStatus(root).catch(() => NO_STATUS);
  if (repo.project.root !== root || JSON.stringify(now) === JSON.stringify(status)) return;
  status = now;
  tabs.setBranch(status.branch);
  el("n-changes").replaceChildren(...totals(status.changes));
  tree.mark(status.changes);
  if (view === "changes") await draw();
}

async function reloadShown(): Promise<void> {
  const target = shown;
  if (!target) return;
  if (target.change && target.root === repo.project.root) target.change = status.changes.find((c) => c.path === target.path) ?? target.change;
  const fresh = await load(target).catch(() => undefined);
  if (fresh && shown === target) viewer.refresh(fresh.text, fresh.original);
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
  await reloadShown();
}

function enter(next: Repo): void {
  repo = next;
  status = NO_STATUS;
  others = [];
  othersAt = 0;
  shown = undefined;
  pending = undefined;
  viewer.clear();
  search.reset();
  tabs.activate(repo.project);
  el("file").textContent = "";
  el("n-changes").replaceChildren();
  buttons[0].disabled = !repo.solution;
  const before = left.get(repo.project.path);
  view = before?.view ?? (repo.solution ? "solution" : "folders");
  all = before?.all ?? false;
  tree.load(repo, true);
  if (before) tree.restore(before.tree);
}

async function openProject(path: string): Promise<void> {
  const started = performance.now();
  try {
    const next = await invoke<Repo>("open_project", { path });
    if (repo) left.set(repo.project.path, { view, all, shown, tree: tree.snapshot() });
    enter(next);
    await draw();
    const file = left.get(repo.project.path)?.shown;
    if (file) await open(file);
    el("status").textContent = `${repo.files.length} file, pronto in ${Math.round(performance.now() - started)} ms`;
    await reloadStatus();
  } catch (e) {
    tabs.drop(path);
    el("status").textContent = String(e);
  }
}

for (const b of buttons) b.onclick = () => { view = b.dataset.view!; void draw().then(reveal); };
el("file").onclick = () => {
  if (view === "changes") view = repo.solution ? "solution" : "folders";
  void draw().then(reveal);
};
el("btn-all").onclick = () => { all = !all; void draw(); };
el("btn-search").onclick = () => search.show(viewer.selectedText());
window.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.code === "KeyF") { e.preventDefault(); search.show(viewer.selectedText()); }
}, true);
document.addEventListener("visibilitychange", () => {
  if (document.hidden || pending === undefined) return;
  const structure = pending;
  pending = undefined;
  void onChanged(structure);
});
await setupWindow();
await listen<boolean>("repo-changed", (e) => void onChanged(e.payload));
await openProject(await invoke<string>("start_path"));
