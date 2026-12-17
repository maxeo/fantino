// Righe scelte nell'albero: una, o più insieme con Ctrl e Maiusc (REQ-426).

/** Solo file e cartelle si scelgono insieme: non la radice, i progetti .NET e le cartelle di soluzione. */
const several = (key: string) => /^(?:file|dir):/.test(key);

export class Picks {
  private now = "";
  /** Tutte le righe scelte, se sono più di una. */
  private keys = new Set<string>();
  /** Riga da cui parte un intervallo. */
  anchor = "";

  /** Riga attiva. */
  get active(): string {
    return this.now;
  }

  /** Una scelta semplice toglie le altre. */
  set active(key: string) {
    this.now = this.anchor = key;
    this.keys = new Set();
  }

  get many(): boolean {
    return this.keys.size > 0;
  }

  has(key: string): boolean {
    return key === this.now || this.keys.has(key);
  }

  /** Percorsi scelti, se `key` è tra più righe scelte. */
  paths(key: string): string[] | undefined {
    return this.keys.has(key) ? [...this.keys].map((k) => k.slice(k.indexOf(":") + 1)) : undefined;
  }

  /** Aggiunge o toglie una riga. */
  toggle(key: string): void {
    if (!several(key)) return;
    const keys = new Set(this.many ? this.keys : [this.now].filter(several));
    if (!keys.delete(key)) keys.add(key);
    if (keys.size) this.set(keys, keys.has(key) ? key : [...keys].pop()!, key);
  }

  /** Righe di un intervallo che finisce in `active`; una riga che non si sceglie insieme ad altre resta da sola. */
  range(keys: string[], active: string): void {
    if (!several(active)) this.active = active;
    else this.set(new Set(keys.filter(several)), active, this.anchor);
  }

  /** Percorsi di file e cartelle scelti, con le loro chiavi. */
  get all(): [string, string][] {
    return (this.many ? [...this.keys] : [this.now]).filter((k) => several(k)).map((k) => [k, k.slice(k.indexOf(":") + 1)]);
  }

  /** Toglie gli elementi eliminati. */
  drop(gone: string[]): void {
    const keys = new Set([...this.keys].filter((k) => !gone.includes(k)));
    const active = gone.includes(this.now) ? [...keys].pop() ?? "" : this.now;
    if (this.many) this.set(keys, active, gone.includes(this.anchor) ? active : this.anchor);
    else this.active = active;
  }

  private set(keys: Set<string>, active: string, anchor: string): void {
    this.now = active;
    this.anchor = anchor;
    this.keys = keys.size > 1 ? keys : new Set();
  }
}
