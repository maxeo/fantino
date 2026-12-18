// Pannello «NuGet» in basso (REQ-444 - REQ-462, REQ-481): ambito, «Pre-release», «Ricarica», «Restore», «Feed»;
// elenco dei pacchetti e dettaglio divisi da un bordo che si trascina. Mostra il progetto attivo nello stato in cui era
// stato lasciato; le funzioni esistono solo nei progetti con .NET (REQ-430).
import { type Repo, el, openUrl, span } from "../api";
import { buildBusy, buildChanged } from "../build/runner";
import { claimBottom, releaseBottom } from "../build/bottom";
import type { Files } from "../files/session";
import { buildAlert, clearAlert, showAlert, showDetails } from "../git/alert";
import { START, clamp, edge } from "../history/layout";
import type { Entry } from "../explorer/tree";
import type { MenuItem } from "../menu/context";
import type { Tabs } from "../projects/tabs";
import { type Feeds, type Kind, type Listing, type Problem, type ProjectPackages, nugetCancel, nugetFeeds, nugetRead } from "./api";
import { drawDetail } from "./detail";
import { drawFeeds } from "./feedsview";
import { TRANSITIVE, drawList } from "./list";
import { type Row, type Rows, rows } from "./model";
import "./nuget.css";
import { NUGET_BUSY, nextRequest, nugetBusy, nugetClosing, paintOps, phaseOf, runOp, sayFor, setupOps } from "./ops";

export { closingNuget } from "./ops";
export const NOT_NET = "Il progetto non contiene progetti .NET";
const DOWNLOAD = "https://dotnet.microsoft.com/download";
const ICON = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><path d="m8 1.6 5.8 3.2v6.4L8 14.4l-5.8-3.2V4.8zM2.2 4.8 8 8l5.8-3.2M8 8v6.4"/></svg>';
const TOOLS: [string, string, string][] = [
  ["reload", "Ricarica", '<path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.5v2.8h-2.8"/>'],
  ["restore", "Restore", '<path d="M8 2v8m-3.2-3.2L8 10l3.2-3.2M3 13.5h10"/>'],
  ["feeds", "Feed", '<circle cx="3.6" cy="12.4" r="1.3"/><path d="M2.5 7.2a6.3 6.3 0 0 1 6.3 6.3M2.5 2.6a10.9 10.9 0 0 1 10.9 10.9"/>'],
  ["repos", "Più repository...", '<rect x="2" y="2.5" width="7" height="7" rx="1"/><path d="M11.5 5.5h2.5v8h-8V11"/>'],
];

/** Stato del pannello per un progetto, aperto con un certo percorso. */
interface State {
  installed?: ProjectPackages[];
  listing?: Listing;
  /** Il primo controllo è partito (REQ-454). */
  checked: boolean;
  problems: Problem[];
  restoreFailed?: { reason: string; details: string };
  oldSdk?: string;
  scope: string;
  selected?: string;
  transitiveOpen: boolean;
  feedsView: boolean;
  feeds?: Feeds | string;
  /** Numero della lettura dei feed in corso, per interromperla quando non serve più (REQ-459). */
  feedsRead?: number;
  /** Il primo controllo aspetta la fine della compilazione o dell'operazione in corso (REQ-454). */
  pending?: Repo;
}

const states = new Map<string, State>();
let on: { repo: () => Repo | undefined; files: Files; tabs: Tabs; status: (text: string) => void };
const panel = document.createElement("div");
const strip = document.createElement("button");
let current: Row[] = [];
/** Ultime righe calcolate: si rifanno solo se cambiano file, elenco o ambito (REQ-496). */
let memo: { installed?: ProjectPackages[]; listing?: Listing; scope: string; rows: Rows } | undefined;

const isNet = (r: Repo | undefined) => !!r && (/\.slnx?$/i.test(r.project.path) || r.files.some((f) => /\.(cs|fs|vb)proj$/i.test(f)));
const prereleaseKey = (project: string) => `nuget-prerelease:${project}`;
const q = <T extends HTMLElement = HTMLElement>(s: string) => panel.querySelector<T>(s)!;

