// Comandi degli agenti (REQ-372 - REQ-404): arrivano dal canale locale e si eseguono uno alla volta, nell'ordine di
// arrivo (REQ-380). Mostrano, leggono, compilano e avviano, non modificano nulla (REQ-378); ognuno si vede nella barra
// di stato (REQ-379).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EditorView } from "@codemirror/view";
import { type Recent, type Repo, type Status, el, fullPath } from "../api";
import type { Files } from "../files/session";
import { confineNext } from "../files/load";
import { type AgentSides, fileName } from "../files/tab";
import type { SearchDialog } from "../search/dialog";
import "./agents.css";
import { mark, setupMarks } from "./mark";
import { type Later, type Reply, Refused, done, failed, refuse } from "./reply";
import { avvia, compila, output } from "./run";
import { type Planned, paintTour, setupTour, startTour, tourState } from "./tour";
export { forgetTour } from "./tour";

export type { Reply } from "./reply";
/** `scade_tra`: millisecondi prima della scadenza, da quando il comando è stato preso; `scade`: istante calcolato qui. */
interface Pending { id: number; comando: string; argomenti: Record<string, unknown>; scade_tra: number; scade?: number }
/** `real`: destinazione effettiva del percorso, dopo collegamenti e junction. */
interface Located { project: Recent; path: string; real: string }

export interface AgentHost {
  /** Progetto attivo, se esiste ancora su disco. */
  repo: () => Repo | undefined;
  /** Attiva un progetto, aprendolo se serve. */
  open: (path: string) => Promise<void>;
  /** Progetti aperti nelle schede. */
  opened: () => Recent[];
  files: Files;
  search: SearchDialog;
  git: () => Status;
  status: (text: string) => void;
  /** `listener` riceve ogni cambio del progetto attivo. */
  entered: (listener: () => void) => void;
}

let h: AgentHost;

/** REQ-381: una conferma aspetta l'utente. Le finestre che informano soltanto non contano. */
const waiting = () => document.body.inert || [...document.querySelectorAll("dialog.confirm[open]")].some((d) => !d.matches(".about, .connect"));
const openPaths = () => h.opened().map((p) => p.path);

async function locate(path: string, outside?: string): Promise<Located> {
  // `outside` sostituisce solo il messaggio di un percorso fuori da tutti i progetti.
  return invoke<Located>("agent_locate", { path, open: openPaths() }).catch((e) => refuse(outside && String(e).includes("non appartiene a nessun progetto") ? outside : String(e)));
}

/** Attiva il progetto del comando, aprendolo se serve (REQ-387). */
async function enter(p: Recent): Promise<void> {
  if (h.repo()?.project.path !== p.path) await h.open(p.path);
  if (h.repo()?.project.root !== p.root) refuse(`Impossibile aprire il progetto ${p.name}`);
}

/** Apre il file alla riga, con la riga al centro, l'albero sul file e lo stato attivo nel testo. */
async function show(l: Located, line: number, column = 1): Promise<void> {
  await enter(l.project);
  // Il testo si legge dal file aperto dentro il progetto, non per nome seguendo i collegamenti.
  confineNext(l.project.root, l.path);
  await h.files.open(l.path, { line, column });
  const t = h.files.active;
  if (t?.kind !== "file" || t.root !== l.project.root || t.path !== l.path) refuse(`${l.path} non è stato aperto`);
  const v = h.files.view;
  if (v) v.dispatch({ effects: EditorView.scrollIntoView(v.state.selection.main.head, { y: "center" }) });
  void invoke("agent_front");
}

/** Il file appartiene a un progetto e solo allora si controlla che esista e si apra come testo (REQ-377, REQ-387). */
async function textFile(file: string): Promise<Located> {
  const l = await locate(file);
  await invoke("agent_check", { root: l.project.root, path: file }).catch((e) => refuse(String(e)));
  return l;
}

const position = (l: Located, line: number) => `${fileName(l.path)}:${line}`;

