// Operazioni Git eseguite da Fantino: commit, fetch, pull e push. Le richieste di password arrivano come eventi.
import { Channel, invoke } from "@tauri-apps/api/core";
import type { Change, GitError } from "../api";

/** File scelto per il commit; `stamp` con la versione per i file appena salvati da Fantino. */
export interface Pick { path: string; oldPath: string | null; kind: Change["kind"]; stamp: string | null }
export interface Committed { hash: string; changed: string[]; index: string | null }
export type CommitError =
  | { kind: "changed"; files: string[] }
  | { kind: "identity"; name: string; email: string }
  | { kind: "locked" }
  | { kind: "operation"; name: string }
  | { kind: "hook"; details: string }
  | { kind: "moved" }
  | { kind: "failed"; message: string; details: string };

export interface PushLine { hash: string; author: string; time: number; subject: string }
export interface Plan {
  head: string; destination: string; branch: string; remote: string; target: string; new: boolean; link: boolean; choose: boolean; remotes: string[];
  commits: PushLine[]; total: number; behind: number;
}
export type PushError =
  | { kind: "noRemotes" } | { kind: "detached" } | { kind: "cancelled" } | { kind: "locked" }
  | { kind: "operation"; name: string }
  | { kind: "behind"; details: string }
  | { kind: "rejected"; reason: string; details: string }
  | { kind: "unreachable"; reason: string; details: string }
  | { kind: "denied"; details: string }
  | { kind: "failed"; message: string; details: string };

export interface Fetched { behind: number; news: boolean; failed: PullError[] }
export interface Pulled { received: number; files: number; merge: boolean }
export type PullError =
  | { kind: "noRemotes" } | { kind: "detached" } | { kind: "cancelled" } | { kind: "locked" } | { kind: "moved" }
  | { kind: "noUpstream"; branch: string }
  | { kind: "gone"; upstream: string }
  | { kind: "operation"; name: string }
  | { kind: "unreachable"; remote: string; reason: string; details: string }
  | { kind: "denied"; remote: string; details: string }
  | { kind: "touched"; files: string[] }
  | { kind: "conflict"; files: string[] }
  | { kind: "oldGit"; version: string }
  | { kind: "identity"; name: string; email: string }
  | { kind: "failed"; message: string; details: string };
/** Avanzamento del pull: percentuale del download, poi l'aggiornamento dei file. */
export type PullStep = { percent: number } | "merging";

export interface Branches {
  /** Vuoto con HEAD staccato. */
  current: string;
  locals: { name: string; upstream: string | null; ahead: number; behind: number }[];
  remotes: string[];
}
export type Target = { kind: "local" | "remote"; name: string };
export interface Switched { name: string; created: boolean; behind: number; kept: boolean }
export type BranchError =
  | { kind: "operation"; name: string } | { kind: "locked" } | { kind: "moved" } | { kind: "invalid" }
  | { kind: "touched"; files: string[] }
  | { kind: "notLinked"; name: string; remote: string }
  | { kind: "orphans"; head: string; commits: PushLine[]; total: number }
  | { kind: "elsewhere"; name: string; path: string }
  | { kind: "exists"; name: string }
  | { kind: "failed"; message: string; details: string };

export type DiscardError =
  | { kind: "changed" } | { kind: "noTrash" } | { kind: "locked" }
  | { kind: "operation"; name: string }
  | { kind: "failed"; message: string; details: string };

/** Domanda di Git per la finestra «Git chiede una risposta» (REQ-202). */
export interface Prompt { id: number; root: string; project: string; text: string; hidden: boolean }

export const gitCommit = (root: string, project: string, branch: string, message: string, files: Pick[]) =>
  invoke<Committed>("git_commit", { root, project, branch, message, files });
export const setIdentity = (root: string, name: string, email: string) => invoke<void>("git_set_identity", { root, name, email });
export const pushPlan = (root: string, remote: string | null) => invoke<Plan>("git_push_plan", { root, remote });
export const gitCancel = (root: string) => invoke<void>("git_cancel", { root });
export const gitAnswer = (id: number, answer: string | null) => invoke<void>("git_answer", { id, answer });

export function gitPush(root: string, project: string, plan: Plan, progress: (percent: number) => void): Promise<void> {
  const channel = new Channel<number>();
  channel.onmessage = progress;
  return invoke<void>("git_push", { root, project, plan, progress: channel });
}

export function gitFetch(root: string, project: string, progress: (percent: number) => void): Promise<Fetched> {
  const channel = new Channel<number>();
  channel.onmessage = progress;
  return invoke<Fetched>("git_fetch", { root, project, progress: channel });
}

export function gitPull(root: string, project: string, step: (s: PullStep) => void): Promise<Pulled> {
  const channel = new Channel<PullStep>();
  channel.onmessage = step;
  return invoke<Pulled>("git_pull", { root, project, progress: channel });
}

/** `sync`: anche branch remoti collegati e numeri, più lenti da leggere. */
export const gitBranches = (root: string, sync: boolean) => invoke<Branches>("git_branches", { root, sync });
export const gitSwitch = (root: string, project: string, target: Target, leave: string | null) =>
  invoke<Switched>("git_switch", { root, project, target, leave });
export const gitNewBranch = (root: string, project: string, name: string, go: boolean) =>
  invoke<void>("git_new_branch", { root, project, name, switch: go });

type Seen = Change & { head: string; entries: string; content: string };
export const gitDiscardPlan = (root: string, path: string) => invoke<Seen>("git_discard_plan", { root, path });

/** `permanent`: il Cestino non c'è e l'utente ha confermato di eliminare per sempre un file nuovo. */
export const gitDiscard = (root: string, project: string, file: Seen, permanent: boolean) =>
  invoke<void>("git_discard", { root, project, file, permanent });

/** Testo della barra e dei suggerimenti di REQ-198. */
export const operationText = (name: string) =>
  `Nel repository è in corso un ${name} iniziato da un altro programma: completalo o annullalo con quel programma`;

/** Messaggio comune ai comandi Git di un progetto occupato (REQ-192). */
export const BUSY = "È in corso un'operazione Git";
export const LOCKED = "Un altro programma sta usando il repository Git: riprova tra qualche secondo";

/** Perché lo stato Git non si legge (REQ-200). */
export function gitMessage(e: unknown): string {
  const g = e as GitError;
  if (g?.kind === "missing") return "Git non è installato o non si trova";
  if (g?.kind === "notRepo") return "Il progetto non è sotto Git";
  return g?.kind === "failed" ? g.message : String(e);
}
