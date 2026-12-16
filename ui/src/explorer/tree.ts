import { invoke } from "@tauri-apps/api/core";
import { type Change, type Project, type Repo, type Solution, span } from "../api";
import { type Icon, icon } from "./icons";
import { nest } from "./nesting";

interface Node {
  /** Identifica il nodo tra un ridisegno e l'altro, per ricordare cosa era aperto. */
  key: string;
  name: string;
  icon: Icon;
  /** Testo grigio accanto al nome. */
  note?: string;
  /** Fuori dall'indice: nascosto, ignorato da Git o escluso. */
  off?: boolean;
  /** File da aprire; assente nelle cartelle. */
  path?: string;
  children?: () => Node[] | Promise<Node[]>;
}

const byName = (a: string, b: string) => a.localeCompare(b, "it", { sensitivity: "base" });
const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);

export interface TreeState { expanded: string[]; selected: string; top: number }

/** Albero: le righe di una cartella si creano solo quando la si apre. */
export class Tree {
  private repo!: Repo;
  private selected = "";
  private expanded = new Set<string>();
  private kinds = new Map<string, Change["kind"]>();
  /** Contenuto indicizzato di ogni cartella. */
  private dirs = new Map<string, { dirs: Set<string>; files: string[] }>();
  private drawing = 0;
  private restoreTop?: number;

  constructor(private host: HTMLElement, private open: (path: string) => void) {}

  /** Cambia elenco dei file; `fresh` se è un altro progetto. */
  load(repo: Repo, fresh: boolean): void {
    this.repo = repo;
    if (fresh) {
      this.expanded = new Set(["sln", "root"]);
      this.selected = "";
      this.kinds.clear();
    }
    this.dirs.clear();
    this.dir("");
    for (const path of repo.files) {
      const at = path.lastIndexOf("/");
      this.dir(at < 0 ? "" : path.slice(0, at)).files.push(path.slice(at + 1));
    }
  }

  /** Cosa è aperto e selezionato, per ritrovarlo tornando sul progetto. */
  snapshot(): TreeState {
    return { expanded: [...this.expanded], selected: this.selected, top: this.host.scrollTop };
  }

  restore(s: TreeState): void {
    this.expanded = new Set(s.expanded);
    this.selected = s.selected;
    this.restoreTop = s.top;
  }

  /** `all`: mostra anche ciò che è fuori dall'indice o dai progetti. */
  async show(view: string, all: boolean): Promise<void> {
    const run = ++this.drawing;
    const sln = view === "solution" ? this.repo.solution : null;
    const root: Node = sln ? this.solution(sln, all)
      : { key: "root", name: this.repo.project.root.split(/[\\/]/).filter(Boolean).pop() ?? "", icon: "folder", children: () => this.content("", all, false) };
    // Si disegna a parte e si sostituisce alla fine, così l'albero non sfarfalla.
    const body = document.createElement("div");
    await this.row(body, root, 0);
    if (run !== this.drawing) return;
    const top = this.restoreTop ?? this.host.scrollTop;
    this.restoreTop = undefined;
    this.host.replaceChildren(body);
    this.host.scrollTop = top;
  }

  /** Annulla un disegno in corso, quando il pannello passa ad altro. */
  cancel(): void {
    this.drawing++;
  }

  /** Apre le cartelle che portano al file, lo seleziona e lo porta in vista. */
  async reveal(path: string, view: string, all: boolean): Promise<void> {
    this.selected = path;
    const sln = view === "solution" ? this.repo.solution : null;
    const parts = path.split("/");
    const name = parts.pop()!;
    const dirs = parts.map((_, i) => parts.slice(0, i + 1).join("/"));
    // Il progetto che contiene il file è quello con la cartella più lunga.
    const project = sln?.projects.filter((p) => !p.dir || path.startsWith(`${p.dir}/`)).sort((a, b) => b.dir.length - a.dir.length)[0];
    const keys = [sln ? "sln" : "root"];
    if (project) {
      project.folders.forEach((_, i) => keys.push(`sln:${project.folders.slice(0, i + 1).join("/")}`));
      keys.push(`project:${project.dir}/${project.name}`);
    }
    for (const d of dirs) if (!project || d.length > project.dir.length) keys.push(`dir:${d}`);
    if (sln) {
      // Risale i file collegati: Form.it.resx -> Form.resx -> Form.cs.
      const linked = nest(this.dirs.get(parts.join("/"))?.files ?? []);
      for (let at: string | undefined = name; at; ) {
        at = [...linked].find(([, inside]) => inside.includes(at!))?.[0];
        if (at) keys.push(`file:${join(parts.join("/"), at)}`);
      }
    }
    if (keys.some((k) => !this.expanded.has(k)) || !this.find(path)) {
      for (const k of keys) this.expanded.add(k);
      await this.show(view, all);
    }
    this.host.querySelector(".row.sel")?.classList.remove("sel");
    const row = this.find(path);
    row?.classList.add("sel");
    const box = this.host.getBoundingClientRect();
    const at = row?.getBoundingClientRect();
    if (at && (at.top < box.top || at.bottom > box.bottom)) row!.scrollIntoView({ block: "center" });
  }

  private find(path: string): HTMLElement | undefined {
    return [...this.host.querySelectorAll<HTMLElement>(".row[data-path]")].find((r) => r.dataset.path === path);
  }

