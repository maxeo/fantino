// Righe dell'elenco dei pacchetti di un ambito (REQ-448 - REQ-457): i riferimenti letti dai file e, quando arrivano,
// versioni risolte, transitivi, versioni nuove, vulnerabilità e deprecazioni.
import type { Deprecation, Framework, Listed, Listing, ProjectPackages, Reference, Vulnerability } from "./api";

/** Un pacchetto in un progetto .NET: il riferimento, se c'è, e le versioni risolte per framework. `transitive`: in
 * questo progetto il pacchetto arriva tramite altri, anche se in altri progetti è diretto. */
export interface Use { project: string; file: string; ref?: Reference; shown: string; resolved: { framework: string; version: string }[]; transitive?: boolean }

export interface Row {
  key: string;
  kind: "direct" | "transitive" | "config";
  id: string;
  /** Versione mostrata, o «più versioni» (REQ-448). */
  version: string;
  /** Versione risolta, se è una sola e diversa da quella mostrata. */
  resolved?: string;
  /** Suggerimento della versione: versioni per progetto .NET o proprietà (REQ-448, REQ-455). */
  versionTitle?: string;
  /** La versione richiesta non si riconosce (REQ-455). */
  unknown: boolean;
  latest?: string;
  /** Pre-release proposta dal .NET SDK quando «Pre-release» è spenta: non è un aggiornamento (REQ-447). */
  prereleaseOnly?: string;
  /** «high» per gravità alta o critica, «low» per moderata o bassa (REQ-451). */
  severity?: "high" | "low";
  vulnerabilities: Vulnerability[];
  deprecation?: Deprecation;
  uses: Use[];
}

export interface Rows { direct: Row[]; transitive: Row[]; config: Row[] }

const byId = (a: Row, b: Row) => a.id.localeCompare(b.id, "it", { sensitivity: "base" });

/** Parti di una versione NuGet: numeri ed etichette della pre-release; i metadati dopo `+` non contano. */
function parts(v: string): [number[], string[]] {
  const [main, pre] = v.split("+")[0].split(/-(.*)/s);
  return [main.split(".").map((n) => Number.parseInt(n, 10) || 0), pre ? pre.split(".") : []];
}

/** Positivo se `a` è più recente di `b`, come NuGet e come il confronto del programma (SemVer 2.0): una stabile viene
 * dopo le sue pre-release; le etichette numeriche si confrontano come numeri e vengono prima delle altre, le altre
 * senza distinguere maiuscole e minuscole. */
export function compare(a: string, b: string): number {
  const [x, xp] = parts(a), [y, yp] = parts(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) - (y[i] ?? 0);
  if (!xp.length || !yp.length) return xp.length ? -1 : yp.length ? 1 : 0;
  for (let i = 0; i < Math.min(xp.length, yp.length); i++) {
    const [p, q] = [xp[i], yp[i]];
    const [pn, qn] = [/^\d+$/.test(p), /^\d+$/.test(q)];
    if (pn && qn) { if (Number(p) !== Number(q)) return Number(p) - Number(q); }
    else if (pn !== qn) return pn ? -1 : 1;
    else {
      const [pl, ql] = [p.toLowerCase(), q.toLowerCase()];
      if (pl !== ql) return pl < ql ? -1 : 1;
    }
  }
  return xp.length - yp.length;
}

/** Gravità italiana di una vulnerabilità. */
export function severity(s: string): string {
  return ({ low: "bassa", moderate: "moderata", high: "alta", critical: "critica" } as Record<string, string>)[s.toLowerCase()] ?? s;
}

const serious = (v: Vulnerability) => ["high", "critical"].includes(v.severity.toLowerCase());

/** Aggiunge alla riga ciò che dicono i comandi del .NET SDK per un pacchetto di un framework. */
function mark(row: Row, l: Listed): void {
  if (l.latest && (!row.latest || compare(l.latest, row.latest) > 0)) row.latest = l.latest;
  if (l.prereleaseOnly && (!row.prereleaseOnly || compare(l.prereleaseOnly, row.prereleaseOnly) > 0)) row.prereleaseOnly = l.prereleaseOnly;
  // Gli avvisi si riconoscono dall'identità, non dall'indirizzo mostrato; la gravità è la massima di tutti.
  for (const v of l.vulnerabilities) if (!row.vulnerabilities.some((x) => x.id === v.id)) row.vulnerabilities.push(v);
  if (l.deprecation && !row.deprecation) row.deprecation = l.deprecation;
  if (l.vulnerabilities.some(serious)) row.severity = "high";
  else if (l.vulnerabilities.length && !row.severity) row.severity = "low";
}

function blank(kind: Row["kind"], id: string): Row {
  return { key: `${kind}:${id.toLowerCase()}`, kind, id, version: "", unknown: false, vulnerabilities: [], uses: [] };
}

/** Versione mostrata e suggerimento: «più versioni» se i progetti .NET non sono d'accordo. In una riga di pacchetti
 * diretti contano solo i progetti in cui il pacchetto è diretto. */
