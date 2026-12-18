// Dettaglio del pacchetto scelto nel pannello NuGet: versioni per progetto .NET e framework (REQ-456), proprietà
// (REQ-455), versione disponibile (REQ-450), vulnerabilità con l'avviso (REQ-451), deprecazione (REQ-452), transitivi
// (REQ-453) e packages.config (REQ-457).
import { span } from "../api";
import type { Row, Use } from "./model";
import { severity } from "./model";

export interface DetailEvents {
  /** Apre un indirizzo nel browser predefinito (REQ-126). */
  url: (url: string) => void;
}

function line(className: string, ...parts: (string | Node)[]): HTMLElement {
  const d = document.createElement("div");
  d.className = className;
  d.append(...parts);
  return d;
}

/** Riga di un progetto .NET: versione, versioni risolte per framework se diverse, condizioni e posto della versione. */
function use(u: Use, kind: Row["kind"]): HTMLElement {
  const box = line("use", span("project", u.project), span("ver", u.shown || "-"));
  const r = u.ref;
  const place = r?.versionPlace ?? r?.place;
  if (place) box.title = `${place.file}:${place.line}`;
  const versions = [...new Set(u.resolved.map((x) => x.version))];
  if (kind === "direct" && versions.length === 1 && versions[0] !== u.shown) box.append(span("res", `→ ${versions[0]}`));
  if (versions.length > 1) {
    box.append(...u.resolved.map((x) => line("framework", `${x.framework}: ${x.version}`)));
  }
  if (r?.property && r.propertyPlace) box.append(line("note", `Versione nella proprietà ${r.property} (${r.propertyPlace.file})`));
  else if (r?.property) box.append(line("note", `Versione nella proprietà ${r.property}: versione non riconosciuta`));
  else if (r && !r.version) box.append(line("note", "versione non riconosciuta"));
  for (const c of r?.conditions ?? []) box.append(line("note", `solo se ${c}`));
  if (u.transitive) box.append(line("note", "In questo progetto arriva tramite altri pacchetti o progetti"));
  return box;
}

/** Disegna il dettaglio di `row` in `host`; senza riga lo svuota. */
export function drawDetail(host: HTMLElement, row: Row | undefined, on: DetailEvents): void {
  if (!row) return void host.replaceChildren(span("none", "Scegli un pacchetto"));
  const name = span("name", row.id);
  if (row.deprecation) name.classList.add("deprecated");
  const items: HTMLElement[] = [line("head", name)];
  if (row.kind === "transitive") items.push(line("note", "Arriva tramite altri pacchetti o progetti"));
  if (row.kind === "config") items.push(line("note", "Fantino non cambia i pacchetti dei progetti con packages.config: usa Visual Studio o passa a PackageReference"));
  if (row.latest && row.kind === "direct") items.push(line("up", `Disponibile ${row.latest}`));
  // REQ-447: con «Pre-release» spenta il .NET SDK può proporre solo una pre-release, senza dire se c'è una stabile.
  else if (row.prereleaseOnly && row.kind === "direct") items.push(line("note", `Il .NET SDK propone solo la pre-release ${row.prereleaseOnly}: eventuali versioni stabili più recenti non sono note`));
  for (const v of row.vulnerabilities) {
    const link = document.createElement("a");
    link.href = "#";
    link.textContent = "Avviso";
    link.title = v.url;
    link.onclick = (e) => { e.preventDefault(); on.url(v.url); };
    items.push(line(`vuln-line ${["high", "critical"].includes(v.severity.toLowerCase()) ? "high" : "low"}`, `Vulnerabilità ${severity(v.severity)} `, link));
  }
  if (row.deprecation) {
    items.push(line("deprecation", `Deprecato: ${row.deprecation.reasons.join(", ") || "senza motivo indicato"}`));
    if (row.deprecation.alternative) items.push(line("deprecation", `Alternativa: ${row.deprecation.alternative}`));
  }
  items.push(line("title", "Progetti"), ...row.uses.map((u) => use(u, row.kind)));
  host.replaceChildren(...items);
}
