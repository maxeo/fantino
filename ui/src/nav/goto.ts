import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Facet, StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";
import { el } from "../api";
import { addFileExtension } from "../editor/editor";
import type { Files } from "../files/session";
import { setTextLeadingItems } from "../menu/clipboard";
import type { MenuItem } from "../menu/context";
import { nameAt, type Kind } from "./names";
import { showResults, type Target } from "./results";
import "./nav.css";

type Lookup =
  | { type: "found"; name: string; certain: boolean; reason: string | null; targets: Target[] }
  | { type: "declaration"; name: string }
  | { type: "none"; message: string };

const NOT_CODE = "La navigazione vale solo per il codice C# e Razor";
const WAITING = "Aggiornamento dell'indice...";
/** File C# e Razor (REQ-510): solo in questi c'è navigazione. */
const navigable = (path: string) => /\.(cs|razor|cshtml)$/i.test(path);
const kindOf = (path: string): Kind => (/\.razor$/i.test(path) ? "razor" : /\.cshtml$/i.test(path) ? "cshtml" : "cs");
const source = Facet.define<string, string>({ combine: (paths) => paths[0] ?? "" });
/** Nome sotto `pos` con le regole del file: nei file Razor anche tag e attributi dei componenti. */
const nameIn = (view: EditorView, pos: number) => nameAt(view.state.doc, pos, true, kindOf(view.state.facet(source)));
const underline = StateEffect.define<{ from: number; to: number } | undefined>();
const link = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, tr) {
    for (const e of tr.effects) if (e.is(underline)) {
      return e.value ? Decoration.set([Decoration.mark({ class: "cm-nav-link" }).range(e.value.from, e.value.to)]) : Decoration.none;
    }
    return tr.docChanged ? Decoration.none : marks;
  },
  provide: (field) => EditorView.decorations.from(field),
});

export function navigationExtension(path: string): Extension {
  return navigable(path) ? [source.of(path), link] : [];
}

function viewAt(target: EventTarget | null): EditorView | undefined {
  const editor = target instanceof Element && target.closest<HTMLElement>(".cm-editor");
  return editor ? EditorView.findFromDOM(editor) ?? undefined : undefined;
}

function mouseName(view: EditorView, e: MouseEvent) {
  if (!(e.target instanceof Element) || !e.target.closest(".cm-line")) return;
  const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
  if (pos == null) return;
  const name = nameIn(view, pos);
  if (!name) return;
  const left = view.coordsAtPos(name.from, 1), right = view.coordsAtPos(name.to, -1);
  if (left && right && e.clientX >= left.left && e.clientX <= right.right) return name;
}

interface IndexNotice { root: string; progress: [number, number] | null; message: string | null }

