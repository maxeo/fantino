import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { type Repo, type Status, el, gitStatus, recents, span } from "./api";
import { ChangesList, type Other, totals } from "./changes/list";
import { confirm } from "./dialogs/confirm";
import { setupColumn } from "./explorer/column";
import { Tree, type TreeState } from "./explorer/tree";
import { Files } from "./files/session";
import type { Tab } from "./files/tab";
import "./menu/clipboard";
import { ProjectMenu } from "./projects/menu";
import { Tabs } from "./projects/tabs";
import { SearchDialog } from "./search/dialog";
import { setupWindow } from "./window";

/** Ogni quanto, al massimo, si ricontrollano gli altri progetti. */
const OTHERS_AGE = 30_000;
const NO_STATUS: Status = { branch: "", changes: [] };

/** Come si era lasciato un progetto aperto in un'altra scheda; le schede dei file le ricorda `Files`. */
interface Left { view: string; all: boolean; tree: TreeState }
const left = new Map<string, Left>();

const status = (text: string) => { el("status").textContent = text; };
const files = new Files({ shown: (t) => void shown(t), status });
let repo!: Repo;
let git = NO_STATUS;
let others: Other[] = [];
let othersAt = 0;
let view = "solution";
let all = false;
/** Avviso arrivato a finestra nascosta: si aggiorna quando torna visibile. */
let pending: boolean | undefined;

/** Percorso del file mostrato nella barra di stato. */
async function shown(t: Tab | undefined): Promise<void> {
  if (!t) {
    el("file").textContent = "";
    return;
  }
  const name = t.root === repo.project.root ? repo.project.name : t.root.split(/[\\/]/).filter(Boolean).pop()!;
  el("file").replaceChildren(...[name, ...t.path.split("/")].map((p) => span("", p)));
  await reveal();
}

/** Mostra nell'albero il file aperto; in Modifiche lo farà tornando all'albero. */
async function reveal(): Promise<void> {
  const t = files.active;
  if (t && view !== "changes" && t.root === repo.project.root) await tree.reveal(t.path, view, all);
}

const openFile = (path: string, line?: number, endLine?: number) => void files.open(path, line, endLine);
const tree = new Tree(el("tree"), openFile);
const otherName = (root: string) => (root === repo.project.root ? undefined : others.find((o) => o.project.root === root)?.project.name);
const list = new ChangesList(el("tree"), (root, change) => void files.openDiff(root, change, otherName(root)), (p) => void openProject(p.path));
const search = new SearchDialog(() => repo.project.root, openFile);
const tabs = new Tabs(el("tabs"), (path) => void openProject(path), (path) => left.delete(path), (path) => files.closeProject(path));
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
  list.show(repo.project.root, git.changes, others);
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
  if (view === "changes") list.show(repo.project.root, git.changes, others);
}

async function reloadStatus(): Promise<void> {
  const root = repo.project.root;
  const now = await gitStatus(root).catch(() => NO_STATUS);
  if (repo.project.root !== root || JSON.stringify(now) === JSON.stringify(git)) return;
  git = now;
  tabs.setBranch(git.branch);
  el("n-changes").replaceChildren(...totals(git.changes));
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
  others = [];
  othersAt = 0;
  pending = undefined;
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
  if (repo) left.set(repo.project.path, { view, all, tree: tree.snapshot() });
  enter(next);
  await Promise.all([draw(), files.enter(repo.project)]);
  status(`${repo.files.length} file, pronto in ${Math.round(performance.now() - started)} ms`);
  await reloadStatus();
}

for (const b of buttons) b.onclick = () => { view = b.dataset.view!; void draw().then(reveal); };
el("file").onclick = () => {
  if (view === "changes") view = repo.solution ? "solution" : "folders";
  void draw().then(reveal);
};
el("btn-all").onclick = () => { all = !all; void draw(); };
el("btn-search").onclick = () => search.show(files.selectedText());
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
await setupWindow(async () => {
  try {
    return await files.closeWindow();
  } catch (e) {
    return confirm({ title: "Non è stato possibile salvare i file", text: String(e), ok: "Chiudi senza salvare" });
  }
});
await listen<boolean>("repo-changed", (e) => void onChanged(e.payload));
await openProject(await invoke<string>("start_path"));
