// Righe della tabella dei risultati senza DOM, così la prova gira in Node (tools/e2e/navigation/rows.mjs).
import type { Target } from "./results";

/** Righe mostrate al massimo (REQ-566); il filtro vale anche per le altre. */
export const LIMIT = 500;

type Order = (a: Target, b: Target) => number;
const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
/** Ordine degli utilizzi di REQ-569, come nel motore: prima i certi, poi progetto .NET, percorso, riga e colonna. */
export const usageOrder: Order = (a, b) => Number(!a.certain) - Number(!b.certain) || compare(a.project, b.project)
  || compare(a.path, b.path) || a.line - b.line || a.column - b.column;
const same = (a: Target, b: Target) => a.path === b.path && a.line === b.line && a.column === b.column;
const baseName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

/**
 * Tutte le righe, quante passano il filtro e le prime `LIMIT` in ordine. Le righe nuove si filtrano e si inseriscono
 * una per una tra le prime, senza ricopiare le altre: il lavoro per pacchetto dipende solo dal pacchetto. Il filtro
 * si riapplica a tutte le righe solo quando cambia il suo testo.
 */
export class RowSet {
  /** Righe arrivate, nell'ordine di arrivo o già ordinate (`replace`). */
  private all: Target[] = [];
  private sorted = true;
  private needle = "";
  /** Le prime `LIMIT` righe che passano il filtro, in ordine. */
  top: Target[] = [];
  /** Righe che passano il filtro, comprese quelle oltre `LIMIT`. */
  matching = 0;
  /** Riga scelta con le frecce: resta la stessa (file, riga, colonna) quando arrivano altre righe (REQ-565). */
  chosen: Target | undefined;
  private order: Order | undefined;

  /** Senza `order` le righe sono già in ordine e restano nell'ordine di arrivo. */
  constructor(order?: Order) {
    this.order = order;
  }

  static of(rows: Target[], order?: Order): RowSet {
    const set = new RowSet(order);
    set.replace(rows);
    return set;
  }

  get size(): number {
    return this.all.length;
  }

  private passes(t: Target): boolean {
    return !this.needle || baseName(t.path).toLocaleLowerCase().includes(this.needle) || t.text.toLocaleLowerCase().includes(this.needle);
  }

  /** Pacchetto di righe nuove in ordine qualsiasi (REQ-570). */
  add(batch: readonly Target[]): void {
    if (batch.length && this.order) this.sorted = false;
    for (const t of batch) {
      this.all.push(t);
      if (!this.passes(t)) continue;
      this.matching++;
      this.insert(t);
    }
  }

  private insert(t: Target): void {
    const top = this.top, order = this.order;
    if (!order) {
      if (top.length < LIMIT) top.push(t);
      return;
    }
    if (top.length >= LIMIT && order(t, top[top.length - 1]) >= 0) return;
    let lo = 0, hi = top.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (order(top[mid], t) <= 0) lo = mid + 1;
      else hi = mid;
    }
    top.splice(lo, 0, t);
    if (top.length > LIMIT) top.pop();
  }

  /** Tutte le righe, già in ordine: la risposta finale o le dichiarazioni. La riga scelta resta la stessa. */
  replace(rows: Target[]): void {
    this.all = rows;
    this.sorted = true;
    this.refilter();
    const chosen = this.chosen;
    if (chosen) this.chosen = rows.find((t) => same(t, chosen));
  }

  /** Nuovo testo del filtro: l'unico caso in cui si rileggono tutte le righe. */
  filter(text: string): void {
    this.needle = text.toLocaleLowerCase();
    this.chosen = undefined;
    this.refilter();
  }

  private refilter(): void {
    const matched = this.needle ? this.all.filter((t) => this.passes(t)) : this.all.slice();
    if (!this.sorted && this.order) matched.sort(this.order);
    this.matching = matched.length;
    this.top = matched.slice(0, LIMIT);
  }

  /**
   * Righe da mostrare, al più `LIMIT` (REQ-566): le prime; se la riga scelta è uscita dalle prime ma passa ancora il
   * filtro prende il posto dell'ultima. Viene dopo tutte le prime, quindi l'ordine e i gruppi restano quelli. È una
   * copia: le righe che arrivano dopo non cambiano quelle già disegnate, su cui valgono frecce e Invio.
   */
  shown(): Target[] {
    const chosen = this.chosen;
    if (!chosen || !this.passes(chosen) || this.top.some((t) => same(t, chosen))) return this.top.slice();
    return [...this.top.slice(0, LIMIT - 1), chosen];
  }

  /** Righe che passano il filtro e non si vedono. */
  hidden(): number {
    return Math.max(0, this.matching - this.shown().length);
  }

  /** Posizione della riga scelta tra quelle mostrate, o della prima. */
  index(shown: Target[]): number {
    const chosen = this.chosen;
    return chosen ? Math.max(0, shown.findIndex((t) => same(t, chosen))) : 0;
  }
}

/** Tipi di dichiarazione che sono tipi: gli altri risultati di Ctrl+U sono membri. */
const TYPES = new Set(["class", "struct", "interface", "enum", "record", "delegate", "component"]);

/**
 * Titolo della tabella di Ctrl+U e Ctrl+Alt+B (REQ-571, REQ-572), dal genere del primo risultato: i risultati sono tutti
 * tipi o tutti membri.
 */
export function hierarchyTitle(name: string, down: boolean, kind: string): string {
  if (down) return `Derivate di ${name}`;
  return TYPES.has(kind) ? `Tipi da cui eredita ${name}` : `Membri base di ${name}`;
}

/**
 * Cosa fare con la risposta degli utilizzi (REQ-569, REQ-570): saltare all'unico utilizzo certo, dire che non ce ne
 * sono, aprire la tabella, riempire quella aperta o chiudere tutto. Una risposta che non è più quella attuale, per
 * esempio arrivata dopo Esc, o una ricerca fermata non fanno mai saltare né aprire una tabella. Se il file di partenza
 * è cambiato (`changed`) la risposta vale per il testo di prima: si chiude tutto, anche la tabella che Esc lascia.
 */
export function usagesOutcome(
  u: { certain: number; possible: number; complete: boolean }, current: boolean, open: boolean, changed = false,
): "jump" | "none" | "table" | "fill" | "close" {
  if (changed) return "close";
  if (!current || !u.complete) return open ? "fill" : "close";
  if (u.certain === 1 && !u.possible) return "jump";
  if (!u.certain && !u.possible) return "none";
  return open ? "fill" : "table";
}
