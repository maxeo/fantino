// Menu del clic destro. Il menu del motore web non compare mai; ogni zona aggiunge le sue voci con `addMenu`.

export interface MenuItem {
  label: string;
  /** Scorciatoia scritta a destra. */
  keys?: string;
  disabled?: boolean;
  /** Riga di separazione prima della voce. */
  separator?: boolean;
  run: () => void;
}

/** Voci per l'elemento cliccato, o `undefined` se la zona non è sua. */
export type MenuProvider = (target: Element, e: MouseEvent) => MenuItem[] | undefined;

const providers: MenuProvider[] = [];
let menu: HTMLElement | undefined;
/** Pulsante che ha aperto il menu: un nuovo clic lo richiude. */
let owner: Element | undefined;

/** Il primo fornitore che risponde decide il menu; nelle altre zone non compare nulla. */
export function addMenu(provider: MenuProvider): void {
  providers.push(provider);
}

/** Menu aperto da un pulsante, per esempio il pulsante menu in alto a sinistra: un nuovo clic sul pulsante lo chiude. */
export function toggleMenu(button: Element, items: () => MenuItem[]): void {
  if (owner === button && menu?.matches(":popover-open")) return hide();
  const r = button.getBoundingClientRect();
  show(items(), r.left, r.bottom + 2);
  owner = button;
  if (button.matches(":focus-visible")) menu?.querySelector<HTMLButtonElement>("button:enabled")?.focus();
}

function show(items: MenuItem[], x: number, y: number): void {
  owner = undefined;
  if (!menu) {
    menu = document.createElement("div");
    menu.id = "menu";
    // Non "auto": su Linux il menu si apre premendo il tasto destro e si richiuderebbe al rilascio.
    menu.popover = "manual";
    document.body.append(menu);
  }
  const m = menu;
  const host = document.querySelector("dialog[open]:modal") ?? document.body;
  if (m.parentElement !== host) host.append(m);
  m.replaceChildren(...items.map((i) => {
    const b = document.createElement("button");
    b.className = i.separator ? "sep" : "";
    b.disabled = !!i.disabled;
    const label = document.createElement("span");
    label.textContent = i.label;
    const keys = document.createElement("span");
    keys.className = "keys";
    keys.textContent = i.keys ?? "";
    b.append(label, keys);
    // Il clic non toglie lo stato attivo al testo su cui si lavora.
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => { m.hidePopover(); i.run(); };
    return b;
  }));
  m.showPopover();
  const r = m.getBoundingClientRect();
  m.style.left = `${Math.max(0, Math.min(x, innerWidth - r.width - 4))}px`;
  m.style.top = `${Math.max(0, y + r.height > innerHeight ? y - r.height : y)}px`;
}

function hide(): void {
  if (menu?.matches(":popover-open")) menu.hidePopover();
}

// Il menu si chiude con un clic fuori, con Esc e quando la finestra non è più attiva.
document.addEventListener("pointerdown", (e) => {
  const t = e.target as Node;
  if (!menu?.contains(t) && !owner?.contains(t)) hide();
}, true);
window.addEventListener("blur", hide);
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !menu?.matches(":popover-open")) return;
  e.preventDefault();
  e.stopPropagation();
  hide();
  if (owner instanceof HTMLElement) owner.focus();
}, true);

document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  hide();
  const target = e.target instanceof Element ? e.target : null;
  if (!target) return;
  for (const p of providers) {
    const items = p(target, e);
    if (items) {
      show(items, e.clientX, e.clientY);
      return;
    }
  }
}, true);