async function apri(a: { file: string; riga?: number; colonna?: number }): Promise<Reply> {
  const l = await textFile(a.file);
  await show(l, a.riga ?? 1, a.colonna ?? 1);
  h.status(`Agente: aperto ${position(l, a.riga ?? 1)}`);
  return done(`Aperto ${l.path}:${a.riga ?? 1}`, { progetto: l.project.name, file: l.path, riga: a.riga ?? 1, colonna: a.colonna ?? 1 });
}

async function evidenzia(a: { file: string; riga: number; fine?: number; nota?: string }): Promise<Reply> {
  const l = await textFile(a.file);
  await show(l, a.riga);
  const to = a.fine ?? a.riga;
  mark({ root: l.project.root, path: l.path, from: a.riga, to, note: a.nota || undefined });
  const lines = to > a.riga ? `${a.riga}-${to}` : `${a.riga}`;
  h.status(`Agente: evidenziato ${fileName(l.path)}:${lines}`);
  return done(`Evidenziate le righe ${lines} di ${l.path}`, { progetto: l.project.name, file: l.path, riga: a.riga, fine: to });
}

/** Testi del confronto letti da Fantino: la versione in Git e il file su disco, letto solo dentro il progetto. */
interface Plan { before: string | null; disk: string | null }

async function diff(a: { file: string; rif?: string | null; testo?: string | null }): Promise<Reply> {
  const l = await locate(a.file);
  if (!l.path) refuse(`${a.file} è la cartella del progetto, non un file`);
  await enter(l.project);
  const plan = await invoke<Plan>("agent_diff", { root: l.project.root, path: l.path, rif: a.rif ?? null, proposal: a.testo != null }).catch((e) => refuse(String(e)));
  const change = { path: l.path, oldPath: null, kind: "modified" as const, added: 0, removed: 0, prepared: false, stamp: "" };
  // I confronti chiesti da un agente sono in sola lettura: i testi arrivano già letti, nessuno si rilegge per nome.
  const disk = { title: "Su disco", text: plan.disk };
  const sides: AgentSides = a.testo != null
    ? { label: "proposta", before: disk, after: { title: "Proposta dell'agente", text: a.testo }, proposal: true }
    : a.rif
      ? { label: a.rif, before: { title: `Versione ${a.rif}`, text: plan.before }, after: disk }
      : { label: "modifiche", before: { title: "Ultimo commit", text: plan.before }, after: disk };
  const label = sides.label;
  await h.files.openDiff(l.project.root, change, undefined, undefined, undefined, sides);
  const t = h.files.active;
  if (t?.kind !== "diff" || t.path !== l.path || h.files.shown !== t) refuse(`Impossibile mostrare il confronto di ${l.path}`);
  void invoke("agent_front");
  h.status(`Agente: confronto ${fileName(l.path)} (${label})`);
  return done(`Confronto aperto: ${fileName(l.path)} (${label})`, { progetto: l.project.name, file: l.path, scheda: `${fileName(l.path)} (${label})` });
}

interface Found { risultati: { file: string; riga: number; colonna: number; testo: string }[]; oltre: boolean }

async function cerca(a: { testo: string; regex?: boolean; maiuscole?: boolean; parola?: boolean; filtro?: string; fuori_indice?: boolean; mostra?: boolean; cartella: string }): Promise<Reply> {
  const r = await invoke<{ project: Recent; found: Found; text: string }>("agent_search", { args: a, open: openPaths() }).catch((e) => refuse(String(e)));
  h.status(`Agente: ricerca di "${a.testo}"`);
  if (a.mostra) {
    await enter(r.project);
    h.search.showFor({ text: a.testo, regex: !!a.regex, caseSensitive: !!a.maiuscole, word: !!a.parola, mask: a.filtro ?? "", all: !!a.fuori_indice });
    void invoke("agent_front");
  }
  return done(r.text, { progetto: r.project.name, ...r.found });
}

/** Riga e colonna, da 1, di una posizione nel testo. */
function where(doc: EditorView["state"]["doc"], pos: number): { riga: number; colonna: number } {
  const line = doc.lineAt(pos);
  return { riga: line.number, colonna: pos - line.from + 1 };
}