export async function setupNavigation(files: Files, status: (text: string) => void, closeSearch: () => void) {
  let root: string | undefined;
  let serial = 0;
  let pending = false;
  let timer = 0;
  let hovered: { view: EditorView; from: number; to: number } | undefined;
  let mouse: MouseEvent | undefined;
  const notices = new Map<string, IndexNotice>();
  let said: string | undefined;
  let saying = 0;
  const progress = el("nav-index");

  /** A destra l'avanzamento finché dura; «Indice ricostruito» e simili una volta, per qualche secondo (REQ-528, REQ-533). */
  function paint() {
    const notice = root ? notices.get(root) : undefined;
    if (notice?.message) {
      said = notice.message;
      notice.message = null;
      clearTimeout(saying);
      saying = window.setTimeout(() => { said = undefined; paint(); }, 5000);
    }
    const count = notice?.progress;
    progress.hidden = !count && !said;
    progress.textContent = count ? `Indicizzazione... ${count[0]} di ${count[1]} file` : said ?? "";
  }

  function done() {
    pending = false;
    clearTimeout(timer);
    if (el("status").textContent === WAITING) status("");
  }

  function cancel() {
    if (!pending) return;
    done();
    void invoke("nav_cancel", { id: ++serial });
  }

  function hover(e: MouseEvent | undefined, ctrl = e?.ctrlKey) {
    const view = ctrl && e ? viewAt(e.target) : undefined;
    const name = view && e && view.state.facet(source) && mouseName(view, e);
    if (hovered && hovered.view === view && name && hovered.from === name.from && hovered.to === name.to
        && hovered.view.state.field(link, false)?.size) return;
    if (hovered?.view.state.field(link, false)?.size) hovered.view.dispatch({ effects: underline.of(undefined) });
    hovered = undefined;
    if (view && name) {
      view.dispatch({ effects: underline.of(name) });
      hovered = { view, ...name };
    }
  }

  async function go(view: EditorView | undefined, pos?: number) {
    cancel();
    const path = view?.state.facet(source);
    if (!root || !view || !path) {
      const tab = files.active;
      status(tab?.kind === "file" && navigable(tab.path) && tab.binary && !view?.dom.closest("#search")
        ? "File non leggibile per la navigazione" : NOT_CODE);
      return;
    }
    const doc = view.state.doc;
    const active = files.active;
    const preview = view.dom.closest<HTMLElement>("#search");
    if (!preview && active?.kind === "file" && active.note) {
      return status(active.note === "file molto grande" ? "File troppo grande per la navigazione" : "File non leggibile per la navigazione");
    }
    const at = pos ?? view.state.selection.main.head;
    const name = nameIn(view, at);
    if (!name) return status(NOT_CODE);
    const row = doc.lineAt(name.from);
    const id = ++serial;
    const fromRoot = root;
    // Il testo delle schede vale anche per l'anteprima, che lo mostra: non si sostituisce mai con il suo (REQ-515).
    const unsaved = Object.fromEntries([...files.tabTexts()].filter(([p]) => navigable(p)));
    if (!preview) unsaved[path] = doc.toString();
    pending = true;
    if (notices.get(root)?.progress) status(WAITING);
    else timer = window.setTimeout(() => status(WAITING), 90);
    try {
      const result = await invoke<Lookup | null>("nav_declaration", {
        id, root, at: { path, line: row.number, column: name.from - row.from + 1 }, unsaved,
      });
      if (id !== serial) return;
      done();
      // L'anteprima della ricerca si ridisegna con lo stesso testo: conta il contenuto, non l'oggetto.
      if (root !== fromRoot || !result || !view.dom.isConnected || !view.state.doc.eq(doc) || view.state.facet(source) !== path) return;
      if (result.type === "none") return status(result.message);
      if (result.type === "declaration") return status("Il cursore è già sulla dichiarazione di " + result.name);
      const jump = async (target: Target) => {
        try {
          files.visited.record(path, view, at);
          if (preview) closeSearch();
          await files.open(target.path, target, undefined, undefined, true);
          if (id !== serial || files.active?.kind !== "file" || files.active.path !== target.path || !files.view) return;
          files.visited.record(target.path, files.view);
          if (!target.certain) status("Risultato possibile: " + (target.reason ?? result.reason ?? "più dichiarazioni compatibili"));
        } catch (e) {
          if (id === serial) status(String(e));
        }
      };
      if (result.targets.length === 1) await jump(result.targets[0]);
      else if (result.targets.length) {
        const anchor = view.coordsAtPos(name.from, 1) ?? view.contentDOM.getBoundingClientRect();
        showResults(preview ?? document.body, anchor, result.name, result.targets, (target) => void jump(target));
      }
    } catch (e) {
      if (id === serial) { done(); status(String(e)); }
    }
  }

  const move = (direction: -1 | 1) => {
    cancel();
    if (!files.visited.canMove(direction)) return;
    const tab = files.active;
    if (tab?.kind === "file" && files.view) files.visited.update(tab.path, files.view);
    void files.visited.move(direction, (p) => files.open(p.path, p, undefined, undefined, true)).catch((e) => status(String(e)));
  };

  addFileExtension(navigationExtension);
  setTextLeadingItems((view, e) => {
    if (!root || !view.state.facet(source)) return [];
    const at = view.posAtCoords({ x: e.clientX, y: e.clientY });
    const name = mouseName(view, e);
    if (at != null && view.state.selection.ranges.every((r) => r.empty)) view.dispatch({ selection: { anchor: name?.from ?? at } });
    return [{ label: "Vai alla dichiarazione", keys: "Ctrl+B", disabled: !name, run: () => void go(view, name?.from) }];
  });

  document.addEventListener("pointermove", (e) => { mouse = e; hover(e); });
  document.addEventListener("pointerleave", () => { mouse = undefined; hover(undefined); });
  window.addEventListener("blur", () => { mouse = undefined; hover(undefined); cancel(); });
  window.addEventListener("keyup", (e) => { if (e.key === "Control") hover(undefined); });
  window.addEventListener("keydown", (e) => {
    if (e.key === "Control") hover(mouse, true);
    if (e.key === "Escape" && pending) {
      cancel();
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (!e.ctrlKey || e.shiftKey || e.metaKey || document.body.inert) return;
    if (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight") && !document.querySelector("dialog[open]")) {
      move(e.key === "ArrowLeft" ? -1 : 1);
    } else if (!e.altKey && e.code === "KeyB") {
      const view = viewAt(e.target);
      if (!view && document.querySelector("dialog[open], :popover-open")) return;
      void go(view);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }, true);
  window.addEventListener("auxclick", (e) => {
    if (e.button === 3 || e.button === 4) e.preventDefault();
  }, true);

  window.addEventListener("pointerdown", (e) => {
    cancel();
    if (!root || document.body.inert) return;
    if ((e.button === 3 || e.button === 4) && !document.querySelector("dialog[open]")) {
      move(e.button === 3 ? -1 : 1);
    } else if (e.button === 0 && e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey) {
      const view = viewAt(e.target);
      if (!view?.state.facet(source)) return;
      const name = mouseName(view, e);
      if (!name) return;
      hover(undefined);
      void go(view, name.from);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }, true);

  await listen<IndexNotice>("nav-index", ({ payload }) => {
    // L'indice può cominciare mentre si montano le schede del nuovo progetto.
    notices.set(payload.root, payload);
    if (root === payload.root) paint();
  });

  return {
    enter(next: string | undefined) {
      cancel();
      serial++;
      hover(undefined);
      if (root && root !== next) {
        notices.delete(root);
        said = undefined;
      }
      root = next;
      paint();
    },
    menu(): MenuItem[] {
      const view = files.view;
      const enabled = !!(root && view?.state.facet(source) && nameIn(view, view.state.selection.main.head));
      return [
        { label: "Dichiarazione o utilizzi", keys: "Ctrl+B", disabled: !enabled, run: () => void go(view) },
        { label: "Indietro", keys: "Ctrl+Alt+←", separator: true, disabled: !files.visited.canMove(-1), run: () => move(-1) },
        { label: "Avanti", keys: "Ctrl+Alt+→", disabled: !files.visited.canMove(1), run: () => move(1) },
      ];
    },
  };
}
