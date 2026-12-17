// Prima lettura del file di una scheda.
import { type ReadError, readDoc } from "../api";
import { confirm } from "../dialogs/confirm";
import { toStash } from "../editor/editor";
import { type FileTab, fileName } from "./tab";

/** Falso se il file non si può mostrare: `say` riceve il motivo. */
export async function loadTab(t: FileTab, say: (text: string) => void, large = false): Promise<boolean> {
  try {
    const d = await readDoc(t.root, t.path, large);
    const stash = toStash(d.text);
    Object.assign(t, { loaded: true, stash, saved: stash.doc, version: d.version, format: d.format, readonly: d.readonly, note: d.note ?? undefined });
    return true;
  } catch (e) {
    const err = e as ReadError;
    if (err.kind === "large") {
      const mb = (err.size / 1048576).toFixed(1).replace(".", ",");
      const ok = await confirm({ title: `${fileName(t.path)} è molto grande (${mb} MB)`, text: "Aprirlo comunque? Sarà in sola lettura.", ok: "Apri", cancel: "Annulla" });
      return ok && loadTab(t, say, true);
    }
    say(err.kind === "binary" ? `${t.path}: file binario` : `${t.path}: ${err.kind === "io" ? err.message : String(e)}`);
    return false;
  }
}