function stato(): Reply {
  const repo = h.repo();
  h.status("Agente: letto lo stato");
  if (!repo) return done("Nessun progetto attivo", { progetto: null });
  const git = h.git();
  const progetto = { nome: repo.project.name, percorso: repo.project.path, branch: git.branch || null };
  const lines = [`Progetto: ${progetto.nome} (${progetto.percorso})${progetto.branch ? `, branch ${progetto.branch}` : ""}`];
  const t = h.files.active;
  let file = null, cursore = null, selezioni: { inizio: object; fine: object; testo: string }[] = [];
  if (t) {
    const unsaved = !!h.files.tabText(fullPath(t.root, t.path))?.dirty;
    file = { percorso: t.path, tipo: t.kind === "diff" ? "confronto" : "file", non_salvato: unsaved };
    lines.push(`File: ${t.path}${t.kind === "diff" ? " (confronto)" : ""}${unsaved ? " (testo non salvato)" : ""}`);
    const v = h.files.view;
    if (v) {
      const { doc, selection } = v.state;
      cursore = where(doc, selection.main.head);
      lines.push(`Cursore: riga ${cursore.riga}, colonna ${cursore.colonna}`);
      selezioni = selection.ranges.filter((r) => !r.empty).map((r) => ({ inizio: where(doc, r.from), fine: where(doc, r.to), testo: doc.sliceString(r.from, r.to) }));
      for (const s of selezioni) lines.push(`Selezione: ${JSON.stringify(s.inizio)} - ${JSON.stringify(s.fine)}: ${s.testo}`);
    }
  } else lines.push("Nessuna scheda attiva");
  // Il confronto ha il nome della sua scheda dopo il percorso, per esempio «src/A.cs (modifiche)».
  const schede = [...document.querySelectorAll<HTMLElement>("#filetabs .ftab")].map((e) => e.title.split("\n")[0] + (e.querySelector(".name")?.textContent?.match(/ \(.+\)$/)?.[0] ?? ""));
  lines.push(`Schede: ${schede.join(", ") || "nessuna"}`);
  const percorso = tourState() ?? null;
  if (percorso) lines.push(`Percorso: ${percorso.titolo}, tappa ${percorso.tappa} di ${percorso.tappe}`);
  return done(lines.join("\n"), { progetto, file, cursore, selezioni, schede, percorso });
}

async function leggi(a: { file: string; da?: number; a?: number }): Promise<Reply> {
  const l = await locate(a.file, "Il file non appartiene a un progetto di Fantino");
  // La scheda del file, anche aperta da un altro progetto che lo contiene.
  // Il testo della scheda vale solo se è stato letto dallo stesso file che il percorso indica ora.
  const open = h.files.tabText(fullPath(l.project.root, l.path));
  const same = (a: string, b: string) => (a.includes("\\") ? a.toLowerCase() === b.toLowerCase() : a === b);
  const tab = open?.real && same(open.real, l.real) ? open : undefined;
  const { testo, ...r } = await invoke<{ testo: string; da: number; a: number; righe: number }>("agent_read", {
    root: l.project.root, path: a.file, da: a.da ?? null, a: a.a ?? null, text: tab?.text ?? null,
  }).catch((e) => refuse(String(e)));
  h.status(`Agente: letto ${fileName(l.path)}`);
  return done(testo, { progetto: l.project.name, file: l.path, ...r, non_salvato: !!tab?.dirty }, tab?.dirty ? "testo non salvato" : undefined);
}

async function percorso(a: Record<string, unknown>): Promise<Reply> {
  const p = await invoke<Planned>("agent_tour", { args: a, open: openPaths() }).catch((e) => refuse(String(e)));
  await enter(p.progetto);
  await startTour(p);
  void invoke("agent_front");
  h.status(`Agente: percorso «${p.titolo}»`);
  return done(`Percorso «${p.titolo}» mostrato: ${p.tappe.length} tappe`, { progetto: p.progetto.name, titolo: p.titolo, tappe: p.tappe.length });
}

const SHOWS = new Set(["apri", "evidenzia", "diff", "percorso"]);
const shows = (p: Pending) => SHOWS.has(p.comando) || (p.comando === "cerca" && !!p.argomenti.mostra);
const WAITING = "Fantino sta aspettando una risposta dell'utente";