  /** Colora i file modificati e nuovi, anche quelli già visibili. */
  mark(changes: Change[]): void {
    this.kinds = new Map(changes.map((c) => [c.path, c.kind]));
    for (const row of this.host.querySelectorAll<HTMLElement>(".row[data-path]")) this.color(row);
  }

  private color(row: HTMLElement): void {
    row.classList.remove("modified", "added", "renamed", "conflict", "deleted");
    const kind = this.kinds.get(row.dataset.path!);
    if (kind) row.classList.add(kind);
  }

  private dir(path: string) {
    let d = this.dirs.get(path);
    if (!d) {
      d = { dirs: new Set(), files: [] };
      this.dirs.set(path, d);
      if (path) {
        const at = path.lastIndexOf("/");
        this.dir(at < 0 ? "" : path.slice(0, at)).dirs.add(path.slice(at + 1));
      }
    }
    return d;
  }

  private solution(sln: Solution, all: boolean): Node {
    const count = (n: number) => (n === 1 ? "1 progetto" : `${n} progetti`);
    const level = (projects: Project[], prefix: string[]): Node[] => {
      const depth = prefix.length;
      const folders = [...new Set(projects.filter((p) => p.folders.length > depth).map((p) => p.folders[depth]))].sort(byName);
      return [
        ...folders.map((name): Node => {
          const inside = projects.filter((p) => p.folders[depth] === name);
          const at = [...prefix, name];
          return { key: `sln:${at.join("/")}`, name, icon: "folder", note: count(inside.length), children: () => level(inside, at) };
        }),
        ...projects.filter((p) => p.folders.length === depth).sort((a, b) => byName(a.name, b.name))
          .map((p): Node => ({ key: `project:${p.dir}/${p.name}`, name: p.name, icon: "project", children: () => this.content(p.dir, all, true) })),
      ];
    };
    const children = async () => [...level(sln.projects, []), ...(all ? await this.content("", true, true) : [])];
    return { key: "sln", name: sln.name, icon: "solution", note: count(sln.projects.length), children };
  }

  private async content(dir: string, all: boolean, group: boolean): Promise<Node[]> {
    const known = this.dirs.get(dir);
    const indexed = new Set(known?.files);
    let dirs = [...(known?.dirs ?? [])];
    let files = [...indexed];
    if (all) {
      const entries = await invoke<{ name: string; dir: boolean }[]>("list_dir", { path: dir });
      dirs = entries.filter((e) => e.dir).map((e) => e.name);
      files = entries.filter((e) => !e.dir).map((e) => e.name);
    }
    const linked = group ? nest(files) : new Map<string, string[]>();
    const hidden = new Set([...linked.values()].flat());
    const file = (name: string): Node => {
      const path = join(dir, name);
      const inside = linked.get(name);
      return { key: `file:${path}`, name, icon: "file", path, off: !indexed.has(name), children: inside && (() => inside.sort(byName).map(file)) };
    };
    return [
      ...dirs.sort(byName).map((name): Node => {
        const path = join(dir, name);
        const off = !known?.dirs.has(name);
        return { key: `dir:${path}`, name, icon: "folder", off, note: off ? "fuori indice" : undefined, children: () => this.content(path, all, group) };
      }),
      ...files.filter((f) => !hidden.has(f)).sort(byName).map(file),
    ];
  }

  private async row(parent: HTMLElement, node: Node, depth: number): Promise<void> {
    const row = document.createElement("div");
    row.className = node.off ? "row off" : "row";
    row.style.paddingLeft = `${6 + depth * 16}px`;
    const arrow = document.createElement("i");
    row.append(arrow, icon(node.icon, node.name), node.name);
    if (node.note) row.append(span("note", node.note));
    if (node.path) {
      row.dataset.path = node.path;
      row.tabIndex = -1;
      row.onkeydown = (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          this.open(node.path!);
        }
      };
      row.classList.toggle("sel", node.path === this.selected);
      this.color(row);
    }
    parent.append(row);

    let body: HTMLElement | undefined;
    const expand = async () => {
      if (body) {
        body.remove();
        body = undefined;
        arrow.className = "closed";
        return;
      }
      const b = (body = document.createElement("div"));
      arrow.className = "open";
      row.after(b);
      const children = await Promise.resolve(node.children!()).catch((e): Node[] => [{ key: "", name: String(e), icon: "file", off: true }]);
      for (const c of children) await this.row(b, c, depth + 1);
    };
    const toggle = () => {
      if (body) this.expanded.delete(node.key);
      else this.expanded.add(node.key);
      void expand();
    };
    if (node.children) {
      arrow.className = "closed";
      // Su un file con altri collegati la freccia apre il gruppo, il nome apre il file.
      arrow.onclick = (e) => { e.stopPropagation(); toggle(); };
      arrow.ondblclick = (e) => e.stopPropagation();
      if (this.expanded.has(node.key)) await expand();
    }
    row.onclick = () => {
      if (!node.path) {
        if (node.children) toggle();
        return;
      }
      // Un clic seleziona soltanto, il doppio clic apre.
      this.host.querySelector(".row.sel")?.classList.remove("sel");
      row.classList.add("sel");
      row.focus({ preventScroll: true });
      this.selected = node.path;
    };
    if (node.path) row.ondblclick = () => this.open(node.path!);
  }
}
