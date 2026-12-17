// Nodi delle viste Soluzione e Cartelle, completi o ridotti dal filtro per nome.
import { invoke } from "@tauri-apps/api/core";
import type { Project, Repo, Solution } from "../api";
import type { Icon } from "./icons";
import { nest } from "./nesting";

export interface Node {
  /** Identifica il nodo tra un ridisegno e l'altro, per ricordare cosa era aperto. */
  key: string;
  name: string;
  icon: Icon;
  /** Testo grigio accanto al nome. */
  note?: string;
  /** Fuori indice: nascosto, ignorato da Git, escluso o, nella vista Soluzione, fuori dai progetti. */
  off?: boolean;
  /** File da aprire; assente nelle cartelle. */
  path?: string;
  /** Percorso su disco relativo alla root, per il menu del clic destro; assente nelle cartelle di soluzione. */
  target?: string;
  /** Posizione del testo filtrato nel nome. */
  match?: number;
  /** Cartella su disco di cui sommare le righe cambiate quando il nodo è chiuso (REQ-182). */
  sum?: string;
  /** File collegati, a qualsiasi livello, di un file principale: chiuso ne somma le righe cambiate. */
  group?: string[];
  children?: () => Node[] | Promise<Node[]>;
}

/** File e cartelle mostrati dal filtro. */
interface Keep { dirs: Set<string>; files: Set<string>; text: string }

const byName = (a: string, b: string) => a.localeCompare(b, "it", { sensitivity: "base" });
const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);
const parentOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf("/"), 0));
const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
const count = (n: number) => (n === 1 ? "1 progetto" : `${n} progetti`);

export class Nodes {
  /** File collegato -> file principale, per le cartelle già richieste. */
  private parents = new Map<string, Map<string, string>>();
  /** Contenuto indicizzato di ogni cartella. */
  private dirs = new Map<string, { dirs: Set<string>; files: string[] }>();

  /** File come `App.csproj`: nella vista Soluzione li rappresenta già il loro progetto .NET. */
  private projectFiles: Set<string>;

  constructor(readonly repo: Repo) {
    this.projectFiles = new Set(repo.solution?.projects.map((p) => p.file.toLowerCase()));
    this.dir("");
    for (const path of repo.files) this.dir(parentOf(path)).files.push(nameOf(path));
    for (const path of repo.dirs) this.dir(path);
    // Su Windows la soluzione può scrivere il percorso con maiuscole diverse dal disco.
    if (repo.solution && repo.project.root.includes("\\")) {
      const dirs = new Map([...this.dirs.keys()].map((d) => [d.toLowerCase(), d]));
      for (const p of repo.solution.projects) p.dir = dirs.get(p.dir.toLowerCase()) ?? p.dir;
    }
  }

  /** Cartelle del progetto, dalla radice "" in ordine di nome. */
  get folders(): string[] {
    return [...this.dirs.keys()].sort(byName);
  }

  /** Radice della vista; `all`: anche ciò che è fuori indice. */
  root(view: string, all: boolean): Node {
    const sln = view === "solution" ? this.repo.solution : null;
    return sln ? this.solution(sln, all) : this.folder((dir) => this.content(dir, all, null));
  }

  /** Radice con i soli file il cui nome contiene `text` e ciò che li contiene; `undefined` se nessuno corrisponde. */
  filtered(view: string, text: string, all: boolean): Node | undefined {
    const sln = view === "solution" ? this.repo.solution : null;
    const t = text.toLowerCase();
    const found = this.repo.files.filter((p) => nameOf(p).toLowerCase().includes(t) && (!sln || (this.inProject(sln, p) && (all || !this.projectFiles.has(p.toLowerCase())))));
    if (!found.length) return undefined;
    const keep: Keep = { dirs: new Set(), files: new Set(found), text: t };
    for (const p of found) {
      // Nella vista Soluzione resta anche il file principale dei collegati.
      if (sln) for (const up of this.linkedParents(p)) keep.files.add(up);
      for (let d = parentOf(p); d && !keep.dirs.has(d); d = parentOf(d)) keep.dirs.add(d);
    }
    if (!sln) return this.folder((dir) => this.content(dir, false, null, keep));
    const files = [...keep.files];
    const projects = sln.projects.filter((p) => files.some((f) => !p.dir || f.startsWith(`${p.dir}/`)));
    return this.solution({ ...sln, projects }, false, keep);
  }

  /** Chiavi dei nodi da aprire per arrivare al file. `undefined` se la vista non lo mostra. */
  pathTo(path: string, view: string, all: boolean): string[] | undefined {
    const sln = view === "solution" ? this.repo.solution : null;
    const parts = path.split("/");
    parts.pop();
    const dirs = parts.map((_, i) => parts.slice(0, i + 1).join("/"));
    const project = sln ? this.projectOf(sln, path) : undefined;
    if (sln && !all && (!project || this.projectFiles.has(path.toLowerCase()))) return undefined;
    const keys = [sln ? "sln" : "root"];
    if (project) {
      project.folders.forEach((_, i) => keys.push(`sln:${project.folders.slice(0, i + 1).join("/")}`));
      keys.push(`project:${project.dir}/${project.name}`);
    }
    for (const d of dirs) if (!project || d.length > project.dir.length) keys.push(`dir:${d}`);
    if (sln) for (const up of this.linkedParents(path)) keys.push(`file:${up}`);
    return keys;
  }