/** Comandi che avviano qualcosa: anche loro non partono mentre una conferma aspetta l'utente. */
const STARTS = new Set(["compila", "avvia"]);

async function run(p: Pending): Promise<Reply | Later> {
  const a = p.argomenti as never;
  if ((shows(p) || STARTS.has(p.comando)) && waiting()) return failed(WAITING);
  switch (p.comando) {
    case "apri": return apri(a);
    case "evidenzia": return evidenzia(a);
    case "diff": return diff(a);
    case "cerca": return cerca(a);
    case "stato": return stato();
    case "leggi": return leggi(a);
    case "percorso": return percorso(a);
    case "compila": return compila(a, openPaths(), h.status);
    case "avvia": return avvia(a, openPaths(), h.status, () => void invoke("agent_front"));
    case "output": return output(a, openPaths(), h.status);
    default: return failed(`Comando sconosciuto: ${p.comando}`);
  }
}

export async function setupAgents(host: AgentHost): Promise<void> {
  h = host;
  setupMarks(() => h.repo()?.project.root, () => (h.files.active?.kind === "file" ? h.files.view : undefined));
  setupTour({
    project: () => h.repo()?.project,
    open: async (path, line) => {
      // A ogni tappa il file si controlla di nuovo: nel frattempo può essere diventato un collegamento esterno.
      const root = h.repo()?.project.root;
      const ok = root !== undefined && await invoke("agent_check", { root, path: fullPath(root, path) }).then(() => true, (e) => (h.status(String(e)), false));
      if (!ok || !root) return false;
      confineNext(root, path);
      await h.files.open(path, { line, column: 1 });
      const v = h.files.view;
      if (v) v.dispatch({ effects: EditorView.scrollIntoView(v.state.selection.main.head, { y: "center" }) });
      return h.files.active?.kind === "file" && h.files.active.path === path;
    },
    status: (t) => h.status(t),
  });
  h.entered(paintTour);
  // REQ-390: la barra in cima al confronto con una proposta.
  const banner = Object.assign(document.createElement("div"), { id: "proposal", hidden: true, textContent: "Modifica proposta da un agente: il file non è stato cambiato" });
  el("notice").after(banner);
  new MutationObserver(() => { const t = h.files.active; banner.hidden = !(t?.kind === "diff" && t.agent?.proposal); }).observe(el("filetabs"), { childList: true, subtree: true, attributes: true });
  // Ricezione ed esecuzione sono separate: i comandi si eseguono uno alla volta, nell'ordine di arrivo (REQ-380), ma
  // quelli che arrivano mentre una conferma aspetta l'utente non restano in coda dietro di essa (REQ-381).
  const answer = (p: Pending, reply: Reply) => invoke("agent_answer", { id: p.id, reply }).catch(() => {});
  // Un comando scaduto mentre aspettava il suo turno non si esegue: chi l'ha mandato ha già avuto l'errore.
  const fail = (e: unknown) => failed(e instanceof Refused ? e.message : `Errore: ${e}`);
  const exec = async (p: Pending) => {
    if (Date.now() >= (p.scade ?? 0)) return;
    const reply = await run(p).catch(fail);
    // `compila` e `avvia` sono partiti: rispondono alla fine, e intanto si va avanti con i comandi successivi.
    if ("later" in reply) void reply.later.catch(fail).then((r) => answer(p, r));
    else await answer(p, reply);
  };
  let chain: Promise<unknown> = Promise.resolve();
  const drain = async () => {
    for (const p of await invoke<Pending[]>("agent_take").catch(() => [] as Pending[])) {
      p.scade = Date.now() + p.scade_tra;
      if (shows(p) && waiting()) void answer(p, failed(WAITING));
      // Leggere non cambia nulla: non aspetta la risposta dell'utente a un comando precedente.
      else if (!shows(p) && waiting()) void exec(p);
      else chain = chain.then(() => exec(p));
    }
  };
  await listen("agent-request", () => void drain());
  void drain();
}
