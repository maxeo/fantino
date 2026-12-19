// Controllo degli aggiornamenti (REQ-421 - REQ-423): in secondo piano, dopo che la finestra è utilizzabile, e quando lo
// chiede l'utente. Una versione nuova mostra solo l'icona nella riga in alto; nient'altro interrompe il lavoro.
import { closeWindow } from "../window";
import {
  type Info, type Release, armUpdate, checkUpdates, disarmUpdate, downloadUpdate, skipVersion, updateInfo, versionName,
} from "./api";
import "./updates.css";

/** Primo controllo dopo l'avvio, poi un giro ogni mezz'ora per «Ogni 24 ore» e «Ogni settimana». */
const FIRST = 3000;
const ROUND = 30 * 60 * 1000;

export interface State {
  info?: Info;
  /** Versione nuova trovata. */
  found?: Release;
  /** Byte arrivati e attesi del download in corso. */
  progress?: [number, number | null];
  /** Motivo dell'ultimo download non riuscito. */
  failure?: string;
}

export const state: State = {};
/** Versioni nascoste con «Più tardi» fino al prossimo avvio. */
const later = new Set<string>();
let download: Promise<boolean> | undefined;
/** Vero se il download in corso l'ha chiesto l'utente: l'icona resta visibile. */
let asked = false;
const listeners = new Set<() => void>();

/** `run` a ogni cambiamento dello stato; la funzione restituita smette. */
export function watch(run: () => void): () => void {
  listeners.add(run);
  return () => listeners.delete(run);
}
const changed = () => listeners.forEach((run) => run());

export async function refresh(): Promise<Info | undefined> {
  state.info = await updateInfo().catch(() => state.info);
  changed();
  return state.info;
}

/** Vero se Fantino installa da solo: solo per il programma di installazione di Windows (REQ-423). */
export const installs = () => state.info?.kind === "installer";

/** L'icona compare per la versione trovata, salvo «Più tardi»; con i download automatici quando il file è pronto. */
export function visible(): boolean {
  const r = state.found;
  if (!r || later.has(r.version)) return false;
  if (!installs() || state.info?.action === "notify" || asked) return true;
  return state.info?.ready === r.version || !!state.failure || !download;
}

/** Scarica il programma di installazione della versione trovata; falso se non riesce, e il motivo resta in `failure`. */
export function fetchFound(byUser: boolean): Promise<boolean> {
  const r = state.found;
  if (!r) return Promise.resolve(false);
  asked ||= byUser;
  download ??= (async () => {
    state.failure = undefined;
    state.progress = [0, null];
    changed();
    try {
      state.info = await downloadUpdate(r.version, (done, total) => { state.progress = [done, total]; changed(); });
      return true;
    } catch (e) {
      state.failure = String(e);
      return false;
    } finally {
      state.progress = undefined;
      download = undefined;
      changed();
    }
  })();
  return download;
}

function found(r: Release): void {
  if (state.found?.version !== r.version) state.failure = undefined;
  state.found = r;
  changed();
  // Con «Scarica e chiedi» e «Scarica e installa alla chiusura» il download parte subito, in secondo piano.
  if (installs() && state.info?.action !== "notify" && state.info?.ready !== r.version) void fetchFound(false);
}

async function automatic(startup: boolean): Promise<void> {
  const outcome = await checkUpdates(false, startup).catch(() => undefined);
  // Senza connessione non si dice nulla e si riprova al giro successivo (REQ-421).
  if (!outcome || outcome.kind === "notDue") return;
  await refresh();
  if (outcome.kind === "new") found(outcome.release);
}

/** «Cerca ora» e «Cerca aggiornamenti»: restituiscono l'esito da mostrare. Una versione saltata si propone lo stesso. */
export async function checkNow(): Promise<string> {
  try {
    const outcome = await checkUpdates(true);
    await refresh();
    if (outcome.kind !== "new") return "Fantino è aggiornato";
    later.delete(outcome.release.version);
    found(outcome.release);
    return `Fantino ${versionName(outcome.release.version)} disponibile`;
  } catch (e) {
    return `Impossibile controllare: ${e}`;
  }
}

/** «Più tardi»: l'icona sparisce fino al prossimo avvio; con «Scarica e installa alla chiusura» l'installazione resta. */
export function postpone(): void {
  if (state.found) later.add(state.found.version);
  changed();
}

/** «Salta questa versione»: non si propone più. */
export async function skip(): Promise<void> {
  const r = state.found;
  if (!r) return;
  state.found = undefined;
  await skipVersion(r.version).catch(() => {});
  await refresh();
}

/** «Installa e riavvia»: scarica se serve, controlla la firma, poi chiude Fantino passando dalle conferme della chiusura;
 * l'installazione parte quando Fantino esce. Se la chiusura si annulla non cambia nulla. */
export async function installNow(): Promise<void> {
  const r = state.found;
  if (!r || (state.info?.ready !== r.version && !(await fetchFound(true)))) return;
  try {
    await armUpdate(r.version);
  } catch (e) {
    state.failure = String(e);
    return changed();
  }
  closeWindow(() => void disarmUpdate().then(refresh));
}

/** Prepara lo stato e i controlli automatici. */
export function setupUpdates(): void {
  void refresh();
  // REQ-421: dopo che la finestra è utilizzabile, quando il programma non ha altro da fare. WebKitGTK può non avere
  // `requestIdleCallback`.
  const idle = window.requestIdleCallback ?? ((run: () => void) => setTimeout(run, 0));
  setTimeout(() => idle(() => void automatic(true)), FIRST);
  setInterval(() => void automatic(false), ROUND);
}
