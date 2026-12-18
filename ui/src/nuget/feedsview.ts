// Vista «Feed» del pannello NuGet (REQ-459): i feed della configurazione NuGet del progetto nell'ordine di NuGet, con
// nome, indirizzo o cartella, «disattivato» e il nuget.config che li definisce. Nomi utente e password non compaiono.
import { span } from "../api";
import type { Feeds } from "./api";

export interface FeedsEvents {
  back: () => void;
  /** Apre il nuget.config alla riga. */
  open: (file: string, line: number) => void;
}

/** Disegna in `host` i feed, o il motivo per cui non si leggono. */
export function drawFeeds(host: HTMLElement, feeds: Feeds | string | undefined, on: FeedsEvents): void {
  const back = document.createElement("button");
  back.className = "back";
  back.textContent = "‹ Pacchetti";
  back.onclick = on.back;
  const items: HTMLElement[] = [back];
  if (feeds === undefined) items.push(span("busy", "Lettura dei feed..."));
  else if (typeof feeds === "string") items.push(span("feed-problem", feeds));
  else {
    if (feeds.mapping) items.push(span("mapping", "Mappatura delle origini attiva"));
    if (!feeds.feeds.length) items.push(span("empty", "Nessun feed"));
    for (const f of feeds.feeds) {
      const row = document.createElement("div");
      row.className = `feed${f.enabled ? "" : " off"}`;
      row.append(span("name", f.name), span("source", f.source));
      if (!f.enabled) row.append(span("state", "disattivato"));
      if (f.config) {
        const link = document.createElement("a");
        link.href = "#";
        link.className = "config";
        link.textContent = f.config;
        link.title = `${f.config}:${f.line}`;
        link.onclick = (e) => { e.preventDefault(); on.open(f.config!, f.line); };
        row.append(link);
      }
      items.push(row);
    }
  }
  host.replaceChildren(...items);
}
