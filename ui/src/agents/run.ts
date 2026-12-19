// Compilare e avviare dagli agenti (REQ-399 - REQ-404): `compila`, `avvia` e `output` valgono solo per i progetti
// aperti nelle schede (REQ-377) e non cambiano il progetto attivo. Compilazione e avvio sono quelli di «Compila» e
// «Avvia», con la stessa barra, gli stessi pannelli e «Ferma»; un'app già aperta non si ferma mai (REQ-400).
import { invoke } from "@tauri-apps/api/core";
import { type Repo, fullPath } from "../api";
import { type Built, building, compileFor, target } from "../build/runner";
import { NUGET_BUSY, nugetBusy } from "../nuget/ops";
import { type Launched, agentBlock, agentLaunch, appOf, configsOf } from "../run/runner";
import { type Later, type Reply, done, failed, refuse } from "./reply";

/** Programma aperto da una cartella di output (REQ-400). */
interface Holder { programma: string; pid: number }
/** Ultime righe di un pannello e stato (REQ-403), con i dati in più dello stato. */
interface Tail { stato: string; testo: string; righe: string[]; prima: boolean; [more: string]: unknown }

const STOPPED = "Fermato dall'utente";

/** Progetto aperto del percorso (REQ-377), con l'elenco dei file se serve. */
async function project(path: string, open: string[], files = true): Promise<Repo> {
  return invoke<Repo>("agent_project", { path, open, files }).catch((e) => refuse(String(e)));
}

/** REQ-400: un programma aperto dalle cartelle di output di ciò che `path` compila. */
async function holder(r: Repo, path: string): Promise<string | undefined> {
  const h = await invoke<Holder | null>("agent_holder", { root: r.project.root, target: path }).catch((e) => refuse(String(e)));
  return h ? `${h.programma} è aperto (PID ${h.pid}): chiudilo e riprova` : undefined;
}

