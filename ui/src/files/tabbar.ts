// Riga delle schede dei file: nomi, segni, scorrimento ed elenco di tutti i file aperti.
import { copyPath, filesExist, showInFolder, span } from "../api";
import { icon } from "../explorer/icons";
import { short } from "../history/api";
import type { MenuItem } from "../menu/context";
import { type Tab, fileName, readonlyReason, reason, textOf } from "./tab";

export interface TabEvents {
  activate: (t: Tab) => void;
  close: (t: Tab) => void;
}

/** Nome mostrato sulla scheda. */
export const label = (t: Tab) => (t.kind === "diff" ? `${fileName(t.path)} (${t.agent?.label ?? (t.commit ? short(t.commit.hash) : "modifiche")})` : fileName(t.path));

/** Per i nomi ripetuti, la parte finale della cartella che li distingue (almeno due livelli, se ci sono). */
function folders(tabs: Tab[]): Map<Tab, string> {
  const out = new Map<Tab, string>();
  const byName = new Map<string, Tab[]>();
  for (const t of tabs) byName.set(label(t), [...(byName.get(label(t)) ?? []), t]);
  for (const same of byName.values()) {
    if (same.length < 2) continue;
    const dirs = same.map((t) => t.path.split("/").slice(0, -1));
    for (let n = 1; ; n++) {
      const tails = dirs.map((d) => d.slice(-Math.max(n, 2)).join("/"));
      if (new Set(tails).size === tails.length || dirs.every((d) => d.length <= n)) {
        same.forEach((t, i) => out.set(t, tails[i]));
        break;
      }
    }
  }
  return out;
}

export class TabBar {
  private strip: HTMLElement;
  private more: HTMLButtonElement;
  private list: HTMLElement;
  /** Scheda di ogni elemento, per il menu del clic destro. */
  readonly tabOf = new WeakMap<Element, Tab>();
  private tabs: Tab[] = [];

  constructor(private host: HTMLElement, private on: TabEvents) {
    this.strip = document.createElement("div");
    this.strip.className = "strip";
    this.more = document.createElement("button");
    this.more.className = "more";
    this.more.title = "Tutti i file aperti";
    this.more.hidden = true;
    this.list = document.createElement("div");
    this.list.id = "tablist";
    this.list.popover = "auto";
    host.append(this.strip, this.more, this.list);
    this.strip.addEventListener("wheel", (e) => {
      this.strip.scrollLeft += e.deltaY || e.deltaX;
      e.preventDefault();
    }, { passive: false });
    this.more.onclick = () => this.showList();
    new ResizeObserver(() => this.fit()).observe(this.strip);
  }

  draw(tabs: Tab[], active: Tab | undefined, dirty: (t: Tab) => boolean): void {
    this.tabs = tabs;
    const dirs = folders(tabs);
    this.strip.replaceChildren(...tabs.map((t) => {
      const el = document.createElement("div");
      const file = textOf(t);
      const problem = file?.problem;
      el.className = `ftab${t === active ? " on" : ""}${problem?.kind === "deleted" ? " gone" : ""}`;
      el.title = (t.kind === "diff" && t.project ? `${t.project} - ${t.path}` : t.path) + (problem && dirty(t) ? `\n${reason(problem)}` : "");
      el.append(icon("file", t.path), span("name", label(t)));
      const dir = dirs.get(t);
      if (dir) el.append(span("dir", dir));
      if (file?.readonly) {
        const lock = span("lock", "");
        lock.title = readonlyReason(file);
        el.append(lock);
      }
      if (problem && dirty(t)) el.append(span("warn", "!"));
      const x = document.createElement("button");
      x.className = "x";
      x.textContent = "×";
      x.title = "Chiudi (Ctrl+W)";
      x.onclick = (e) => { e.stopPropagation(); this.on.close(t); };
      el.append(x);
      el.onclick = () => this.on.activate(t);
      el.onauxclick = (e) => { if (e.button === 1) this.on.close(t); };
      el.onmousedown = (e) => { if (e.button === 1) e.preventDefault(); };
      this.tabOf.set(el, t);
      return el;
    }));
    this.fit();
  }

  private fit(): void {
    this.more.hidden = this.strip.scrollWidth <= this.host.clientWidth + 1;
    this.strip.querySelector(".ftab.on")?.scrollIntoView({ inline: "nearest", block: "nearest" });
  }

  private showList(): void {
    this.list.replaceChildren(...this.tabs.map((t) => {
      const b = document.createElement("button");
      b.append(icon("file", t.path), span("name", label(t)), span("dir", t.path.slice(0, Math.max(t.path.lastIndexOf("/"), 0))));
      b.onclick = () => { this.list.hidePopover(); this.on.activate(t); };
      return b;
    }));
    this.list.showPopover();
    const r = this.more.getBoundingClientRect();
    this.list.style.top = `${r.bottom + 2}px`;
    this.list.style.left = `${Math.max(4, r.right - this.list.offsetWidth)}px`;
  }
}

export interface TabMenuEvents {
  /** Il progetto non esiste più su disco (REQ-30). */
  missing: boolean;
  alone: boolean;
  status: (text: string) => void;
  /** Voce «Mostra cronologia», se il file è del progetto attivo. */
  history?: MenuItem;
  close: () => void;
  others: () => void;
  all: () => void;
}

/** Menu del clic destro di una scheda. */
export function tabMenu(t: Tab, on: TabMenuEvents): MenuItem[] {
  const commit = t.kind === "diff" && !!t.commit;
  const gone = t.kind === "file" ? t.problem?.kind === "deleted" : t.change.kind === "deleted";
  return [
    { label: "Copia percorso", run: () => void copyPath(t.root, t.path).catch((e) => on.status(String(e))) },
    { label: "Mostra nella cartella", disabled: gone || on.missing, later: commit ? filesExist(t.root, [t.path]).then(([there]) => ({ disabled: !there || on.missing })) : undefined, run: () => void showInFolder(t.root, t.path).catch((e) => on.status(String(e))) },
    ...(on.history ? [on.history] : []),
    { label: "Chiudi", keys: "Ctrl+W", separator: true, run: on.close },
    { label: "Chiudi le altre", disabled: on.alone, run: on.others },
    { label: "Chiudi tutte", run: on.all },
  ];
}
