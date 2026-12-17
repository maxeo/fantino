// Elenco a righe di altezza fissa: nella pagina ci sono solo le righe visibili e poche altre attorno,
// perché migliaia di righe (albero tutto aperto, filtro, modifiche) costerebbero decine di MB.

/** Righe pronte sopra e sotto quelle visibili, almeno: di solito sono quante ne stanno nella vista. */
const AROUND = 10;

export class Rows<T> {
  private box = document.createElement("div");
  private items: T[] = [];
  private shown = new Map<number, HTMLElement>();
  /** Righe ancora nella pagina ma da riempire di nuovo. */
  private free: HTMLElement[] = [];
  private from = 0;
  private to = 0;
  /** Ultima posizione di scorrimento mentre l'elenco era mostrato. */
  top = 0;

  /** `make`: crea l'elemento della riga `i`. Con `reuse` riceve, se c'è, una riga uscita dalla finestra da riempire di
   * nuovo: un elenco scorso a lungo non lascia migliaia di elementi da liberare. Più elenchi possono alternarsi nello
   * stesso contenitore. */
  constructor(private host: HTMLElement, readonly height: number, private make: (item: T, i: number, old?: HTMLElement) => HTMLElement, private reuse = false) {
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
    this.clear();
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
    this.release(() => true);
    this.from = this.to = 0;
    this.draw();
  }

  private clear(): void {
    this.from = this.to = 0;
    this.shown.clear();
    this.free = [];
    this.box.replaceChildren();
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

  /** Righe disegnate, anche fuori vista: dalla prima compresa all'ultima esclusa. */
  get window(): [number, number] {
    return [this.from, this.to];
  }

  /** Ricrea solo le righe disegnate tra `from` e `to`, per esempio quando arrivano i loro dati. */
  refresh(from: number, to: number): void {
    this.release((i) => i >= from && i < to);
    this.fill();
  }

  /** Sposta la finestra disegnata solo quando la vista si avvicina a un suo bordo: scorrendo poco non si crea nulla. */
  private draw(): void {
    if (!this.attached) return;
    const { scrollTop, clientHeight } = this.host;
    const first = Math.floor(scrollTop / this.height);
    const last = Math.ceil((scrollTop + clientHeight) / this.height);
    const n = this.items.length;
    const around = Math.max(AROUND, last - first);
    const near = around / 2;
    if (this.to > this.from && this.to <= n && (this.from === 0 || first - this.from >= near) && (this.to === n || this.to - last >= near)) return;
    this.from = Math.max(0, Math.min(first, n) - around);
    this.to = Math.min(n, last + around);
    this.release((i) => i < this.from || i >= this.to);
    this.fill();
  }

  private release(leaves: (i: number) => boolean): void {
    for (const [i, row] of this.shown) {
      if (!leaves(i)) continue;
      this.shown.delete(i);
      if (this.reuse) this.free.push(row);
      else row.remove();
    }
  }

  private fill(): void {
    for (let i = this.from; i < this.to; i++) {
      if (this.shown.has(i)) continue;
      const row = this.make(this.items[i], i, this.free.pop());
      row.style.top = `${i * this.height}px`;
      this.shown.set(i, row);
      if (!row.parentElement) this.box.append(row);
    }
    for (const row of this.free) row.remove();
    this.free = [];
  }
}
