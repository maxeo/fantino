// Colonna del blame a sinistra dei numeri di riga: data e autore dell'ultimo commit di ogni riga. Le annotazioni seguono
// le righe mentre si scrive e la colonna disegna solo le righe visibili (REQ-130, REQ-133).
import { Prec, StateEffect, StateField, type Text, type Transaction } from "@codemirror/state";
import { type BlockInfo, type EditorView, GutterMarker, gutter } from "@codemirror/view";
import type { Blame, Commit } from "../api";

/** Commit di una riga: `null` se la riga non è committata, `undefined` se non se ne sa nulla. */
export type Line = Commit | null | undefined;
/** `lines`: commit di ogni riga del testo attuale. `base` e `commits`: righe del testo annotato e i loro commit; `origin`: per
 * ogni riga attuale quella del testo annotato da cui viene, `null` se è stata scritta dopo. */
export interface Info {
  on: boolean;
  loading: boolean;
  lines: readonly Line[];
  marks: Map<Commit, GutterMarker>;
  base: readonly string[];
  commits: readonly Line[];
  origin: readonly (number | null)[];
}

export const OFF: Info = { on: false, loading: false, lines: [], marks: new Map(), base: [], commits: [], origin: [] };
export const setInfo = StateEffect.define<Info>();

const pad = (n: number) => String(n).padStart(2, "0");
/** Data gg/mm/aaaa del commit. */
export function day(c: { time: number }): string {
  const d = new Date(c.time * 1000);
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()}`;
}
export function dayTime(c: { time: number }): string {
  const d = new Date(c.time * 1000);
  return `${day(c)} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

class Mark extends GutterMarker {
  constructor(readonly text: string, age: number) {
    super();
    this.elementClass = `cm-blame-age${age}`;
  }

  eq(other: Mark): boolean {
    return other.text === this.text && other.elementClass === this.elementClass;
  }

  toDOM(): Node {
    return document.createTextNode(this.text);
  }
}
const spacer = new Mark("00/00/0000 Nome Cognome", 0);
/** Mentre il blame si prepara (REQ-135), sulle righe ancora senza annotazione. */
const loading = new (class extends Mark {
  elementClass = "cm-blame-wait";
})("Caricamento...", 0);

/** Annotazioni del testo `doc`; lo sfondo è più intenso per i commit più recenti, in cinque gradazioni. */
export function makeInfo(b: Blame, doc: Text): Info {
  let min = Infinity, max = -Infinity;
  for (const c of b.commits) {
    min = Math.min(min, c.time);
    max = Math.max(max, c.time);
  }
  const span = max - min || 1;
  const marks = new Map(b.commits.map((c) => [c, new Mark(`${day(c)} ${c.author}`, Math.round(((c.time - min) / span) * 4))]));
  const lines: Line[] = new Array(doc.lines).fill(undefined);
  b.lines.forEach((i, n) => { if (n < doc.lines) lines[n] = i === null ? null : b.commits[i]; });
  const base = Array.from({ length: doc.lines }, (_, n) => doc.line(n + 1).text);
  return { on: true, loading: false, lines, marks, base, commits: lines, origin: lines.map((_, n) => n) };
}

/** Righe toccate da una modifica: ritrovano il loro commit quelle con lo stesso testo di una riga del testo annotato, cercata
 * tra le righe intatte che circondano il tratto cambiato e nello stesso ordine; le altre diventano non committate. Il
 * confronto è con il testo annotato e non con quello di un attimo prima: «testo» scritto all'inizio di una riga e poi un a
 * capo lasciano la riga originale, spostata sotto, con il suo commit (REQ-133). */
function remap(v: Info, tr: Transaction): Info {
  const a = tr.startState.doc;
  const b = tr.newDoc;
  const regions: [number, number, number, number][] = [];
  tr.changes.iterChanges((fromA, toA, fromB, toB) => {
    const r: [number, number, number, number] = [a.lineAt(fromA).number, a.lineAt(toA).number, b.lineAt(fromB).number, b.lineAt(toB).number];
    const last = regions[regions.length - 1];
    // Più modifiche sulla stessa riga, per esempio con più cursori, formano un solo tratto.
    if (last && r[0] <= last[1]) [last[1], last[3]] = [Math.max(last[1], r[1]), Math.max(last[3], r[3])];
    else regions.push(r);
  });
  const origin: (number | null)[] = [];
  let next = 1;
  for (const [a1, a2, b1, b2] of regions) {
    while (next < a1) origin.push(v.origin[next++ - 1]);
    // Righe del testo annotato che possono tornare qui: quelle tra la riga intatta prima del tratto e quella dopo.
    let lo = 0;
    for (let i = origin.length - 1; i >= 0; i--) if (origin[i] !== null) { lo = origin[i]! + 1; break; }
    let hi = v.base.length - 1;
    for (let i = a2; i < v.origin.length; i++) if (v.origin[i] !== null) { hi = v.origin[i]! - 1; break; }
    const where = new Map<string, number[]>();
    for (let j = lo; j <= hi; j++) {
      const list = where.get(v.base[j]);
      if (list) list.push(j);
      else where.set(v.base[j], [j]);
    }
    let from = lo;
    for (let n = b1; n <= b2; n++) {
      const list = where.get(b.line(n).text);
      while (list?.length && list[0] < from) list.shift();
      const j = list?.shift();
      if (j !== undefined) from = j + 1;
      origin.push(j ?? null);
    }
    next = a2 + 1;
  }
  while (next <= a.lines) origin.push(v.origin[next++ - 1]);
  return { ...v, origin, lines: origin.map((o) => (o === null ? null : v.commits[o])) };
}

export const blameField = StateField.define<Info>({
  create: () => OFF,
  update(v, tr) {
    for (const e of tr.effects) if (e.is(setInfo)) return e.value;
    return tr.docChanged && v.lines.length ? remap(v, tr) : v;
  },
});

export interface ColumnEvents {
  /** Il puntatore è sopra l'annotazione della riga; `line` è `undefined` quando lascia la colonna. */
  hover: (line: Line, e: MouseEvent) => void;
  click: (commit: Commit) => void;
}

const lineOf = (view: EditorView, block: BlockInfo): Line => view.state.field(blameField).lines[view.state.doc.lineAt(block.from).number - 1];

/** La colonna, messa prima degli altri margini: a sinistra dei numeri di riga. */
export function blameColumn(on: ColumnEvents) {
  return Prec.highest(gutter({
    class: "cm-blame",
    lineMarker(view, block) {
      const info = view.state.field(blameField);
      const l = lineOf(view, block);
      return (l && info.marks.get(l)) || (info.loading ? loading : null);
    },
    lineMarkerChange: (u) => u.startState.field(blameField) !== u.state.field(blameField),
    initialSpacer: () => spacer,
    domEventHandlers: {
      mousemove(view, block, e) {
        on.hover(lineOf(view, block), e as MouseEvent);
        return false;
      },
      mouseleave(_, __, e) {
        on.hover(undefined, e as MouseEvent);
        return false;
      },
      click(view, block) {
        const l = lineOf(view, block);
        if (l) on.click(l);
        return !!l;
      },
    },
  }));
}