function state(project: string): State {
  let s = states.get(project);
  if (!s) states.set(project, (s = { checked: false, problems: [], scope: "", transitiveOpen: false, feedsView: false }));
  return s;
}

export function setupNuget(events: typeof on): void {
  on = events;
  setupOps({ ...events, changed: () => { paint(); buildChanged(); resume(); } });
  panel.id = "nuget";
  panel.hidden = true;
  panel.innerHTML = `<div class="edge-top"></div><div class="head"><select class="scope" aria-label="Ambito"></select>
    <input class="find" placeholder="Cerca pacchetti" spellcheck="false" autocomplete="off" disabled title="La ricerca dei pacchetti non è ancora disponibile">
    <label class="pre"><input type="checkbox"> Pre-release</label><span class="tools"></span></div>
    <div class="old" hidden></div><div class="main"><div class="packages" tabindex="0"></div><div class="edge-side"></div>
    <div class="detail" tabindex="0"></div></div><div class="feeds" hidden></div>`;
  for (const [act, label, path] of TOOLS) {
    const holder = span("", "");
    const b = document.createElement("button");
    b.dataset.act = act;
    b.ariaLabel = label;
    b.innerHTML = `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3">${path}</svg>`;
    b.onclick = () => act === "reload" ? reload() : act === "restore" ? void operate("restore") : act === "feeds" ? void showFeeds() : undefined;
    holder.append(b);
    q(".tools").append(holder);
  }
  el("build").after(panel);
  const work = () => panel.parentElement!.getBoundingClientRect();
  const box = () => panel.getBoundingClientRect();
  edge(panel.parentElement!, q(".edge-top"), "altezza", START, (e) => clamp(work().bottom - e.clientY, 120, work().height - 150));
  edge(panel, q(".edge-side"), "elenco-nuget", 460, (e) => clamp(e.clientX - box().left, 200, box().width - 250));
  q<HTMLSelectElement>(".scope").onchange = (e) => {
    const r = on.repo();
    if (r) state(r.project.path).scope = (e.target as HTMLSelectElement).value;
    paint();
  };
  q<HTMLInputElement>(".pre input").onchange = (e) => {
    const r = on.repo();
    if (!r) return;
    localStorage.setItem(prereleaseKey(r.project.path), (e.target as HTMLInputElement).checked ? "1" : "0");
    void operate("check");
  };
  // REQ-444: Esc nel pannello torna al file senza chiuderlo.
  panel.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !e.defaultPrevented) {
      e.preventDefault();
      on.files.focus();
    }
  });
  strip.id = "strip-nuget";
  strip.ariaLabel = "NuGet";
  strip.innerHTML = ICON;
  strip.onclick = () => toggle();
  el("strip-build").before(strip);
  on.tabs.activated(() => { if (!isNet(on.repo())) close(); else if (!panel.hidden) void enter(); paint(); paintOps(); });
  paint();
}

function toggle(): void {
  if (!isNet(on.repo())) return;
  if (!panel.hidden) close();
  else show();
}

/** Apre il pannello; `scope` sceglie l'ambito, come dal clic destro su un progetto .NET (REQ-445). */
export function show(scope?: string): void {
  const r = on.repo();
  if (!isNet(r)) return;
  if (scope !== undefined) state(r!.project.path).scope = scope;
  if (panel.hidden) {
    panel.hidden = false;
    claimBottom("nuget", close);
    strip.classList.add("on");
  }
  void enter();
  q(".packages").focus();
}

function close(): void {
  if (panel.hidden) return;
  const inside = panel.contains(document.activeElement);
  panel.hidden = true;
  releaseBottom("nuget");
  strip.classList.remove("on");
  if (inside) on.files.focus();
}

