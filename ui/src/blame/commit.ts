// Finestra sopra il programma con i file cambiati in un commit, con lo stesso aspetto della vista Modifiche; un clic su un
// file mostra il confronto con la versione precedente al commit (REQ-132).
import { type Change, type Commit, commitFiles, commitTexts, span } from "../api";
import { LABEL, counts } from "../changes/list";
import { Viewer } from "../editor/viewer";
import { icon } from "../explorer/icons";
import { Rows } from "../explorer/rows";
import { dayTime } from "./column";

/** Altezza di una riga, come nella vista Modifiche. */
const ROW = 26;

function part(tag: string, className: string, text = ""): HTMLElement {
  const e = document.createElement(tag);
  e.className = className;
  e.textContent = text;
  return e;
}

export async function showCommit(root: string, c: Commit): Promise<void> {
  const dialog = part("dialog", "commit") as HTMLDialogElement;
  const close = part("button", "x", "×");
  close.title = "Chiudi (Esc)";
  close.onclick = () => dialog.close();
  const head = part("div", "head");
  head.append(part("code", "hash", c.hash.slice(0, 8)), part("span", "author", c.author), part("span", "when", dayTime(c)), close);
  const info = part("div", "info", "Caricamento...");
  const list = part("div", "list");
  const diff = part("div", "diff");
  const note = part("div", "note", "Fai clic su un file per vedere le differenze rispetto alla versione precedente al commit");
  diff.append(note);
  dialog.append(head, part("div", "message", c.message), info, list, diff);
  document.body.append(dialog);

  let viewer: Viewer | undefined;
  let selected: Change | undefined;
  let request = 0;
  const rows = new Rows<Change>(list, ROW, (ch) => {
    const row = part("div", `change ${ch.kind}${ch === selected ? " sel" : ""}`);
    const at = ch.path.lastIndexOf("/");
    row.title = `${LABEL[ch.kind]}: ${ch.oldPath ? `${ch.oldPath} → ` : ""}${ch.path}`;
    row.style.paddingLeft = "10px";
    row.append(icon("file", ch.path), span("name", ch.path.slice(at + 1)), span("dir", ch.path.slice(0, Math.max(at, 0))), ...counts(ch.added, ch.removed));
    row.onclick = () => void choose(ch);
    return row;
  });

  async function choose(ch: Change): Promise<void> {
    selected = ch;
    rows.redraw();
    const id = ++request;
    const say = (text: string) => {
      viewer?.destroy();
      viewer = undefined;
      note.textContent = text;
      diff.replaceChildren(note);
    };
    if (ch.added === null) return say(`${ch.path}: file binario`);
    try {
      const [before, after] = await commitTexts(root, c.hash, ch);
      if (id !== request || !dialog.open) return;
      if (!viewer) {
        diff.replaceChildren();
        viewer = new Viewer(diff);
      }
      viewer.diff(ch.path, after, before);
    } catch (e) {
      if (id === request) say(`${ch.path}: ${e}`);
    }
  }

  dialog.addEventListener("close", () => {
    request++;
    viewer?.destroy();
    dialog.remove();
  });
  dialog.showModal();
  close.focus();
  try {
    const files = await commitFiles(root, c.hash);
    if (!dialog.open) return;
    info.textContent = files.length === 1 ? "1 file cambiato" : `${files.length} file cambiati`;
    rows.set(files, 0, files.length ? undefined : part("span", "empty", "Nessun file cambiato in questo progetto"));
  } catch (e) {
    if (dialog.open) info.textContent = String(e);
  }
}
