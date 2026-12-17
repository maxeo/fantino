// Menu del clic destro. Il menu del motore web non compare mai; ogni zona aggiunge le sue voci con `addMenu`.

export interface MenuItem {
  label: string;
  /** Scorciatoia scritta a destra. */
  keys?: string;
  disabled?: boolean;
  /** Riga di separazione prima della voce. */
  separator?: boolean;
  /** Suggerimento, per esempio il motivo per cui la voce è disattivata. */
  title?: string;
  /** Correzioni della voce che arrivano a menu già aperto. */
  later?: Promise<Partial<Pick<MenuItem, "label" | "disabled" | "title">>>;
  run: () => void;
}

/** Voci per l'elemento cliccato, o `undefined` se la zona non è sua. */
export type MenuProvider = (target: Element, e: MouseEvent) => MenuItem[] | undefined;

const providers: MenuProvider[] = [];
let menu: HTMLElement | undefined;
/** Menu o elenco aperto. */
let panel: HTMLElement | undefined;
/** Barra o pulsante da cui si è aperto: un clic lì non lo chiude. */
let owner: Element | undefined;
/** Dove torna lo stato attivo alla chiusura. */
let before: Element | null = null;
let closed: (() => void) | undefined;

/** Il primo fornitore che risponde decide il menu; nelle altre zone non compare nulla. */
export function addMenu(provider: MenuProvider): void {
  providers.push(provider);
}

/** Menu di una voce `at` della barra `area`, al posto di quello aperto; `onClose` quando si chiude senza aprirne un altro.
 * `keyboard`: la prima voce è già scelta e si cambia con le frecce. */
export function openMenu(area: Element, at: Element, items: MenuItem[], onClose: () => void, keyboard = false): void {
  const r = at.getBoundingClientRect();
  show(items, r.left, r.bottom + 2);
  owner = area;
  closed = onClose;
  if (keyboard) menu!.querySelector<HTMLButtonElement>("button:enabled")?.focus();
}

/** Apre `p` al posto di quello aperto, che non avvisa chi l'ha aperto; si chiude come i menu. */
export function openPanel(p: HTMLElement, area?: Element, onClose?: () => void): void {
  const back = panel ? before : document.activeElement;
  closed = undefined;
  hidePanel();
  p.showPopover();
  [panel, owner, before, closed] = [p, area, back, onClose];
  p.addEventListener("beforetoggle", () => {
    const done = closed;
    before = null;
    panel = owner = closed = undefined;
    done?.();
    const now = document.activeElement;
    if (back instanceof HTMLElement && (now === document.body || p.contains(now))) back.focus({ preventScroll: true });
  }, { once: true });
}

function show(items: MenuItem[], x: number, y: number, nested = false): void {
  if (!menu) {
    menu = document.createElement("div");
    menu.id = "menu";
    // Non "auto": su Linux il menu si apre premendo il tasto destro e si richiuderebbe al rilascio.
    menu.popover = "manual";
    menu.ontoggle = () => { if (!menu!.matches(":popover-open")) menu!.replaceChildren(); };
    menu.addEventListener("keydown", (e) => {
      const step = ["ArrowUp", "ArrowDown"].indexOf(e.key);
      if (step < 0) return;
      const all = [...menu!.querySelectorAll<HTMLButtonElement>("button:enabled")];
      all[(all.indexOf(document.activeElement as HTMLButtonElement) + (step ? 1 : -1) + all.length) % all.length]?.focus();
      e.preventDefault();
    });
    document.body.append(menu);
  }
  const m = menu;
  const host = document.querySelector("dialog[open]:modal") ?? document.body;
  if (m.parentElement !== host) {
    if (panel === m) hidePanel();
    host.append(m);
  }
  m.replaceChildren(...items.map((i) => {
    const b = document.createElement("button");
    b.className = i.separator ? "sep" : "";
    b.disabled = !!i.disabled;
    if (i.title) b.title = i.title;
    const label = document.createElement("span");
    label.textContent = i.label;
    const keys = document.createElement("span");
    keys.className = "keys";
    keys.textContent = i.keys ?? "";
    b.append(label, keys);
    void i.later?.then((now) => {
      if (now.label) label.textContent = now.label;
      if (now.disabled !== undefined) b.disabled = now.disabled;
      if (now.title) b.title = now.title;
    }, () => {});
    // Il clic non toglie lo stato attivo al testo su cui si lavora.
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => { m.hidePopover(); i.run(); };
    return b;
  }));
  if (nested) m.showPopover();
  else openPanel(m);
  const r = m.getBoundingClientRect();
  m.style.left = `${Math.max(0, Math.min(x, innerWidth - r.width - 4))}px`;
  m.style.top = `${Math.max(0, y + r.height > innerHeight ? y - r.height : y)}px`;
}

export function hidePanel(): void {
  if (menu !== panel && menu?.matches(":popover-open")) menu.hidePopover();
  panel?.hidePopover();
}

// Il menu si chiude con un clic fuori, scorrendo fuori, con Esc e quando la finestra non è più attiva.
function outside(e: Event): void {
  const t = e.target as Node;
  if (menu?.contains(t)) return;
  if (!panel?.contains(t) && !owner?.contains(t)) hidePanel();
  else if (menu !== panel && menu?.matches(":popover-open")) menu.hidePopover();
}
document.addEventListener("pointerdown", outside, true);
// Il testo scorrerebbe sotto un menu che resta fermo.
function closeOnScroll(e: Event): void {
  if (menu?.matches(":popover-open") && !menu.contains(e.target as Node)) menu.hidePopover();
}
document.addEventListener("wheel", closeOnScroll, { capture: true, passive: true });
document.addEventListener("scroll", closeOnScroll, true);
window.addEventListener("blur", hidePanel);
// Anche quando una scorciatoia porta lo stato attivo fuori dall'elenco.
document.addEventListener("focusin", (e) => {
  if (panel && !panel.contains(e.target as Node) && !menu?.contains(e.target as Node) && e.target !== before) hidePanel();
});
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !panel) return;
  e.preventDefault();
  e.stopPropagation();
  if (menu !== panel && menu?.matches(":popover-open")) menu.hidePopover();
  else hidePanel();
}, true);

document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  const target = e.target instanceof Element ? e.target : null;
  // Il menu degli appunti si apre sopra la ricerca, che deve restare utilizzabile.
  const nested = !!panel?.contains(target) && target instanceof HTMLInputElement;
  if (!nested) hidePanel();
  else if (menu?.matches(":popover-open")) menu.hidePopover();
  if (!target) return;
  for (const p of providers) {
    const items = p(target, e);
    if (items) {
      show(items, e.clientX, e.clientY, nested);
      return;
    }
  }
}, true);
