// Elenco a righe di altezza fissa: nella pagina ci sono solo le righe visibili e poche altre attorno,
// perché migliaia di righe (albero tutto aperto, filtro, modifiche) costerebbero decine di MB.

/** Righe pronte sopra e sotto quelle visibili. */
const AROUND = 10;

export class Rows<T> {
  private box = document.createElement("div");
  private items: T[] = [];
  private shown = new Map<number, HTMLElement>();
  /** Ultima posizione di scorrimento mentre l'elenco era mostrato. */
  top = 0;

  /** `make`: crea l'elemento della riga `i`. Più elenchi possono alternarsi nello stesso contenitore. */
  constructor(private host: HTMLElement, readonly height: number, private make: (item: T, i: number) => HTMLElement) {
    this.box.className = "rows";
    host.addEventListener("scroll", () => {
      if (!this.attached || !host.clientHeight) return;
      this.top = host.scrollTop;
      this.draw();
    });
    // Tornando visibile (colonna riaperta) il contenitore riprende la posizione di prima.
    new ResizeObserver(() => {
      if (this.attached && host.clientHeight && host.scrollTop !== this.top) host.scrollTop = this.top;
      this.draw();
    }).observe(host);
  }

  get attached(): boolean {
    return this.box.parentElement === this.host;
  }

  get length(): number {
    return this.items.length;
  }

  item(i: number): T | undefined {
    return this.items[i];
  }

  /** Sostituisce le righe; `message` compare al posto dell'elenco vuoto. */
  set(items: T[], top = this.top, message?: HTMLElement): void {
    this.items = items;
    this.shown.clear();
    this.box.replaceChildren();
    this.box.style.height = `${items.length * this.height}px`;
    this.host.replaceChildren(...(message ? [message] : []), this.box);
    this.host.scrollTop = top;
    // Con la colonna chiusa il contenitore non scorre: si tiene la posizione chiesta.
    this.top = this.host.clientHeight ? this.host.scrollTop : top;
    this.draw();
  }

  /** Cambia quante sono le righe senza ricreare quelle mostrate, per un elenco che si allunga. */
  resize(n: number): void {
    this.items.length = n;
    this.box.style.height = `${n * this.height}px`;
    this.draw();
  }

  /** Ricrea le righe presenti, per esempio quando cambia la riga scelta. */
  redraw(): void {
    this.shown.clear();
    this.box.replaceChildren();
    this.draw();
  }

  /** Porta in vista la riga `i`: al centro con `center`, altrimenti scorrendo il minimo. */
  reveal(i: number, center: boolean): void {
    const { scrollTop, clientHeight } = this.host;
    const at = i * this.height;
    if (at >= scrollTop && at + this.height <= scrollTop + clientHeight) return;
    if (center) this.host.scrollTop = at - (clientHeight - this.height) / 2;
    else this.host.scrollTop = at < scrollTop ? at : at + this.height - clientHeight;
    this.top = this.host.scrollTop;
    this.draw();
  }

  private draw(): void {
    if (!this.attached) return;
    const { scrollTop, clientHeight } = this.host;
    const from = Math.max(0, Math.floor(scrollTop / this.height) - AROUND);
    const to = Math.min(this.items.length, Math.ceil((scrollTop + clientHeight) / this.height) + AROUND);
    for (const [i, row] of this.shown) {
      if (i >= from && i < to) continue;
      row.remove();
      this.shown.delete(i);
    }
    for (let i = from; i < to; i++) {
      if (this.shown.has(i)) continue;
      const row = this.make(this.items[i], i);
      row.style.top = `${i * this.height}px`;
      this.shown.set(i, row);
      this.box.append(row);
    }
  }
}
