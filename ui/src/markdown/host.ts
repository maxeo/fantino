// Parte sempre caricata dell'anteprima Markdown: riconosce le schede .md e carica il resto alla prima che compare.
import { type EditorView, ViewPlugin } from "@codemirror/view";
import { searchPanelOpen } from "@codemirror/search";
import { addFileExtension } from "../editor/editor";
import type { FileTab, Tab } from "../files/tab";
import type { Preview } from "./preview";

export interface PreviewEvents {
  /** Apre un file del progetto in una scheda (REQ-125). */
  open: (path: string) => void;
  status: (text: string) => void;
}

export const isMarkdown = (path: string) => path.toLowerCase().endsWith(".md");

/** Editor del file .md mostrato, con il percorso del file. */
let mounted: { view: EditorView; path: string } | undefined;
let wanted: Tab | undefined;
let loading: Promise<Preview> | undefined;
let preview: Preview | undefined;
let events: PreviewEvents = { open: () => {}, status: () => {} };

addFileExtension((path) => isMarkdown(path)
  ? ViewPlugin.define((view) => {
    mounted = { view, path };
    return {
      update: (u) => {
        if (u.docChanged) preview?.changed(view);
        if (searchPanelOpen(u.startState) && !searchPanelOpen(u.state)) {
          queueMicrotask(() => { if (mounted?.view === view) preview?.find(false); });
        }
      },
      destroy: () => {
        if (mounted?.view === view) mounted = undefined;
        preview?.detach(view);
      },
    };
  })
  : []);

export function setupMarkdown(on: PreviewEvents): void {
  events = on;
}

/** Cambia la scheda mostrata: per un file .md compaiono i pulsanti delle modalità e l'anteprima. */
export function markdownShown(t: Tab | undefined): void {
  wanted = t;
  const m = mounted;
  if (t?.kind !== "file" || !isMarkdown(t.path) || !m || m.path !== t.path) {
    preview?.hide();
    return;
  }
  loading ??= import("./preview").then((p) => (preview = new p.Preview(events)));
  void loading.then((p) => {
    if (wanted === t && mounted === m) p.show(t as FileTab, m.view);
  });
}

/** Il pannello di ricerca è nell'editor, che deve essere visibile finché si cerca. */
export function markdownFind(): void {
  preview?.find(true);
}

/** I file sono cambiati su disco: le immagini si rileggono al prossimo aggiornamento. */
export function markdownDiskChanged(): void {
  preview?.invalidateImages();
}
