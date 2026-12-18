// Comandi delle funzioni NuGet (fase 4, blocco 1).
import { Channel, invoke } from "@tauri-apps/api/core";

/** Punto di un file: relativo alla cartella del progetto con `/`, o assoluto se è fuori; riga da 1. */
export interface Place { file: string; line: number }
export interface Reference {
  id: string; written: string | null; version: string | null; property: string | null; propertyPlace: Place | null;
  conditions: string[]; place: Place; versionPlace: Place | null;
}
export interface ProjectPackages { name: string; file: string; references: Reference[]; packagesConfig: { id: string; version: string }[] | null }

/** `id`: identità dell'avviso, distinta anche se gli indirizzi mostrati coincidono. */
export interface Vulnerability { severity: string; url: string; id: string }
export interface Deprecation { reasons: string[]; alternative: string | null }
/** `prereleaseOnly`: con «Pre-release» spenta il .NET SDK ha proposto solo questa pre-release (REQ-447). */
export interface Listed { id: string; requested: string | null; resolved: string | null; latest: string | null; prereleaseOnly: string | null; vulnerabilities: Vulnerability[]; deprecation: Deprecation | null }
export interface Framework { name: string; top: Listed[]; transitive: Listed[] }
/** `problems`: errori di un solo progetto .NET, che non fermano gli altri. */
export interface Listing { projects: { file: string; frameworks: Framework[] }[]; problems: { file: string; text: string }[] }
export interface Problem { feed: string; denied: boolean; reason: string }
export interface Feed { name: string; source: string; enabled: boolean; config: string | null; line: number }
export interface Feeds { feeds: Feed[]; mapping: boolean }

export type Step =
  | { kind: "phase"; name: string }
  | { kind: "listing"; listing: Listing; complete: boolean }
  | { kind: "problem"; problem: Problem }
  | { kind: "prompt"; text: string }
  | { kind: "promptEnd" };
export type NugetError =
  | { kind: "noSdk" } | { kind: "globalJson"; version: string; details: string } | { kind: "oldSdk"; version: string }
  | { kind: "restore"; reason: string; details: string } | { kind: "failed"; reason: string; details: string } | { kind: "cancelled" };
export interface Done { millis: number; cancelled: boolean }
export type Kind = "restore" | "check";

// Un progetto si riconosce dal percorso con cui è aperto (`project`); `root` è la sua cartella, per i file.
export const nugetRead = (project: string, root: string) => invoke<ProjectPackages[]>("nuget_read", { project, root });
/** `id`: numero della richiesta, per interromperla con `nugetCancel`. */
export const nugetFeeds = (project: string, root: string, id: number) => invoke<Feeds>("nuget_feeds", { project, root, id });
export const nugetCancel = (project: string, id: number) => invoke<void>("nuget_cancel", { project, id });
export function nugetRun(project: string, root: string, kind: Kind, prerelease: boolean, id: number, step: (s: Step) => void): Promise<Done> {
  const steps = new Channel<Step>();
  steps.onmessage = step;
  return invoke<Done>("nuget_run", { project, root, kind, prerelease, id, steps });
}
