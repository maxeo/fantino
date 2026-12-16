// Lanci successivi di Fantino (REQ-39). La finestra è già stata portata in primo piano; le richieste si eseguono
// una alla volta e solo quando non c'è una conferma aperta, così non si perde testo e non si saltano i controlli.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Progetto da aprire, o messaggio per la barra di stato (REQ-37, REQ-38); vale anche per l'avvio.
 * `asked`: percorso chiesto che non si può aprire, la cui scheda può avere testo non salvato (REQ-30). */
export interface Launch { path: string | null; warning: string | null; asked: string | null }

const busy = () => document.body.inert || !!document.querySelector("dialog.confirm[open]");
const sleep = (ms: number) => new Promise((ok) => setTimeout(ok, ms));

export async function setupRequests(run: (l: Launch) => Promise<void>): Promise<void> {
  let queue = Promise.resolve();
  const drain = () => {
    queue = queue.then(async () => {
      for (const l of await invoke<Launch[]>("take_requests")) {
        while (busy()) await sleep(150);
        await run(l).catch(() => {});
      }
    }).catch(() => {});
  };
  await listen("open-request", drain);
  // Le richieste arrivate mentre la finestra partiva aspettano qui.
  drain();
}
