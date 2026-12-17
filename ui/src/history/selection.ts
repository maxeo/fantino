// «Mostra cronologia della selezione» nel menu del testo di un file (REQ-425).
import type { Files } from "../files/session";
import { setTextItems } from "../menu/clipboard";
import type { HistoryPanel } from "./panel";

/** `root`: progetto attivo, assente se non c'è o se non esiste più su disco. */
export function setupSelection(files: Files, history: HistoryPanel, root: () => string | undefined): void {
  setTextItems((view) => {
    const t = files.active;
    if (t?.kind !== "file" || files.view !== view || t.root !== root()) return [];
    const { doc, selection: { main } } = view.state;
    // Una riga di cui è scelto solo l'inizio non conta.
    const lines = main.empty ? undefined : [main.from, main.to - 1].map((at) => doc.lineAt(at).number) as [number, number];
    return history.textItems(t.path, lines);
  });
}
