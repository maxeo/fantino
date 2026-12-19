import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Facet, StateEffect, StateField, type Extension, type Text } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";
import { el } from "../api";
import { addFileExtension } from "../editor/editor";
import type { Files } from "../files/session";
import { setTextLeadingItems } from "../menu/clipboard";
import type { MenuItem } from "../menu/context";
import { nameAt, type Kind } from "./names";
import { showResults, type Lookup, type Target } from "./results";
import { hierarchyTitle, RowSet, usagesOutcome } from "./rows";
import { UsageRows, type Usages } from "./usages";
import "./nav.css";

type Answer = { Ok: Usages } | { Err: Lookup };
type Position = { path: string; line: number; column: number };
/** Comando partito da un nome: editor, file, testo e posizione al momento del comando. */
interface Start {
  view: EditorView;
  path: string;
  doc: Text;
  preview: HTMLElement | null;
  at: number;
  name: { from: number; to: number };
  root: string;
  unsaved: Record<string, string>;
}

const CANCELLED = "Richiesta annullata";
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
  /** Ricerca degli utilizzi in corso o con la tabella aperta (REQ-570). */
  let usages: UsageRows | undefined;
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

  /** Esc, un clic, un altro comando: annulla l'attesa e ferma la ricerca degli utilizzi, che tiene la tabella aperta. */
  function cancel() {
    if (usages && !usages.table) {
      usages.close();
      usages = undefined;
    }
    if (!pending) return;
    done();
    void invoke("nav_cancel", { id: ++serial });
  }

  /** Ferma la richiesta `id` se è ancora quella in attesa, per esempio la ricerca la cui tabella si chiude. */
  function stop(id: number) {
    if (!pending || serial !== id) return;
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

  /** Controlli comuni ai comandi su un nome (REQ-513, REQ-514, REQ-535) e testo delle schede (REQ-515). */
  function begin(view: EditorView | undefined, pos?: number): Start | undefined {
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
      status(active.note === "file molto grande" ? "File troppo grande per la navigazione" : "File non leggibile per la navigazione");
      return;
    }
    const at = pos ?? view.state.selection.main.head;
    const name = nameIn(view, at);
    if (!name) return void status(NOT_CODE);
    // Il testo delle schede vale anche per l'anteprima, che lo mostra: non si sostituisce mai con il suo (REQ-515).
    const unsaved = Object.fromEntries([...files.tabTexts()].filter(([p]) => navigable(p)));
    if (!preview) unsaved[path] = doc.toString();
    return { view, path, doc, preview, at, name, root, unsaved };
  }

  /** Nuova richiesta numerata; «Aggiornamento dell'indice...» se l'indice non è pronto (REQ-531). */
  function request(): number {
    const id = ++serial;
    pending = true;
    if (root && notices.get(root)?.progress) status(WAITING);
    else timer = window.setTimeout(() => status(WAITING), 90);
    return id;
  }

  const position = (s: Start): Position => {
    const row = s.doc.lineAt(s.name.from);
    return { path: s.path, line: row.number, column: s.name.from - row.from + 1 };
  };
  // L'anteprima della ricerca si ridisegna con lo stesso testo: conta il contenuto, non l'oggetto.
  const same = (s: Start) => root === s.root && s.view.dom.isConnected && s.view.state.doc.eq(s.doc) && s.view.state.facet(source) === s.path;
  const table = (s: Start, title: string, rows: Target[] | RowSet, pick: (target: Target) => void, closed?: () => void) =>
    showResults(s.preview ?? document.body, s.view.coordsAtPos(s.name.from, 1) ?? s.view.contentDOM.getBoundingClientRect(), title,
      rows instanceof RowSet ? rows : RowSet.of(rows), pick, closed);

  /**
   * Salto con le posizioni visitate di partenza e di arrivo (REQ-516, REQ-574). Il salto resta una richiesta in attesa
   * finché la scheda di arrivo non è attiva: un altro comando, Esc o un clic nel testo durante la lettura del file lo
   * annullano, e il file letto non apre più la sua scheda (REQ-531).
   */
  async function jump(s: Start, target: Target, note?: string) {
    // Una ricerca degli utilizzi ancora in corso si ferma. Il salto ha un numero suo: la tabella che si chiude ferma
    // solo la sua ricerca, non il salto.
    stop(serial);
    const id = ++serial;
    const valid = () => id === serial;
    pending = true;
    // La partenza si prende subito, ma si ricorda, e l'anteprima della ricerca si chiude, solo a salto avvenuto: un
    // salto annullato non tocca le posizioni «Avanti» né la ricerca (REQ-575).
    const from = files.visited.place(s.path, s.view, s.at);
    try {
      await files.open(target.path, target, undefined, undefined, true, valid);
      if (!valid() || files.active?.kind !== "file" || files.active.path !== target.path || !files.view) return;
      if (s.preview) {
        closeSearch();
        files.view.focus();
      }
      files.visited.add(from);
      files.visited.record(target.path, files.view);
      if (note) status(note);
    } catch (e) {
      if (valid()) status(String(e));
    } finally {
      if (valid()) pending = false;
    }
  }

  /** Ctrl+clic e Ctrl+B: dichiarazione, o utilizzi se il nome è già una dichiarazione (REQ-511, REQ-560). */
  async function go(view: EditorView | undefined, pos?: number) {
    const s = begin(view, pos);
    if (!s) return;
    const id = request();
    try {
      const result = await invoke<Lookup | null>("nav_declaration", { id, root: s.root, at: position(s), unsaved: s.unsaved });
      if (id !== serial) return;
      done();
      if (!result || !same(s)) return;
      if (result.type === "none") return status(result.message);
      if (result.type === "declaration") return void find(s, position(s), result.name);
      const note = (t: Target) => t.certain ? undefined : "Risultato possibile: " + (t.reason ?? result.reason ?? "più dichiarazioni compatibili");
      if (result.targets.length === 1) await jump(s, result.targets[0], note(result.targets[0]));
      else if (result.targets.length) table(s, `Dichiarazioni di ${result.name}`, result.targets, (t) => void jump(s, t, note(t)));
    } catch (e) {
      if (id === serial) { done(); status(String(e)); }
    }
  }

  /**
   * Ctrl+U (`down` falso) e Ctrl+Alt+B (REQ-571 - REQ-573): un solo risultato salta, più risultati aprono la tabella,
   * con i possibili nel gruppo «Possibili». Una risposta annullata, superata o sul testo di prima non fa nulla.
   */
  async function hierarchy(view: EditorView | undefined, down: boolean, pos?: number) {
    const s = begin(view, pos);
    if (!s) return;
    const id = request();
    try {
      const result = await invoke<Lookup | null>("nav_hierarchy", { id, root: s.root, at: position(s), unsaved: s.unsaved, down });
      if (id !== serial) return;
      done();
      if (!result || !same(s)) return;
      if (result.type === "none") return void (result.message !== CANCELLED && status(result.message));
      if (result.type !== "found" || !result.targets.length) return;
      const note = (t: Target) => t.certain ? undefined : "Risultato possibile: " + (t.reason ?? result.reason ?? "più tipi compatibili");
      if (result.targets.length === 1) await jump(s, result.targets[0], note(result.targets[0]));
      else table(s, hierarchyTitle(result.name, down, result.targets[0].kind), result.targets, (t) => void jump(s, t, note(t)));
    } catch (e) {
      if (id === serial) { done(); status(String(e)); }
    }
  }

  /** Alt+F7 e Ctrl+Alt+F7 (REQ-567). */
  function findAt(view: EditorView | undefined, pos?: number) {
    const s = begin(view, pos);
    if (!s) return;
    const text = s.view.state.sliceDoc(s.name.from, s.name.to);
    void find(s, position(s), text.startsWith("@") ? text.slice(1) : text);
  }

  /**
   * Utilizzi del simbolo in `at` (REQ-567 - REQ-570): le righe arrivano man mano, Esc ferma la ricerca e la tabella
   * resta con quelle trovate. Da un uso non certo si sceglie prima la dichiarazione. Se il file di partenza cambia
   * durante la ricerca, anche ricaricato dal disco, pacchetti e risposta valgono per il testo di prima: non saltano, non
   * aprono tabelle e chiudono quella aperta.
   */
  async function find(s: Start, at: Position, name: string) {
    const id = request();
    const rows: UsageRows = new UsageRows(id, name, (title, set) => !same(s) ? undefined : table(s, title, set, (t) => void jump(s, t), () => {
      if (usages !== rows) return;
      usages = undefined;
      // Chiusa con un clic fuori o con un salto: si ferma la ricerca, non il salto che intanto è partito.
      stop(id);
    }), () => !same(s));
    usages?.close();
    usages = rows;
    const finished = () => {
      rows.close();
      if (usages === rows) usages = undefined;
    };
    try {
      const answer = await invoke<Answer | null>("nav_usages", { id, root: s.root, at, unsaved: s.unsaved });
      if (usages !== rows) return;
      // Una risposta che non è più quella attuale, per esempio arrivata dopo Esc o dopo una modifica del testo, non
      // scrive nella barra di stato.
      if (id === serial) done();
      const changed = !same(s);
      const current = id === serial && !changed;
      if (!answer || root !== s.root || ("Err" in answer && !current)) return finished();
      if ("Err" in answer) {
        finished();
        const l = answer.Err;
        if (l.type === "none" && l.message !== CANCELLED) status(l.message);
        if (l.type === "found") {
          table(s, `Dichiarazioni di ${l.name}`, l.targets, (t) => void find(s, { path: t.path, line: t.line, column: t.column }, l.name));
        }
        return;
      }
      const u = answer.Ok;
      const outcome = usagesOutcome(u, current, !!rows.table, changed);
      // Con il file cambiato la risposta si scarta senza toccare le righe: la tabella si chiude.
      if (outcome !== "close") rows.finish(u);
      if (outcome === "fill") return;
      if (outcome !== "table") finished();
      if (outcome === "jump") await jump(s, u.targets[0]);
      else if (outcome === "none") status(`Nessun utilizzo di ${u.name} nel progetto`);
      else if (outcome === "table") {
        rows.table = table(s, rows.title, rows.rows, (t) => void jump(s, t), () => {
          if (usages === rows) usages = undefined;
        });
      }
    } catch (e) {
      if (usages !== rows) return;
      finished();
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
    return [
      { label: "Vai alla dichiarazione", keys: "Ctrl+B", disabled: !name, run: () => void go(view, name?.from) },
      { label: "Trova utilizzi", keys: "Alt+F7", disabled: !name, run: () => findAt(view, name?.from) },
      { label: "Classe madre", keys: "Ctrl+U", disabled: !name, run: () => void hierarchy(view, false, name?.from) },
      { label: "Classi derivate", keys: "Ctrl+Alt+B", disabled: !name, run: () => void hierarchy(view, true, name?.from) },
    ];
  });

  document.addEventListener("pointermove", (e) => { mouse = e; hover(e); });
  document.addEventListener("pointerleave", () => { mouse = undefined; hover(undefined); });
  // Uscire dalla finestra toglie la sottolineatura ma non annulla l'attesa, che annullano solo Esc, un clic nel testo o un
  // altro comando (REQ-531): con alcuni ambienti la finestra perde il fuoco durante il clic stesso, e un Ctrl+clic con un
  // solo risultato non saltava più, senza messaggi.
  window.addEventListener("blur", () => { mouse = undefined; hover(undefined); });
  window.addEventListener("keyup", (e) => { if (e.key === "Control") hover(undefined); });
  window.addEventListener("keydown", (e) => {
    if (e.key === "Control") hover(mouse, true);
    if (e.key === "Escape" && pending) {
      cancel();
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if ((e.key === "F7" || e.code === "F7") && e.altKey && !e.shiftKey && !e.metaKey && !document.body.inert) {
      // Alt+F7 e Ctrl+Alt+F7 aprono la stessa tabella (scelta 8 dell'SRS). Su X11 Ctrl+Alt+F7 arriva come cambio di
      // console, con un `key` diverso da "F7": il tasto si riconosce anche dalla sua posizione.
      const view = viewAt(e.target);
      if (!view && document.querySelector("dialog[open], :popover-open")) return;
      findAt(view);
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (!e.ctrlKey || e.shiftKey || e.metaKey || document.body.inert) return;
    if (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight") && !document.querySelector("dialog[open]")) {
      move(e.key === "ArrowLeft" ? -1 : 1);
    } else if (e.code === "KeyB" || (!e.altKey && e.code === "KeyU")) {
      // Ctrl+B, Ctrl+U e Ctrl+Alt+B, riconosciuti dalla posizione del tasto: su X11 Ctrl+Alt+<tasto> può arrivare con un
      // `key` diverso. Ctrl+U non annulla la selezione di CodeMirror, nemmeno fuori dal codice C# (REQ-513).
      const view = viewAt(e.target);
      if (!view && document.querySelector("dialog[open], :popover-open")) return;
      if (e.code === "KeyU") void hierarchy(view, false);
      else if (e.altKey) void hierarchy(view, true);
      else void go(view);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }, true);
  window.addEventListener("auxclick", (e) => {
    if (e.button === 3 || e.button === 4) e.preventDefault();
  }, true);

  /**
   * Pressione del mouse: un clic nel testo annulla l'attesa (REQ-531), i tasti laterali vanno indietro e avanti, Ctrl+clic
   * su un nome naviga (REQ-511). Si gestisce alla pressione, prima che CodeMirror sposti la selezione e ridisegni le
   * decorazioni. Vero se la pressione è gestita qui.
   */
  const press = (e: MouseEvent): boolean => {
    // Scorrere o filtrare la tabella non ferma la ricerca degli utilizzi; un clic fuori dalla tabella la chiude, e con
    // lei la ricerca.
    if (viewAt(e.target)) cancel();
    if (!root || document.body.inert) return false;
    if ((e.button === 3 || e.button === 4) && !document.querySelector("dialog[open]")) {
      move(e.button === 3 ? -1 : 1);
    } else if (e.button === 0 && e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey) {
      const view = viewAt(e.target);
      if (!view?.state.facet(source)) return false;
      const name = mouseName(view, e);
      if (!name) return false;
      hover(undefined);
      void go(view, name.from);
    } else return false;
    e.preventDefault();
    e.stopPropagation();
    return true;
  };
  // Di solito la pressione arriva come `pointerdown`, e allora il `mousedown` non arriva o non serve più. Con WebKitGTK
  // può arrivare solo il `mousedown`: senza gestirlo, CodeMirror spostava la selezione, la sottolineatura spariva e il
  // Ctrl+clic non navigava. Una pressione si gestisce una volta sola: il `mousedown` che arriva nello stesso compito di
  // un `pointerdown` gestito è la stessa pressione.
  let pressed = false;
  window.addEventListener("pointerdown", (e) => {
    pressed = press(e);
    if (pressed) setTimeout(() => { pressed = false; });
  }, true);
  window.addEventListener("mousedown", (e) => {
    if (!pressed) return void press(e);
    pressed = false;
    e.preventDefault();
    e.stopPropagation();
  }, true);

  // Righe degli utilizzi a pacchetti; il primo dice che la ricerca nei file è cominciata e l'attesa dell'indice è finita.
  await listen<{ id: number; targets: Target[] }>("nav-usages", ({ payload }) => {
    if (usages?.id !== payload.id) return;
    if (usages.changed()) {
      // Il file di partenza è cambiato: si ferma la ricerca e si chiude la tabella, che Esc invece lascia.
      const rows = usages;
      usages = undefined;
      rows.close();
      cancel();
      return;
    }
    if (!usages.started) {
      clearTimeout(timer);
      if (el("status").textContent === WAITING) status("");
    }
    usages.add(payload.targets);
  });

  await listen<IndexNotice>("nav-index", ({ payload }) => {
    // L'indice può cominciare mentre si montano le schede del nuovo progetto.
    notices.set(payload.root, payload);
    if (root === payload.root) paint();
  });

  return {
    enter(next: string | undefined) {
      cancel();
      usages?.close();
      usages = undefined;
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
        { label: "Trova utilizzi", keys: "Alt+F7", disabled: !enabled, run: () => findAt(view) },
        { label: "Classe madre", keys: "Ctrl+U", disabled: !enabled, run: () => void hierarchy(view, false) },
        { label: "Classi derivate", keys: "Ctrl+Alt+B", disabled: !enabled, run: () => void hierarchy(view, true) },
        { label: "Indietro", keys: "Ctrl+Alt+←", separator: true, disabled: !files.visited.canMove(-1), run: () => move(-1) },
        { label: "Avanti", keys: "Ctrl+Alt+→", disabled: !files.visited.canMove(1), run: () => move(1) },
      ];
    },
  };
}
