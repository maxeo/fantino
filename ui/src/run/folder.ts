// «Sfoglia...» della cartella di lavoro (REQ-346): una cartella qualsiasi, partendo da quella indicata.
import { span } from "../api";
import { browseList, join, parent } from "../open/api";

/** La cartella scelta, o niente con «Annulla». */
export function pickFolder(start: string): Promise<string | undefined> {
  const dialog = document.createElement("dialog");
  dialog.className = "confirm run-folder";
  const path = span("path", start);
  const list = document.createElement("div");
  list.className = "list";
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  const button = (text: string, run: () => void, primary = false) => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = text;
    if (primary) b.className = "primary";
    b.onclick = run;
    return b;
  };
  let dir = start;
  const up = button("Su", () => { const p = parent(dir); if (p) void show(p); });
  const show = async (to: string) => {
    const items = await browseList(to).catch(() => undefined);
    if (!items) return;
    dir = to;
    path.textContent = to;
    up.disabled = !parent(to);
    list.replaceChildren(...items.filter((i) => i.dir && !i.odd).map((i) => {
      const item = span("item", i.name);
      item.onclick = () => void show(join(dir, i.name));
      return item;
    }));
  };
  buttons.append(up, button("Scegli", () => dialog.close("ok"), true), button("Annulla", () => dialog.close("")));
  dialog.append(span("title", "Cartella di lavoro"), path, list, buttons);
  document.body.append(dialog);
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      resolve(dialog.returnValue === "ok" ? dir : undefined);
      dialog.remove();
    });
    dialog.showModal();
    void show(start);
  });
}
