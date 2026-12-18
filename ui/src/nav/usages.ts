import type { ResultsTable, Target } from "./results";

/** Esito della ricerca degli utilizzi dal motore (`Usages`). */
export interface Usages { name: string; targets: Target[]; certain: number; possible: number; complete: boolean }

export const SEARCHING = "Ricerca...";
export const STOPPED = "Ricerca fermata: risultati parziali";
/** La tabella si apre solo se la ricerca dura di più: una ricerca breve salta subito o mostra tutto insieme. */
const OPEN_AFTER = 100;

const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
/** Ordine di REQ-569, come nel motore: prima i certi, poi progetto .NET, percorso, riga e colonna. */
const order = (a: Target, b: Target) => Number(!a.certain) - Number(!b.certain) || compare(a.project, b.project)
  || compare(a.path, b.path) || a.line - b.line || a.column - b.column;

/** Unisce due elenchi già ordinati senza riordinare quello lungo. */
function merge(a: Target[], b: Target[]): Target[] {
  const out: Target[] = [];
  let i = 0, j = 0;
  while (i < a.length && j < b.length) out.push(order(a[i], b[j]) <= 0 ? a[i++] : b[j++]);
  for (; i < a.length; i++) out.push(a[i]);
  for (; j < b.length; j++) out.push(b[j]);
  return out;
}

/** Titolo della tabella (REQ-569). */
export function usagesTitle(name: string, rows: Target[]): string {
  const certain = rows.filter((t) => t.certain).length, possible = rows.length - certain;
  return `Utilizzi di ${name}: ${certain}` + (possible ? ` + ${possible} possibili` : "");
}

/**
 * Righe di una ricerca in corso (REQ-570): arrivano a pacchetti; il primo, anche vuoto, dice che la ricerca nei file
 * è cominciata. Dopo `OPEN_AFTER` la tabella si apre con «Ricerca...» e si aggiorna a ogni pacchetto.
 */
export class UsageRows {
  rows: Target[] = [];
  table?: ResultsTable;
  started = false;
  private timer = 0;

  constructor(readonly id: number, private name: string, private open: (title: string) => ResultsTable) {}

  add(targets: Target[]): void {
    if (!this.started) {
      this.started = true;
      this.timer = window.setTimeout(() => {
        this.table = this.open(usagesTitle(this.name, this.rows));
        this.table.set(usagesTitle(this.name, this.rows), this.rows, SEARCHING);
      }, OPEN_AFTER);
    }
    if (!targets.length) return;
    this.rows = merge(this.rows, [...targets].sort(order));
    this.table?.set(usagesTitle(this.name, this.rows), this.rows, SEARCHING);
  }

  /** Fine della ricerca, completa o fermata: le righe della risposta sostituiscono quelle arrivate. */
  finish(u: Usages): void {
    clearTimeout(this.timer);
    this.name = u.name;
    this.rows = u.targets;
    this.table?.set(usagesTitle(u.name, u.targets), u.targets, u.complete ? "" : STOPPED);
  }

  close(): void {
    clearTimeout(this.timer);
    this.table?.close();
  }
}
