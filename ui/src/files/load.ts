// Prima lettura del file di una scheda.
import { type ReadError, fileStamp, readDoc } from "../api";
import { confirm } from "../dialogs/confirm";
import { type Editor, toStash } from "../editor/editor";
import { type FileTab, fileName } from "./tab";

/** Motivo di una scheda con le informazioni di un file binario. */
export const BINARY = "file binario";

/** File che un agente o una tappa stanno per aprire, per percorso completo: la prima lettura resta nel progetto. */
const confining = new Set<string>();
export function confineNext(root: string, path: string): void {
  confining.add(`${root}\n${path}`);
}

/** Falso se il file non si può mostrare: `say` riceve il motivo. Un file binario o che non si riesce a leggere si apre
 * comunque, con le sue informazioni al posto del testo (REQ-103). */
export async function loadTab(t: FileTab, say: (text: string) => void, large = false): Promise<boolean> {
  if (confining.delete(`${t.root}\n${t.path}`)) t.confined = true;
  try {
    const d = await readDoc(t.root, t.path, large, !!t.confined);
    const stash = toStash(d.text);
    Object.assign(t, { loaded: true, stash, saved: stash.doc, version: d.version, format: d.format, readonly: d.readonly, note: d.note ?? undefined, binary: undefined, real: d.real });
    return true;
  } catch (e) {
    const err = e as ReadError;
    if (err.kind === "large") {
      const mb = (err.size / 1048576).toFixed(1).replace(".", ",");
      const ok = await confirm({ title: `${fileName(t.path)} è molto grande (${mb} MB)`, text: "Aprirlo comunque? Sarà in sola lettura.", ok: "Apri", cancel: "Annulla" });
      return ok && loadTab(t, say, true);
    }
    if (err.kind === "binary" || err.kind === "unreadable") {
      // La versione serve ad accorgersi che il file è cambiato su disco.
      const version = (await fileStamp(t.root, t.path).catch(() => null)) ?? "";
      Object.assign(t, { loaded: true, readonly: true, version, binary: err.kind === "binary" ? BINARY : err.message });
      return true;
    }
    say(`${t.path}: ${err.kind === "io" ? err.message : String(e)}`);
    return false;
  }
}

/** Mostra la scheda: il suo testo nell'editor o, per un file binario, le sue informazioni. */
export function mountFile(editor: Editor, t: FileTab): void {
  if (t.binary) {
    editor.showInfo([{ root: t.root, path: t.path, reason: t.binary }]);
    return;
  }
  editor.showFile(t.path, t.stash!, t.readonly || !!t.missing, t.scroll);
  Object.assign(t, { live: true, stash: undefined });
}
