// Blame di una scheda del file: si chiede dal menu dei numeri di riga e vale per quella scheda finché resta aperta
// (REQ-13, REQ-130 - REQ-136). Le risposte arrivate dopo un cambio di scheda, di progetto o di testo si scartano.
import { Compartment, type Text } from "@codemirror/state";
import { type EditorView, ViewPlugin } from "@codemirror/view";
import { type BlameState, blameFile, blameState } from "../api";
import { addFileExtension } from "../editor/editor";
import type { FileTab, Tab } from "../files/tab";
import { type MenuItem, addMenu } from "../menu/context";
import { type Info, OFF, blameColumn, blameField, makeInfo, setInfo } from "./column";
import { showCommit } from "./commit";
import { hideTip, showTip } from "./tip";

/** Pausa nella digitazione dopo cui si riprova un blame scartato perché il testo era cambiato. */
const RETRY = 1200;

interface TabBlame {
  on: boolean;
  /** Annotazioni lasciate quando la scheda non è più mostrata, e il testo a cui valgono. */
  info?: Info;
  doc?: Text;
  /** Momento del disco e di Git a cui valgono le annotazioni; -1 se non sono ancora arrivate. */
  gen: number;
  request: number;
  retry: number;
}

const tabs = new WeakMap<FileTab, TabBlame>();
const checks = new WeakMap<FileTab, number>();
const states = new WeakMap<FileTab, BlameState>();
const slot = new Compartment();
/** Editor del file mostrato, con il suo percorso; non c'è nel confronto. */
let mounted: { view: EditorView; path: string } | undefined;
let current: FileTab | undefined;
/** Cresce a ogni cambiamento su disco o in Git: salvataggio, commit, cambio di branch. */
let generation = 0;
let status: (text: string) => void = () => {};

const column = blameColumn({
  hover: (line, e) => (line === undefined ? hideTip() : showTip(line, e)),
  click: (commit) => {
    hideTip();
    if (current) void showCommit(current.root, commit);
  },
});

const shownTab = () => (current && mounted && mounted.path === current.path ? { t: current, view: mounted.view } : undefined);

addFileExtension((path) => [blameField, slot.of([]), ViewPlugin.define((view) => {
  mounted = { view, path };
  return {
    update(u) {
      const st = current && tabs.get(current);
      if (u.docChanged && st?.on && current && (st.retry || u.transactions.some((tr) => tr.isUserEvent("undo") || tr.isUserEvent("redo")))) {
        st.gen = -1;
        const t = current;
        clearTimeout(st.retry);
        st.retry = window.setTimeout(() => load(t, view, true), RETRY);
      }
    },
    destroy() {
      if (mounted?.view !== view) return;
      // La scheda lasciata ricorda le annotazioni del suo testo.
      const st = current && current.path === path ? tabs.get(current) : undefined;
      if (st) {
        st.request++;
        clearTimeout(st.retry);
        st.retry = 0;
        if (st.on) Object.assign(st, { info: view.state.field(blameField), doc: view.state.doc });
      }
      mounted = undefined;
      hideTip();
    },
  };
})]);

export function setupBlame(on: { status: (text: string) => void }): void {
  status = on.status;
}

/** Cambia la scheda mostrata: se aveva il blame la colonna torna, aggiornata se intanto qualcosa è cambiato. */
export function blameShown(t: Tab | undefined): void {
  hideTip();
  current = t?.kind === "file" ? t : undefined;
  const s = shownTab();
  if (!s) return;
  refreshState(s.t);
  const st = tabs.get(s.t);
  if (!st?.on || s.view.state.field(blameField).on) return;
  const kept = st.info && st.doc === s.view.state.doc;
  if (kept) s.view.dispatch({ effects: [slot.reconfigure(column), setInfo.of(st.info!)] });
  if (!kept || st.gen !== generation) load(s.t, s.view, !!kept);
}

/** Salvataggio, commit o cambio di branch: la colonna si aggiorna da sola (REQ-136). */
export function blameChanged(): void {
  generation++;
  const s = shownTab();
  if (!s) return;
  refreshState(s.t);
  if (tabs.get(s.t)?.on) load(s.t, s.view, true);
}

function refreshState(t: FileTab): void {
  const id = (checks.get(t) ?? 0) + 1;
  checks.set(t, id);
  blameState(t.root, t.path).then((s) => {
    if (checks.get(t) === id) states.set(t, s);
  }, () => { if (checks.get(t) === id) states.delete(t); });
}

/** Chiede il blame del testo attuale; `quiet`: le annotazioni presenti restano finché non arrivano le nuove. */
function load(t: FileTab, view: EditorView, quiet: boolean): void {
  const st = tabs.get(t);
  if (!st?.on || current !== t || mounted?.view !== view) return;
  clearTimeout(st.retry);
  st.retry = 0;
  const id = ++st.request;
  const doc = view.state.doc;
  const gen = generation;
  const now = view.state.field(blameField);
  if (!now.on || !quiet) view.dispatch({ effects: [slot.reconfigure(column), setInfo.of({ ...now, on: true, loading: !quiet || !now.lines.length })] });
  const relevant = () => {
    if (id !== st.request || !st.on || current !== t || mounted?.view !== view) return false;
    if (view.state.doc === doc) return true;
    st.gen = -1;
    st.retry = window.setTimeout(() => load(t, view, true), RETRY);
    return false;
  };
  blameFile(t.root, t.path, doc.toString(), t.format).then((b) => {
    if (!relevant()) return;
    st.gen = gen;
    view.dispatch({ effects: setInfo.of(makeInfo(b, doc)) });
  }, (e) => {
    if (!relevant()) return;
    // REQ-135: se il blame non riesce la colonna sparisce e la barra di stato dice il motivo.
    off(t);
    status(`Blame non riuscito: ${e}`);
  });
}

function on(t: FileTab, view: EditorView): void {
  tabs.set(t, { on: true, gen: -1, request: 0, retry: 0 });
  load(t, view, false);
}

function off(t: FileTab): void {
  const st = tabs.get(t);
  if (st) {
    clearTimeout(st.retry);
    Object.assign(st, { on: false, info: undefined, doc: undefined, retry: 0 });
    st.request++;
  }
  hideTip();
  const s = shownTab();
  if (s?.t === t) s.view.dispatch({ effects: [slot.reconfigure([]), setInfo.of(OFF)] });
}

// REQ-13, REQ-134: clic destro sui margini del file mostrato; nel confronto e nelle altre viste non compare.
addMenu((target) => {
  const s = shownTab();
  const g = target.closest(".cm-gutters");
  return s && g && s.view.dom.contains(g) ? [blameItem()!] : undefined;
});

/** Voce per mostrare o nascondere il blame del file aperto; assente se non c'è un file a cui applicarlo. */
export function blameItem(): MenuItem | undefined {
  const s = shownTab();
  if (!s) return undefined;
  const { t, view } = s;
  if (tabs.get(t)?.on) return { label: "Nascondi blame", run: () => off(t) };
  const state = states.get(t);
  const why = state === "untracked" ? " (file non in Git)" : state === "notRepo" || state === "missing" ? " (progetto non sotto Git)" : "";
  return { label: `Mostra blame${why}`, disabled: !!why, run: () => { if (current === t && shownTab()?.view === view) on(t, view); } };
}
