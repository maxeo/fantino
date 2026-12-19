// Comandi degli aggiornamenti (REQ-419 - REQ-424), in updateops.rs.
import { Channel, invoke } from "@tauri-apps/api/core";

export type Frequency = "daily" | "startup" | "weekly" | "manual";
export type UpdateChannel = "stable" | "alpha";
export type Action = "notify" | "download" | "installonclose";

export interface Info {
  version: string;
  /** Solo «installer» si aggiorna da Fantino; la versione portatile e Linux aprono la pagina della release (REQ-423). */
  kind: "installer" | "portable" | "linux";
  frequency: Frequency;
  channel: UpdateChannel;
  action: Action;
  /** Secondi dal 1970 dell'ultimo controllo riuscito. */
  lastCheck: number | null;
  /** Versione già scaricata e controllata. */
  ready: string | null;
  /** Vero se la versione scaricata si installerà alla chiusura. */
  onClose: boolean;
}

export interface Release { version: string; date: string; notes: string; page: string }
export type Outcome = { kind: "notDue" } | { kind: "current" } | { kind: "new"; release: Release };

export const updateInfo = () => invoke<Info>("update_info");
export const saveUpdates = (frequency: Frequency, channel: UpdateChannel, action: Action) =>
  invoke<Info>("update_save", { frequency, channel, action });
export const checkUpdates = (manual: boolean, startup = false) => invoke<Outcome>("update_check", { manual, startup });
export const skipVersion = (version: string) => invoke<void>("update_skip", { version });
export const armUpdate = (version: string) => invoke<void>("update_arm", { version });
export const disarmUpdate = () => invoke<void>("update_disarm");

/** Scarica e controlla il programma di installazione; `progress` riceve i byte arrivati e quelli attesi. */
export function downloadUpdate(version: string, progress: (done: number, total: number | null) => void): Promise<Info> {
  const channel = new Channel<[number, number | null]>();
  channel.onmessage = ([done, total]) => progress(done, total);
  return invoke<Info>("update_download", { version, progress: channel });
}

/** «0.0.2 alpha 3» per una alpha, come in «Informazioni su Fantino». */
export const versionName = (v: string) => v.replace(/-alpha\.(\d+)$/, " alpha $1");