/** Mostra il progetto attivo: i pacchetti diretti subito dai file (REQ-449), poi il controllo, la prima volta (REQ-454).
 * Durante una compilazione o un'operazione il controllo aspetta che finisca. */
async function enter(): Promise<void> {
  const r = on.repo();
  if (!r) return;
  const project = r.project.path;
  const s = state(project);
  if (!s.installed) await readFiles(r);
  // Il progetto si è chiuso durante la lettura: non si ricrea il suo stato.
  if (states.get(project) !== s) return;
  paint();
  if (s.checked && !s.oldSdk) return;
  if (blocked(r)) s.pending = r;
  else void operate("check", r);
}

/** Fa partire i controlli rimasti in attesa nei progetti in cui non c'è più nulla in corso. */
function resume(): void {
  for (const s of states.values()) {
    if (s.pending && !blocked(s.pending)) {
      const r = s.pending;
      s.pending = undefined;
      void operate("check", r);
    }
  }
}

async function readFiles(r: Repo): Promise<void> {
  const s = state(r.project.path);
  s.installed = await nugetRead(r.project.path, r.project.root).catch((e) => { on.status(String(e)); return []; });
}

/** «Ricarica» (REQ-454): rilegge i file e ricontrolla. */
function reload(): void {
  const r = on.repo();
  if (!r) return;
  const s = state(r.project.path);
  void readFiles(r).then(() => {
    if (states.get(r.project.path) !== s) return;
    paint();
    void operate("check", r);
  });
}

/** Perché ora non si può fare un'operazione NuGet (REQ-433, REQ-434). */
function blocked(r: Repo | undefined): string | undefined {
  if (!r) return "Nessun progetto aperto";
  if (nugetClosing(r.project.path)) return "Il progetto si sta chiudendo";
  if (nugetBusy(r.project.path)) return NUGET_BUSY;
  if (buildBusy(r.project.path)) return "È in corso una compilazione";
  return undefined;
}

/** Restore (REQ-481) o controllo dei pacchetti (REQ-449 - REQ-454) del progetto `r`, all'inizio quello attivo: resta
 * lo stesso anche se nel frattempo si cambia progetto. */
async function operate(kind: Kind, r = on.repo()): Promise<void> {
  if (!r || blocked(r)) return;
  const project = r.project.path;
  const s = state(project);
  s.checked = true;
  s.pending = undefined;
  s.oldSdk = undefined;
  s.problems = [];
  if (kind === "check") s.restoreFailed = undefined;
  clearAlert(buildAlert(project));
  const say = sayFor(project, r.project.name);
  const prerelease = localStorage.getItem(prereleaseKey(project)) === "1";
  // Nome della parte in corso, per «<operazione> annullato».
  let name = kind === "restore" ? "Restore" : "Controllo dei feed";
  const result = await runOp(r, kind, prerelease, (step) => {
    if (step.kind === "phase") name = step.name;
    if (step.kind === "listing") s.listing = step.listing;
    else if (step.kind === "problem" && !s.problems.some((p) => p.feed === step.problem.feed)) s.problems.push(step.problem);
    else if (step.kind === "phase" && step.name === "Restore") s.restoreFailed = undefined;
    else return;
    if (on.repo()?.project.path === project) paint();
  });
  // Il progetto si è chiuso durante l'operazione: nulla da mostrare e nessun controllo dopo.
  if (states.get(project) !== s) return;
  if ("millis" in result) {
    if (result.cancelled) return say(`${name} annullato`);
    if (kind === "restore") {
      say(`Restore completato in ${duration(result.millis)}`);
      // REQ-454: dopo ogni operazione NuGet si ricontrolla.
      return void operate("check", r);
    }
    return;
  }
  const key = buildAlert(project);
  const download = { label: "Scarica .NET SDK", run: () => void openUrl(DOWNLOAD).catch((x) => say(String(x))) };
  if (result.kind === "noSdk") showAlert(key, { title: ".NET SDK non trovato: installalo per compilare e avviare", action: download });
  else if (result.kind === "globalJson") showAlert(key, { title: `La soluzione chiede il .NET SDK ${result.version} (global.json), che non è installato`, details: result.details, action: download });
  else if (result.kind === "oldSdk") s.oldSdk = result.version;
  else if (result.kind === "restore") {
    s.restoreFailed = { reason: result.reason, details: result.details };
    if (kind === "restore") showAlert(key, { title: "Restore non riuscito", text: result.reason, details: result.details || undefined });
    say("Restore non riuscito");
  } else if (result.kind === "failed") {
    showAlert(key, { title: `${name} non riuscito`, text: result.reason, details: result.details || undefined });
    say(`${name} non riuscito`);
  }
  if (on.repo()?.project.path === project) paint();
}

