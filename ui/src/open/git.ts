// Repository Git attorno alla cartella scelta (REQ-17): si propone di aprire tutto il repository o uno di quelli che contiene.
import { span } from "../api";
import { choose } from "../dialogs/confirm";
import { type Around, nameOf, steps } from "./api";

/** Cartella da aprire al posto di `dir`, o niente se l'utente annulla. `file`: si apre anche un file di `dir`, quindi i
 * repository nelle sottocartelle non c'entrano. */
export async function chooseFolder(dir: string, file: boolean, { above, below }: Around): Promise<string | undefined> {
  if (above) {
    const answer = await choose({
      title: `${nameOf(dir)} fa parte del repository Git ${nameOf(above)}. Aprire tutto il repository?`,
      text: above, ok: "Apri il repository", other: "Apri solo la cartella", primary: true,
    });
    return answer === "ok" ? above : answer === "other" ? dir : undefined;
  }
  return below.length && !file ? pick(dir, below) : dir;
}

/** «In <cartella> ci sono <N> repository Git»: il primo è già scelto. */
function pick(dir: string, below: string[]): Promise<string | undefined> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm repositories";
  const list = document.createElement("div");
  list.className = "list";
  list.tabIndex = 0;
  let at = 0;
  const select = (i: number) => {
    at = Math.max(0, Math.min(i, items.length - 1));
    items.forEach((x, k) => x.classList.toggle("sel", k === at));
    items[at].scrollIntoView({ block: "nearest" });
  };
  const items = below.map((path, i) => {
    const item = span("item", steps(dir, path)?.join("/") ?? path);
    item.title = path;
    item.onclick = () => select(i);
    item.ondblclick = () => dialog.close("ok");
    return item;
  });
  list.append(...items);
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  for (const [text, value] of [["Apri il repository", "ok"], ["Apri la cartella", "folder"], ["Annulla", ""]]) {
    const b = document.createElement("button");
    b.textContent = text;
    if (value === "ok") b.className = "primary";
    b.onclick = () => dialog.close(value);
    buttons.append(b);
  }
  const many = below.length === 1 ? "c'è un repository Git" : `ci sono ${below.length} repository Git`;
  dialog.append(span("title", `In ${nameOf(dir)} ${many}`), list, buttons);
  list.onkeydown = (e) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) select(at + step);
    else if (e.key === "Enter") dialog.close("ok");
    else return;
    e.preventDefault();
  };
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      resolve(dialog.returnValue === "ok" ? below[at] : dialog.returnValue === "folder" ? dir : undefined);
      dialog.remove();
    });
    dialog.showModal();
    select(0);
    list.focus();
  });
}
