// Progetto da aprire all'avvio e progetti indicati da lanci successivi (REQ-33 - REQ-39).
import { invoke } from "@tauri-apps/api/core";
import { showEmpty } from "./empty";
import { type Launch, setupRequests } from "./requests";

interface Host {
  open: (path: string) => Promise<void>;
  /** Vero se un progetto è aperto. */
  opened: () => boolean;
  pick: (command: "pick_solution" | "pick_folder") => void;
  /** Percorso della scheda rimasta aperta per un progetto che non esiste più. */
  kept: (asked: string) => string | undefined;
  status: (text: string) => void;
}

export async function launch(on: Host): Promise<void> {
  // REQ-33 - REQ-38: progetto indicato, recente più nuovo o nessun progetto; il messaggio resta nella barra di stato.
  const start = await invoke<Launch>("start");
  if (start.path) await on.open(start.path);
  if (!on.opened()) showEmpty({ pickSolution: () => on.pick("pick_solution"), pickFolder: () => on.pick("pick_folder") });
  if (start.warning) on.status(start.warning);
  // REQ-39: progetti indicati da lanci successivi, nella stessa finestra.
  await setupRequests(async (l) => {
    const kept = !l.path && l.asked ? on.kept(l.asked) : undefined;
    if (kept) return on.open(kept);
    if (l.path) await on.open(l.path);
    if (l.warning) on.status(l.warning);
  });
}