  /** File principali che contengono il file: Form.it.resx -> Form.resx -> Form.cs. */
  private linkedParents(path: string): string[] {
    const dir = parentOf(path);
    let parents = this.parents.get(dir);
    if (!parents) {
      parents = new Map();
      for (const [main, children] of nest(this.dirs.get(dir)?.files ?? [])) {
        for (const child of children) parents.set(child, main);
      }
      this.parents.set(dir, parents);
    }
    const out: string[] = [];
    for (let at: string | undefined = nameOf(path); at; ) {
      at = parents.get(at);
      if (at) out.push(join(dir, at));
    }
    return out;
  }

  /** Il progetto che contiene il file è quello con la cartella più lunga. */
  private projectOf(sln: Solution, path: string): Project | undefined {
    return sln.projects.filter((p) => !p.dir || path.startsWith(`${p.dir}/`)).sort((a, b) => b.dir.length - a.dir.length)[0];
  }

  private inProject(sln: Solution, path: string): boolean {
    return sln.projects.some((p) => !p.dir || path.startsWith(`${p.dir}/`));
  }

  /** Cartella che è, contiene o sta dentro un progetto. */
  private dirInProject(sln: Solution, dir: string): boolean {
    return sln.projects.some((p) => !p.dir || p.dir === dir || p.dir.startsWith(`${dir}/`) || dir.startsWith(`${p.dir}/`));
  }

  private dir(path: string) {
    let d = this.dirs.get(path);
    if (!d) {
      d = { dirs: new Set(), files: [] };
      this.dirs.set(path, d);
      if (path) this.dir(parentOf(path)).dirs.add(nameOf(path));
    }
    return d;
  }

  private folder(children: (dir: string) => Promise<Node[]>): Node {
    const name = this.repo.project.root.split(/[\\/]/).filter(Boolean).pop() ?? "";
    return { key: "root", name, icon: "folder", target: "", sum: "", children: () => children("") };
  }

  private solution(sln: Solution, all: boolean, keep?: Keep): Node {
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
          .map((p): Node => ({ key: `project:${p.dir}/${p.name}`, name: p.name, icon: "project", target: p.file, sum: p.dir, children: () => this.content(p.dir, all, sln, keep) })),
      ];
    };
    const children = async () => [...level(sln.projects, []), ...(all && !sln.projects.some((p) => !p.dir) ? await this.content("", true, sln) : [])];
    const file = this.repo.project.path.split(/[\\/]/).pop() ?? "";
    const total = this.repo.solution?.projects.length ?? 0;
    return { key: "sln", name: sln.name, icon: "solution", note: count(total), target: file, children };
  }

  private async content(dir: string, all: boolean, sln: Solution | null, keep?: Keep): Promise<Node[]> {
    const known = this.dirs.get(dir);
    const indexed = new Set(known?.files);
    let dirs = [...(known?.dirs ?? [])];
    let files = [...indexed];
    if (all) {
      const entries = await invoke<{ name: string; dir: boolean }[]>("list_dir", { root: this.repo.project.root, path: dir });
      dirs = entries.filter((e) => e.dir).map((e) => e.name);
      files = entries.filter((e) => !e.dir).map((e) => e.name);
      // Le cartelle dei progetti compaiono già sotto il rispettivo nodo .NET.
      if (sln && !this.inProject(sln, dir + "/")) {
        dirs = dirs.filter((name) => !sln.projects.some((p) => p.dir === join(dir, name)));
      }
    }
    if (keep) {
      dirs = dirs.filter((d) => keep.dirs.has(join(dir, d)));
      files = files.filter((f) => keep.files.has(join(dir, f)));
    }
    else if (sln && !all) files = files.filter((f) => !this.projectFiles.has(join(dir, f).toLowerCase()));
    const linked = sln ? nest(files) : new Map<string, string[]>();
    const hidden = new Set([...linked.values()].flat());
    // Con il filtro alcuni collegati non si vedono, ma la somma li comprende.
    const nested = sln && keep ? nest([...indexed]) : linked;
    const group = (name: string): string[] => (nested.get(name) ?? []).flatMap((c) => [join(dir, c), ...group(c)]);
    const file = (name: string): Node => {
      const path = join(dir, name);
      const inside = linked.get(name);
      const off = !indexed.has(name) || (!!sln && !this.inProject(sln, path));
      const match = keep ? name.toLowerCase().indexOf(keep.text) : -1;
      return {
        key: `file:${path}`, name, icon: "file", path, target: path, off, match: match >= 0 ? match : undefined,
        children: inside && (() => inside.sort(byName).map(file)), group: inside && group(name),
      };
    };
    return [
      ...dirs.sort(byName).map((name): Node => {
        const path = join(dir, name);
        const off = !known?.dirs.has(name) || (!!sln && !this.dirInProject(sln, path));
        return { key: `dir:${path}`, name, icon: "folder", off, target: path, sum: path, note: off ? "fuori indice" : undefined, children: () => this.content(path, all, sln, keep) };
      }),
      ...files.filter((f) => !hidden.has(f)).sort(byName).map(file),
    ];
  }
}
