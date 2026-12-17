// Menu del branch (REQ-234, REQ-251, REQ-252, REQ-259): azioni, casella di ricerca, branch locali e remoti. L'elenco si
// legge a ogni apertura: il menu si apre subito, poi compaiono i nomi e infine i numeri.
import { span } from "../api";
import { type MenuItem, hidePanel, openPanel } from "../menu/context";
import { syncTitle } from "../projects/tabs";
import { type Branches, type Target, gitBranches } from "./api";

export interface BranchMenuEvents {
  root: () => string | undefined;
  actions: () => MenuItem[];
  /** Perché non si può cambiare branch adesso. */
  blocked: () => string | undefined;
  go: (to: Target) => void;
}

/** Parti di `text` uguali alle parole cercate, evidenziate. */
function marked(text: string, words: string[]): HTMLElement {
  const name = span("name", "");
  const lower = text.toLowerCase();
  const hit = new Uint8Array(text.length);
  for (const w of words) for (let i = lower.indexOf(w); i >= 0; i = lower.indexOf(w, i + 1)) hit.fill(1, i, i + w.length);
  for (let from = 0, i = 1; i <= text.length; i++) {
    if (i < text.length && hit[i] === hit[from]) continue;
    const part = text.slice(from, i);
    if (hit[from]) {
      const mark = document.createElement("mark");
      mark.textContent = part;
      name.append(mark);
    } else name.append(part);
    from = i;
  }
  return name;
}

export class BranchMenu {
  private panel = document.createElement("div");
  private find = document.createElement("input");
  private actions = document.createElement("div");
  private body = document.createElement("div");
  private list?: Branches;
  private error = "";
  private request = 0;
  /** Voce scelta con le frecce. */
  private chosen?: HTMLButtonElement;

  constructor(private on: BranchMenuEvents) {
    this.panel.id = "branches";
    this.panel.popover = "manual";
    this.find.className = "find";
    this.find.placeholder = "Cerca branch";
    this.find.spellcheck = false;
    this.find.oninput = () => this.draw();
    this.find.onkeydown = (e) => {
      if (e.key === "ArrowDown") this.step(1);
      else if (e.key === "ArrowUp") this.step(-1);
      else if (e.key === "Enter") this.chosen?.click();
      else return;
      e.preventDefault();
    };
    this.panel.append(this.find, this.actions, this.body);
    document.body.append(this.panel);
  }

  /** Clic sul branch della scheda attiva: il menu si apre sotto, un altro clic lo chiude. */
  async toggle(at: HTMLElement): Promise<void> {
    if (this.panel.matches(":popover-open")) return hidePanel();
    const root = this.on.root();
    if (!root) return;
    this.find.value = "";
    this.list = undefined;
    this.error = "";
    this.actions.replaceChildren(...this.on.actions().map((a) => {
      const b = document.createElement("button");
      b.disabled = !!a.disabled;
      b.title = a.title ?? "";
      b.append(span("name", a.label), span("keys", a.keys ?? ""));
      b.onclick = () => { hidePanel(); a.run(); };
      return b;
    }));
    this.draw();
    const r = at.getBoundingClientRect();
    this.panel.style.left = `${Math.max(8, Math.min(r.left, innerWidth - 380))}px`;
    openPanel(this.panel, at, () => this.request++);
    this.find.focus();
    const request = ++this.request;
    let full = false;
    const read = async (sync: boolean) => {
      const list = await gitBranches(root, sync).catch((e) => {
        if (request === this.request) this.error = e?.message ?? String(e);
        return undefined;
      });
      if (request !== this.request || this.on.root() !== root || full || !this.panel.matches(":popover-open")) return;
      if (!list && this.list) return;
      full = sync && !!list;
      this.list = list;
      this.draw(this.chosen);
    };
    await Promise.all([read(false), read(true)]);
  }

  /** `chosen`: voce da lasciare scelta ridisegnando lo stesso elenco. */
  private draw(chosen?: HTMLButtonElement): void {
    const words = this.find.value.toLowerCase().split(/\s+/).filter(Boolean);
    this.actions.hidden = !!words.length;
    const { current, locals, remotes } = this.list ?? { current: "", locals: [], remotes: [] };
    const has = (name: string) => words.every((w) => name.toLowerCase().includes(w));
    const why = this.on.blocked();
    const row = (name: string, to: Target, on = false) => {
      const b = document.createElement("button");
      b.className = on ? "branch current" : "branch";
      b.dataset.name = name;
      b.dataset.kind = to.kind;
      b.disabled = !!why && !on;
      b.title = (!on && why) || name;
      b.append(span("tick", on ? "✓" : ""), marked(name, words));
      b.onclick = () => {
        hidePanel();
        if (!on) this.on.go(to);
      };
      return b;
    };
    const here = locals.filter((l) => has(l.name)).map((l) => {
      const b = row(l.name, { kind: "local", name: l.name }, l.name === current);
      if (l.upstream && (l.ahead || l.behind)) {
        const n = span("sync", [l.ahead ? `↑${l.ahead}` : "", l.behind ? `↓${l.behind}` : ""].filter(Boolean).join(" "));
        n.title = syncTitle(l);
        b.append(n);
      }
      return b;
    });
    const there = remotes.filter(has).map((name) => row(name, { kind: "remote", name }));
    this.body.replaceChildren(
      ...(here.length ? [span("section", "Locali"), ...here] : []),
      ...(there.length ? [span("section", "Remoti"), ...there] : []),
      ...(!this.list ? [span("empty", this.error || "Lettura dei branch...")] : words.length && !here.length && !there.length ? [span("empty", "Nessun branch trovato")] : []),
    );
    this.chosen = undefined;
    const same = chosen && (chosen.isConnected ? chosen : [...this.body.querySelectorAll<HTMLButtonElement>(".branch")].find((b) => b.dataset.name === chosen.dataset.name && b.dataset.kind === chosen.dataset.kind));
    if (chosen) {
      if (same) this.choose(same);
      return;
    }
    // Senza testo nessuna voce è già scelta: un Invio non deve avviare niente.
    if (words.length) this.step(1);
  }

  private step(by: number): void {
    const all = [...this.panel.querySelectorAll<HTMLButtonElement>(this.actions.hidden ? ".branch:enabled" : "button:enabled")];
    if (!all.length) return;
    const at = this.chosen ? all.indexOf(this.chosen) : -1;
    const next = all[at < 0 ? (by > 0 ? 0 : all.length - 1) : Math.max(0, Math.min(at + by, all.length - 1))];
    this.choose(next);
    next.scrollIntoView({ block: "nearest" });
  }

  private choose(b: HTMLButtonElement): void {
    this.chosen?.classList.remove("sel");
    b.classList.add("sel");
    this.chosen = b;
  }
}