function duration(ms: number): string {
  if (ms < 60_000) return `${(ms / 1000).toFixed(1).replace(".", ",")} s`;
  return `${Math.floor(ms / 60_000)} min ${Math.round((ms % 60_000) / 1000)} s`;
}

/** «Feed» (REQ-459): l'elenco al posto dei pacchetti, con «‹ Pacchetti» per tornare. */
async function showFeeds(): Promise<void> {
  const r = on.repo();
  if (!r) return;
  const project = r.project.path;
  const s = state(project);
  stopFeeds(project, s);
  s.feedsView = true;
  s.feeds = undefined;
  paint();
  const id = (s.feedsRead = nextRequest());
  const feeds = await nugetFeeds(project, r.project.root, id).then((f) => f, (e) => e?.kind === "cancelled" ? undefined : e?.kind === "noSdk" ? ".NET SDK non trovato: installalo per compilare e avviare" : e?.reason ?? String(e));
  // Una lettura interrotta o sostituita da un'altra non cambia nulla.
  if (s.feedsRead !== id) return;
  s.feedsRead = undefined;
  s.feeds = feeds;
  if (on.repo()?.project.path === project) paint();
}

/** Interrompe la lettura dei feed in corso nel progetto, che non serve più. */
function stopFeeds(project: string, s: State | undefined): void {
  if (s?.feedsRead === undefined) return;
  void nugetCancel(project, s.feedsRead).catch(() => {});
  s.feedsRead = undefined;
}

async function openConfig(file: string, line: number): Promise<void> {
  // Un nuget.config fuori dal progetto non si apre in una scheda, come gli errori della compilazione.
  if (/^([a-z]:[\\/]|[\\/])/i.test(file)) return on.status(`Il file è fuori dal progetto: ${file}`);
  await on.files.open(file, line);
}

