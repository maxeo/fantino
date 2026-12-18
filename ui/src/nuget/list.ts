// Elenco dei pacchetti del pannello NuGet (REQ-446 - REQ-458): righe in cima per il controllo in corso, i feed che non
// rispondono e il restore non riuscito; sezioni «Installati», «Transitivi» e «packages.config (sola lettura)».
// Freccia su e freccia giù scelgono la riga, Invio porta nel dettaglio o apre e chiude «Transitivi».
import { span } from "../api";
import type { Problem } from "./api";
import type { Row, Rows } from "./model";
import { severity } from "./model";

export interface ListView {
  rows: Rows;
  /** Operazione in corso, per esempio «Controllo dei feed». */
  busy?: string;
  problems: Problem[];
  /** Errori di singoli progetti .NET, già con il nome del progetto. */
  failures: string[];
  restoreFailed?: { reason: string; details: string };
  transitiveOpen: boolean;
  selected?: string;
}

export interface ListEvents {
  select: (key: string) => void;
  toggleTransitive: () => void;
  /** Invio su un pacchetto: lo stato attivo va nel dettaglio. */
  enter: () => void;
  details: (title: string, text: string) => void;
  retry: () => void;
}

const BOX = '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m8 1.8 5.6 3v6.4L8 14.2l-5.6-3V4.8zM2.6 4.9 8 8l5.4-3.1M8 8v6"/></svg>';
export const TRANSITIVE = "transitivi";

function button(label: string, run: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.textContent = label;
  b.onclick = run;
  return b;
}

/** Messaggio di un feed (REQ-460). */
export function problemText(p: Problem): string {
  return p.denied
    ? `Accesso negato da ${p.feed}: controlla le credenziali nel nuget.config o nel gestore delle credenziali`
    : `Impossibile raggiungere ${p.feed}: ${p.reason}`;
}

function row(r: Row, selected?: string): HTMLElement {
  const line = document.createElement("div");
  line.className = `pkg ${r.kind}${r.key === selected ? " sel" : ""}`;
  line.dataset.key = r.key;
  const icon = span("icon", "");
  icon.innerHTML = BOX;
  const name = span("name", r.id);
  if (r.deprecation) {
    name.classList.add("deprecated");
    name.title = "Deprecato";
  }
  const version = span("ver", r.version);
  if (r.versionTitle) version.title = r.versionTitle;
  line.append(icon, name, version);
  if (r.resolved) line.append(span("res", `→ ${r.resolved}`));
  if (r.unknown) line.append(span("note", "versione non riconosciuta"));
  line.append(span("fill", ""));
  if (r.severity) {
    const worst = r.vulnerabilities.find((v) => ["critical", "high"].includes(v.severity.toLowerCase())) ?? r.vulnerabilities[0];
    const mark = span(`vuln ${r.severity}`, "");
    mark.title = `Vulnerabilità ${severity(worst.severity)}`;
    line.append(mark);
  }
  if (r.latest && r.kind === "direct") {
    const up = span("up", `↑ ${r.latest}`);
    up.title = `Disponibile ${r.latest}`;
    line.append(up);
  }
  return line;
}

function section(title: string, key?: string, open?: boolean, selected?: string): HTMLElement {
  const s = document.createElement("div");
  s.className = `section${key && key === selected ? " sel" : ""}`;
  if (key) {
    s.dataset.key = key;
    s.classList.add("toggle", open ? "open" : "closed");
  }
  s.textContent = title;
  return s;
}

/** Disegna l'elenco in `host`. */
export function drawList(host: HTMLElement, v: ListView, on: ListEvents): void {
  const items: HTMLElement[] = [];
  if (v.busy) items.push(span("busy", `${v.busy} in corso...`));
  for (const p of v.problems) items.push(span(`feed-problem${p.denied ? " denied" : ""}`, problemText(p)));
  for (const f of v.failures) items.push(span("feed-problem project-problem", f));
  if (v.restoreFailed) {
    const bar = document.createElement("div");
    bar.className = "restore-failed";
    const failed = v.restoreFailed;
    bar.append(span("text", `Restore non riuscito: ${failed.reason}`), button("Dettagli", () => on.details("Restore non riuscito", failed.details)), button("Riprova", on.retry));
    items.push(bar);
  }
  const { direct, transitive, config } = v.rows;
  if (direct.length) {
    items.push(section("Installati"));
    const updatable = direct.filter((r) => r.latest).length;
    if (updatable) items.push(span("updatable", `Aggiornabili: ${updatable}`));
    items.push(...direct.map((r) => row(r, v.selected)));
  } else if (!config.length) items.push(span("empty", "Nessun pacchetto installato"));
  if (transitive.length) {
    const bad = transitive.filter((r) => r.severity).length;
    items.push(section(`Transitivi${bad ? ` (${bad} ${bad === 1 ? "vulnerabile" : "vulnerabili"})` : ""}`, TRANSITIVE, v.transitiveOpen, v.selected));
    if (v.transitiveOpen) items.push(...transitive.map((r) => row(r, v.selected)));
  }
  if (config.length) {
    items.push(section("packages.config (sola lettura)"));
    items.push(...config.map((r) => row(r, v.selected)));
  }
  host.replaceChildren(...items);
  host.querySelector(".sel")?.scrollIntoView({ block: "nearest" });
  host.onclick = (e) => {
    const target = (e.target as Element).closest<HTMLElement>("[data-key]");
    if (!target) return;
    on.select(target.dataset.key!);
    if (target.dataset.key === TRANSITIVE) on.toggleTransitive();
  };
  host.onkeydown = (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const keys = [...host.querySelectorAll<HTMLElement>("[data-key]")].map((n) => n.dataset.key!);
    const at = keys.indexOf(v.selected ?? "");
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const next = keys[Math.max(0, Math.min(keys.length - 1, at < 0 ? 0 : at + (e.key === "ArrowDown" ? 1 : -1)))];
      if (next) on.select(next);
    } else if (e.key === "Enter" && at >= 0) {
      if (keys[at] === TRANSITIVE) on.toggleTransitive();
      else on.enter();
    } else return;
    e.preventDefault();
  };
}
