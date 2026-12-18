// Altezza del pannello Git e larghezza del dettaglio, trascinando i bordi (REQ-261, REQ-262). Valgono per tutti i
// progetti e restano riaprendo Fantino; i minimi sono in style.css. L'altezza è la stessa per tutti i pannelli in basso
// (REQ-326): sta nell'area che li contiene.
export const START = 300;

/** Bordo che cambia la misura `name`, scritta in `target`; `size` la calcola dal puntatore. */
export function edge(target: HTMLElement, handle: HTMLElement, name: string, start: number, size: (e: PointerEvent) => number): void {
  const key = `cronologia-${name}`;
  const set = (n: number) => target.style.setProperty(`--${name}`, `${Math.round(n)}px`);
  set(Number(localStorage.getItem(key)) || start);
  handle.onpointerdown = (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    handle.setPointerCapture(e.pointerId);
    handle.classList.add("drag");
    let last: number | undefined;
    const move = (m: PointerEvent) => set((last = size(m)));
    const up = () => {
      handle.classList.remove("drag");
      handle.removeEventListener("pointermove", move);
      if (last !== undefined) localStorage.setItem(key, String(Math.round(last)));
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("lostpointercapture", up, { once: true });
  };
  handle.ondblclick = () => {
    set(start);
    localStorage.setItem(key, String(start));
  };
}

export const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(n, Math.max(min, max)));

export function layout(panel: HTMLElement): void {
  const box = () => panel.getBoundingClientRect();
  const work = () => panel.parentElement!.getBoundingClientRect();
  edge(panel.parentElement!, panel.querySelector(".edge-top")!, "altezza", START, (e) => clamp(work().bottom - e.clientY, 120, work().height - 150));
  edge(panel, panel.querySelector(".edge-side")!, "dettaglio", 420, (e) => clamp(box().right - e.clientX, 200, box().width - 250));
}