/** Perché ora non si compila nel progetto, senza fermare nulla (REQ-380, REQ-400, REQ-434). */
function compileBlock(r: Repo): string | undefined {
  const { path: p, name } = r.project;
  const app = appOf(p);
  if (building(p) || app?.stage === "build") return `È in corso una compilazione nel progetto ${name}`;
  if (nugetBusy(p)) return NUGET_BUSY;
  if (app?.stage === "running") return `${app.config} è aperto (PID ${app.pid}): chiudilo e riprova`;
  if (app) return `È in corso l'avvio di ${app.config} nel progetto ${name}`;
  return undefined;
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

function duration(ms: number): string {
  if (ms < 60_000) return `${(ms / 1000).toFixed(1).replace(".", ",")} s`;
  return `${Math.floor(ms / 60_000)} min ${Math.round((ms % 60_000) / 1000)} s`;
}

/** Risposta con l'esito della compilazione, la durata, gli errori e i primi 200 avvisi (REQ-399). */
function compiled(b: Built, name: string): Reply {
  if (b.stopped) return failed(STOPPED);
  const f = b.finished;
  if (!f) return failed(b.reason ?? "Compilazione non avviata");
  const { testo, ...problems } = b.problems ?? { testo: "", errori: [], avvisi: [], totale_errori: f.errors, totale_avvisi: f.warnings };
  const counts = `${plural(f.errors, "errore", "errori")}, ${plural(f.warnings, "avviso", "avvisi")}`;
  const lines = [`Compilazione ${f.ok ? "riuscita" : "non riuscita"} in ${duration(f.millis)}: ${counts}`];
  if (f.locked) lines.push(`Alcuni file di output sono usati da un altro programma${f.lockers.length ? `: ${f.lockers.join(", ")}` : ""}`);
  if (testo) lines.push(testo);
  const dati = { progetto: name, esito: f.ok ? "riuscita" : "non_riuscita", durata_ms: f.millis, ...problems };
  return f.ok ? done(lines.join("\n"), dati) : failed(lines.join("\n"), dati);
}

/** `compila [<percorso>]` (REQ-399, REQ-400): parte subito, nell'ordine dei comandi, e risponde alla fine. */
export async function compila(a: { percorso: string }, open: string[], status: (text: string) => void): Promise<Later> {
  const r = await project(a.percorso, open);
  // In una cartella con più progetti .NET decide la configurazione scelta, come per «Compila».
  await configsOf(r);
  const t = target(r);
  if (!t.path) refuse(t.why ?? "Il progetto non contiene progetti .NET");
  const before = compileBlock(r);
  if (before) refuse(before);
  const held = await holder(r, t.path!);
  // Durante la ricerca dei programmi aperti può essere partito qualcosa nel progetto.
  const why = held ?? compileBlock(r);
  if (why) refuse(why);
  const work = compileFor(r, t.path!, undefined, true);
  status("Agente: compilazione avviata");
  return { later: work.then((b) => compiled(b, r.project.name)) };
}

/** Risposta di `avvia`: il PID, o gli errori della compilazione, o il motivo (REQ-401, REQ-404). */
function launched(l: Launched, name: string, config: string, debug: boolean): Reply {
  if (l.pid !== undefined) return done(`Avviata ${config}${debug ? " con debugger" : ""} (PID ${l.pid})`, { progetto: name, configurazione: config, pid: l.pid, debugger: debug });
  if (l.stopped) return failed(STOPPED);
  if (l.built) {
    const r = compiled(l.built, name);
    return r.ok ? failed(l.reason ?? `${config} non avviata`) : { ...r, testo: `${config} non avviata. ${r.testo}` };
  }
  return failed(l.reason ?? `${config} non avviata`);
}

/** `avvia [<percorso>] [--configurazione <nome>] [--debugger]` (REQ-400 - REQ-402). */
export async function avvia(a: { percorso: string; configurazione?: string | null; debugger?: boolean }, open: string[], status: (text: string) => void, front: () => void): Promise<Later | Reply> {
  const r = await project(a.percorso, open);
  const c = await configsOf(r);
  if (!c) refuse("Il progetto non contiene progetti .NET");
  const all = [...c!.auto, ...c!.mine];
  const entry = all.find((e) => e.name === (a.configurazione ?? c!.selected));
  if (!entry && a.configurazione) {
    const names = all.map((e) => e.name);
    return failed(`Configurazione «${a.configurazione}» non trovata. Configurazioni disponibili: ${names.join(", ") || "nessuna"}`, { progetto: r.project.name, configurazioni: names });
  }
  if (!entry) refuse("Nessun progetto da avviare: crea una configurazione");
  const debug = !!a.debugger;
  const exe = fullPath(r.project.root, entry!.project);
  const why = agentBlock(r, entry!, debug) ?? (await holder(r, exe));
  if (why) refuse(why);
  status(`Agente: avvio di ${entry!.name}`);
  const work = agentLaunch(r, entry!, debug, front, () => holder(r, exe));
  return { later: work.then((l) => launched(l, r.project.name, entry!.name, debug)) };
}

/** `output [<percorso>] [--compilazione] [--righe <N>]` (REQ-403): non cambia nulla, salvo la barra di stato. */
export async function output(a: { percorso: string; compilazione?: boolean; righe?: number | null }, open: string[], status: (text: string) => void): Promise<Reply> {
  const r = await project(a.percorso, open, false);
  const build = !!a.compilazione;
  const t = await invoke<Tail>("agent_output", { project: r.project.path, build, lines: a.righe ?? 200 }).catch((e) => refuse(String(e)));
  status(`Agente: letto l'output di ${r.project.name}`);
  const { testo, ...rest } = t;
  const text = [testo, ...(t.righe.length ? [`Ultime ${plural(t.righe.length, "riga", "righe")} del pannello «${build ? "Compilazione" : "Avvio"}»:`, ...t.righe] : [])];
  return done(text.join("\n"), { progetto: r.project.name, pannello: build ? "compilazione" : "avvio", descrizione: testo, ...rest });
}