/** Icona, pulsanti, elenco, dettaglio e vista dei feed del progetto attivo. */
function paint(): void {
  const r = on.repo();
  const net = isNet(r);
  // Un pulsante disattivato non mostra il suggerimento.
  strip.classList.toggle("off", !net);
  strip.ariaDisabled = String(!net);
  strip.title = net ? "NuGet" : NOT_NET;
  if (!r || !net || panel.hidden) return;
  const project = r.project.path;
  const s = state(project);
  const why = blocked(r);
  for (const b of panel.querySelectorAll<HTMLButtonElement>(".tools button")) {
    const later = b.dataset.act === "repos";
    const off = later ? "Non ancora disponibile" : b.dataset.act === "feeds" ? undefined : why;
    b.disabled = !!off;
    (b.parentElement as HTMLElement).title = off && off !== why ? `${b.ariaLabel}: ${off}` : off ?? b.ariaLabel!;
  }
  const pre = q<HTMLInputElement>(".pre input");
  pre.checked = localStorage.getItem(prereleaseKey(project)) === "1";
  pre.disabled = !!why;
  q(".pre").title = why ?? "Mostra anche le versioni pre-release";
  const select = q<HTMLSelectElement>(".scope");
  const projects = [...(s.installed ?? [])].sort((a, b) => a.name.localeCompare(b.name, "it", { sensitivity: "base" }));
  if (s.scope && !projects.some((p) => p.file === s.scope)) s.scope = "";
  select.replaceChildren(new Option(r.solution ? "Tutta la soluzione" : "Tutta la cartella", ""), ...projects.map((p) => new Option(p.name, p.file)));
  select.value = s.scope;
  // REQ-431: con un SDK vecchio il pannello mostra solo il messaggio.
  q(".old").hidden = !s.oldSdk;
  q(".old").textContent = s.oldSdk ? `Le funzioni NuGet richiedono il .NET SDK 8.0.200 o successivo: il progetto usa ${s.oldSdk}` : "";
  q(".head").hidden = !!s.oldSdk;
  q(".main").hidden = !!s.oldSdk || s.feedsView;
  q(".feeds").hidden = !!s.oldSdk || !s.feedsView;
  if (s.oldSdk) return;
  if (s.feedsView) {
    drawFeeds(q(".feeds"), s.feeds, { back: () => { stopFeeds(project, s); s.feedsView = false; paint(); q(".packages").focus(); }, open: (f, l) => void openConfig(f, l) });
    return;
  }
  if (!memo || memo.installed !== s.installed || memo.listing !== s.listing || memo.scope !== s.scope) {
    memo = { installed: s.installed, listing: s.listing, scope: s.scope, rows: rows(s.installed ?? [], s.listing, s.scope) };
    current = [...memo.rows.direct, ...memo.rows.transitive, ...memo.rows.config];
  }
  const all = memo.rows;
  if (s.selected && s.selected !== TRANSITIVE && !current.some((x) => x.key === s.selected)) s.selected = undefined;
  // REQ-441: l'errore di un solo progetto .NET non ferma gli altri e si mostra in cima.
  const nameOf = (file: string) => s.installed?.find((p) => p.file.toLowerCase() === file.toLowerCase())?.name ?? file;
  const failures = (s.listing?.problems ?? []).filter((p) => !s.scope || p.file.toLowerCase() === s.scope.toLowerCase()).map((p) => `${nameOf(p.file)}: ${p.text}`);
  drawList(q(".packages"), { rows: all, busy: phaseOf(project), problems: s.problems, failures, restoreFailed: s.restoreFailed, transitiveOpen: s.transitiveOpen, selected: s.selected }, {
    select: (key) => { s.selected = key; paint(); },
    toggleTransitive: () => { s.transitiveOpen = !s.transitiveOpen; paint(); },
    enter: () => q(".detail").focus(),
    details: showDetails,
    retry: () => void operate("check", r),
  });
  drawDetail(q(".detail"), current.find((x) => x.key === s.selected), { url: (u) => void openUrl(u).catch((e) => on.status(String(e))) });
}

/** «NuGet» nel menu «Visualizza» (REQ-444, REQ-430). `usable`: c'è un progetto aperto che esiste. */
export function nugetViewItem(usable: boolean): MenuItem {
  const net = usable && isNet(on.repo());
  return { label: "NuGet", disabled: !net, title: usable && !net ? NOT_NET : undefined, run: toggle };
}

/** «Gestisci pacchetti NuGet...» sulla radice della vista Soluzione, su un progetto .NET e sul suo file (REQ-444). */
export function nugetItems(e: Entry): MenuItem[] {
  const project = e.key.startsWith("project:") || (e.key.startsWith("file:") && /\.(cs|fs|vb)proj$/i.test(e.path));
  if (e.key !== "sln" && !project) return [];
  return [{ label: "Gestisci pacchetti NuGet...", separator: true, run: () => show(project ? e.path : undefined) }];
}

/** Il progetto aperto con `project` è stato chiuso: il suo stato non serve più (REQ-454). */
export function forgetNuget(project: string): void {
  stopFeeds(project, states.get(project));
  states.delete(project);
}

/** È iniziata o finita una compilazione: i pulsanti cambiano (REQ-434) e un controllo in attesa può partire. */
export function nugetChanged(): void {
  if (!on) return;
  paint();
  resume();
}
