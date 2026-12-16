// Colonna di sinistra: bordo trascinabile e apertura o chiusura, uguali per tutti i progetti.
import { el } from "../api";

const KEY = "colonna";
const CLOSED = "colonna-chiusa";
const START = 390;
const MIN = 200;
/** Spazio minimo per l'area dei file. */
const FILES_MIN = 300;

const main = () => document.querySelector("main")!;

export function setupColumn(): void {
  const edge = el("splitter");
  const aside = document.querySelector("aside")!;
  const set = (w: number) => main().style.setProperty("--column", `${Math.round(w)}px`);
  set(Number(localStorage.getItem(KEY)) || START);
  main().classList.toggle("closed", localStorage.getItem(CLOSED) === "1");
  edge.onpointerdown = (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    edge.setPointerCapture(e.pointerId);
    edge.classList.add("drag");
    // La colonna comincia dopo la striscia dei pannelli.
    const left = aside.getBoundingClientRect().left;
    const right = main().getBoundingClientRect().right;
    let width = aside.getBoundingClientRect().width;
    const move = (m: PointerEvent) => {
      width = Math.max(MIN, Math.min(m.clientX - left, right - FILES_MIN - left));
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

export function columnOpen(): boolean {
  return !main().classList.contains("closed");
}

/** Chiusa, l'area dei file occupa tutto lo spazio; riaperta, torna la larghezza di prima. */
export function setColumnOpen(open: boolean): void {
  main().classList.toggle("closed", !open);
  localStorage.setItem(CLOSED, open ? "0" : "1");
}