function settle(row: Row): void {
  const uses = row.kind === "direct" ? row.uses.filter((u) => !u.transitive) : row.uses;
  const shown = [...new Set(uses.map((u) => u.shown))];
  const resolved = [...new Set(uses.flatMap((u) => u.resolved.map((r) => r.version)))];
  if (shown.length > 1) {
    row.version = "più versioni";
    // Più riferimenti nello stesso progetto, per esempio con condizioni diverse, contano una volta sola.
    row.versionTitle = [...new Set(uses.map((u) => `${u.project}: ${u.shown}`))].join("\n");
    return;
  }
  row.version = shown[0] ?? "";
  if (resolved.length === 1 && resolved[0] !== row.version && !row.unknown) row.resolved = resolved[0];
}

/** Pacchetti diretti dei comandi per progetto .NET e nome, in minuscolo: ogni riferimento li trova senza scorrere
 * tutto l'elenco (REQ-496). */
interface Indexed { frameworks: Framework[]; top: Map<string, { framework: string; t: Listed }[]> }

function index(listing: Listing | undefined): Map<string, Indexed> {
  const out = new Map<string, Indexed>();
  for (const l of listing?.projects ?? []) {
    const top = new Map<string, { framework: string; t: Listed }[]>();
    for (const f of l.frameworks) {
      for (const t of f.top) {
        const key = t.id.toLowerCase();
        if (!top.has(key)) top.set(key, []);
        top.get(key)!.push({ framework: f.name, t });
      }
    }
    out.set(l.file.toLowerCase(), { frameworks: l.frameworks, top });
  }
  return out;
}

/** Aggiunge l'uso transitivo del progetto `p` nel framework `framework`; `uses` trova l'uso già aggiunto per riga e
 * progetto senza scorrere gli usi della riga (REQ-496). */
function transitiveUse(uses: Map<string, Use>, row: Row, p: ProjectPackages, framework: string, version: string): void {
  const key = `${row.key}\n${p.file}`;
  const use = uses.get(key);
  if (use) return void use.resolved.push({ framework, version });
  const added: Use = { project: p.name, file: p.file, shown: version, resolved: [{ framework, version }], transitive: row.kind === "direct" || undefined };
  row.uses.push(added);
  uses.set(key, added);
}

/** Righe dei progetti .NET di `scope` (il file del progetto, o vuoto per tutti). */
export function rows(installed: ProjectPackages[], listing: Listing | undefined, scope: string): Rows {
  const projects = installed.filter((p) => !scope || p.file === scope);
  const listed = index(listing);
  const direct = new Map<string, Row>();
  const transitive = new Map<string, Row>();
  const config = new Map<string, Row>();
  for (const p of projects) {
    const top = listed.get(p.file.toLowerCase())?.top;
    for (const ref of p.references) {
      const key = ref.id.toLowerCase();
      const row = direct.get(key) ?? blank("direct", ref.id);
      direct.set(key, row);
      const found = top?.get(key) ?? [];
      const resolved = found.filter((f) => f.t.resolved).map((f) => ({ framework: f.framework, version: f.t.resolved! }));
      for (const f of found) mark(row, f.t);
      // REQ-455: una proprietà che non si trova mostra la versione risolta.
      let shown = ref.version ?? "";
      if (!ref.version) {
        row.unknown = true;
        shown = resolved[0]?.version ?? ref.written ?? "";
      } else if (ref.property && ref.propertyPlace) {
        row.versionTitle = `Versione nella proprietà ${ref.property} (${ref.propertyPlace.file})`;
      }
      row.uses.push({ project: p.name, file: p.file, ref, shown, resolved });
    }
    for (const c of p.packagesConfig ?? []) {
      const key = c.id.toLowerCase();
      const row = config.get(key) ?? blank("config", c.id);
      config.set(key, row);
      row.uses.push({ project: p.name, file: p.file, shown: c.version, resolved: [] });
    }
  }
  const uses = new Map<string, Use>();
  for (const p of projects) {
    for (const f of listed.get(p.file.toLowerCase())?.frameworks ?? []) {
      for (const t of f.transitive) {
        const key = t.id.toLowerCase();
        // Diretto in un altro progetto: la riga resta tra gli installati, con i segni e l'uso di questo (REQ-451).
        const row = direct.get(key) ?? transitive.get(key) ?? blank("transitive", t.id);
        if (row.kind === "transitive") transitive.set(key, row);
        mark(row, t);
        transitiveUse(uses, row, p, f.name, t.resolved ?? "");
      }
    }
  }
  for (const row of [...direct.values(), ...transitive.values()]) {
    for (const u of row.uses) if (row.kind === "transitive" || u.transitive) u.shown = [...new Set(u.resolved.map((r) => r.version))].join(", ");
  }
  const all = (m: Map<string, Row>) => [...m.values()].sort(byId);
  for (const m of [direct, transitive, config]) for (const row of m.values()) settle(row);
  return { direct: all(direct), transitive: all(transitive), config: all(config) };
}
