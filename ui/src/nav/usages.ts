import type { ResultsTable, Target } from "./results";
import { RowSet, usageOrder } from "./rows";

/** Esito della ricerca degli utilizzi dal motore (`Usages`). */
export interface Usages { name: string; targets: Target[]; certain: number; possible: number; complete: boolean }

export const SEARCHING = "Ricerca...";
export const STOPPED = "Ricerca fermata: risultati parziali";
/** La tabella si apre solo se la ricerca dura di più: una ricerca breve salta subito o mostra tutto insieme. */
const OPEN_AFTER = 100;

/** Titolo della tabella (REQ-569). */
export function usagesTitle(name: string, certain: number, possible: number): string {
  return `Utilizzi di ${name}: ${certain}` + (possible ? ` + ${possible} possibili` : "");
}

/**
 * Righe di una ricerca in corso (REQ-570): arrivano a pacchetti; il primo, anche vuoto, dice che la ricerca nei file
 * è cominciata. Dopo `OPEN_AFTER` la tabella si apre con «Ricerca...» e si aggiorna con le righe nuove.
 */
export class UsageRows {
  readonly rows = new RowSet(usageOrder);
  table?: ResultsTable;
  started = false;
  private certain = 0;
  private possible = 0;
  private timer = 0;
  readonly id: number;
  private name: string;
  private open: (title: string, rows: RowSet) => ResultsTable | undefined;
  /** Vero se il file di partenza è cambiato dall'avvio: righe e risposta valgono per il testo di prima. */
  readonly changed: () => boolean;

  /** `open` apre la tabella, o non la apre se la ricerca non vale più, per esempio con il testo cambiato. */
  constructor(id: number, name: string, open: (title: string, rows: RowSet) => ResultsTable | undefined, changed: () => boolean) {
    this.id = id;
    this.name = name;
    this.open = open;
    this.changed = changed;
  }

  get title(): string {
    return usagesTitle(this.name, this.certain, this.possible);
  }

  add(targets: Target[]): void {
    if (!this.started) {
      this.started = true;
      this.timer = window.setTimeout(() => {
        this.table = this.open(this.title, this.rows);
        this.table?.update(this.title, SEARCHING);
      }, OPEN_AFTER);
    }
    if (!targets.length) return;
    this.rows.add(targets);
    for (const t of targets) {
      if (t.certain) this.certain++;
      else this.possible++;
    }
    this.table?.update(this.title, SEARCHING);
  }

  /** Fine della ricerca, completa o fermata: le righe della risposta sostituiscono quelle arrivate. */
  finish(u: Usages): void {
    clearTimeout(this.timer);
    this.name = u.name;
    this.certain = u.certain;
    this.possible = u.possible;
    this.rows.replace(u.targets);
    this.table?.update(this.title, u.complete ? "" : STOPPED);
  }

  close(): void {
    clearTimeout(this.timer);
    this.table?.close();
  }
}
