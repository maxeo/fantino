// Bordo trascinabile tra la colonna di sinistra e l'area dei file.
import { el } from "../api";

const KEY = "colonna";
const START = 390;
const MIN = 200;
/** Spazio minimo per l'area dei file. */
const FILES_MIN = 300;

export function setupColumn(): void {
  const main = document.querySelector("main")!;
  const edge = el("splitter");
  const set = (w: number) => main.style.setProperty("--column", `${Math.round(w)}px`);
  set(Number(localStorage.getItem(KEY)) || START);
  edge.onpointerdown = (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    edge.setPointerCapture(e.pointerId);
    edge.classList.add("drag");
    const left = main.getBoundingClientRect().left;
    let width = el("tree").parentElement!.getBoundingClientRect().width;
    const move = (m: PointerEvent) => {
      width = Math.max(MIN, Math.min(m.clientX - left, main.clientWidth - FILES_MIN));
      set(width);
    };
    const up = () => {
      edge.classList.remove("drag");
      edge.removeEventListener("pointermove", move);
      localStorage.setItem(KEY, String(Math.round(width)));
    };
    edge.addEventListener("pointermove", move);
    edge.addEventListener("pointerup", up, { once: true });
    edge.addEventListener("lostpointercapture", up, { once: true });
  };
  edge.ondblclick = () => {
    set(START);
    localStorage.setItem(KEY, String(START));
  };
}
