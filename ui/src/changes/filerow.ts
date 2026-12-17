// Righe dei file cambiati, uguali nella vista Modifiche, nel commit del blame e nel pannello Git.
import { type Change, span } from "../api";
import { icon } from "../explorer/icons";

/** Altezza di una riga, come in style.css. */
export const FILE_ROW = 26;
export const LABEL = { modified: "Modificato", added: "Nuovo", deleted: "Eliminato", renamed: "Rinominato", conflict: "In conflitto" };

/** Righe aggiunte e tolte, o «binario»: uguali nella vista Modifiche e nell'albero. */
export const counts = (added: number | null, removed: number | null) =>
  added === null ? [span("dir", "binario")] : [span("plus", `+${added}`), span("minus", `-${removed}`)];

/** Riga di un file cambiato in un commit. */
export function commitFileRow(c: Change, selected: boolean): HTMLElement {
  const row = document.createElement("div");
  row.className = `change ${c.kind}${selected ? " sel" : ""}`;
  const at = c.path.lastIndexOf("/");
  row.title = `${LABEL[c.kind]}: ${c.oldPath ? `${c.oldPath} → ` : ""}${c.path}`;
  row.style.paddingLeft = "10px";
  row.append(icon("file", c.path), span("name", c.path.slice(at + 1)), span("dir", c.path.slice(0, Math.max(at, 0))), ...counts(c.added, c.removed));
  return row;
}
