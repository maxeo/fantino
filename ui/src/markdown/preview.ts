// Anteprima di un file Markdown accanto al testo o al suo posto (REQ-119 - REQ-129). Si carica solo quando serve.
import "./preview.css";
import type { EditorView } from "@codemirror/view";
import type { Language } from "@codemirror/language";
import { highlightCode } from "@lezer/highlight";
import { type ImageError, el, previewLink, openUrl, readImage } from "../api";
import { codeLanguage, colors } from "../editor/setup";
import type { FileTab } from "../files/tab";
import type { PreviewEvents } from "./host";
import { excessive } from "./limits";
import { local, slug } from "./paths";
import { type Found, sanitize } from "./sanitize";
import { toHtml } from "./render";

type Mode = "text" | "split" | "preview";
type Loaded = { url: string } | { error: ImageError };
/** Scorrimento come blocco in cima e distanza dal suo inizio: resta giusto anche dopo un ridisegno, quando i blocchi
 * lontani dalla vista hanno ancora un'altezza stimata. */
interface Anchor { index: number; offset: number }

const MODES: { mode: Mode; title: string; icon: string }[] = [
  { mode: "text", title: "Solo testo", icon: '<path d="M3 4h10M3 6.7h10M3 9.4h10M3 12h6"/>' },
  { mode: "split", title: "Testo e anteprima", icon: '<rect x="1.8" y="2.5" width="12.4" height="11" rx="1"/><path d="M8 2.5v11M3.6 5.5h2.6M3.6 8h2.6M3.6 10.5h2.6"/>' },
  { mode: "preview", title: "Solo anteprima", icon: '<rect x="1.8" y="2.5" width="12.4" height="11" rx="1"/><path d="m3.8 11.2 2.9-3.1 2 2 1.3-1.3 2.2 2.4"/><circle cx="10.6" cy="5.6" r="1"/>' },
];

/** Tipo dell'immagine dai primi byte, già verificati dal programma. */
function imageType(b: Uint8Array): string {
  if (b[0] === 0x89) return "image/png";
  if (b[0] === 0xff) return "image/jpeg";
  if (b[0] === 0x47) return "image/gif";
  if (b[0] === 0x52) return "image/webp";
  if (b[0] === 0x42) return "image/bmp";
  if (b[0] === 0) return "image/x-icon";
  return "image/svg+xml";
}

export class Preview {
  private pane = document.createElement("div");
  private body = document.createElement("div");
  private buttons = document.createElement("div");
  /** Modalità e scorrimento di ogni scheda, finché la scheda è aperta (REQ-120). */
  private modes = new WeakMap<FileTab, Mode>();
  private scrolls = new WeakMap<FileTab, Anchor>();
  private tab?: FileTab;
  private view?: EditorView;
  /** Testo cambiato mentre l'anteprima non era visibile. */
  private stale = true;
  private timer = 0;
  private linkRequest = 0;
  /** Immagini già lette, per non rileggerle a ogni aggiornamento. */
  private images = new Map<string, Promise<Loaded>>();
  private urls: string[] = [];
  private loading = Promise.resolve();
  private bytes = 0;
  private imagesChanged = false;
  private headings = new Map<string, HTMLElement>();

  constructor(private on: PreviewEvents) {
    this.pane.id = "mdpreview";
    this.pane.tabIndex = -1;
    this.body.className = "md-body";
    this.pane.append(this.body);
    this.buttons.id = "mdmodes";
    this.buttons.className = "modes";
    for (const m of MODES) {
      const b = document.createElement("button");
      b.dataset.mode = m.mode;
      b.title = m.title;
      b.setAttribute("aria-label", m.title);
      b.innerHTML = `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2">${m.icon}</svg>`;
      b.onclick = () => this.setMode(m.mode);
      this.buttons.append(b);
    }
    this.pane.hidden = this.buttons.hidden = true;
    el("content").append(this.pane, this.buttons);
    this.pane.addEventListener("click", (e) => {
      const a = e.target instanceof Element ? e.target.closest<HTMLElement>(".md-link") : null;
      if (!a) return;
      e.preventDefault();
      void this.follow(a.dataset.href ?? "");
    });
    // Niente trascinamenti di immagini o testo che il motore web potrebbe aprire come pagina.
    this.pane.addEventListener("dragstart", (e) => e.preventDefault());
    this.pane.addEventListener("keydown", (e) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.code === "KeyA") {
        e.preventDefault();
        getSelection()?.selectAllChildren(this.body);
      }
    });
  }

  /** Mostra l'anteprima della scheda `t`, il cui testo è nell'editor `view`. */
  show(t: FileTab, view: EditorView): void {
    if (this.tab !== t) {
      this.leave();
      this.tab = t;
      this.stale = true;
    }
    if (this.view !== view) this.stale = true;
    this.view = view;
    this.apply();
  }

  /** La scheda mostrata non è un file Markdown. */
  hide(): void {
    this.leave();
    this.tab = this.view = undefined;
    this.pane.hidden = this.buttons.hidden = true;
    el("editor").hidden = false;
  }

  /** L'editor è stato smontato: fino alla prossima `show` non c'è testo da leggere. */
  detach(view: EditorView): void {
    if (this.view !== view) return;
    clearTimeout(this.timer);
    this.finding = false;
    this.linkRequest++;
    this.view = undefined;
  }

  /** Il testo è cambiato: si aggiorna dopo una breve pausa, più lunga per i documenti lunghi (REQ-121). */
  changed(view: EditorView): void {
    if (view !== this.view) return;
    this.stale = true;
    if (this.mode() === "text") return;
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => this.render(), Math.min(900, 150 + view.state.doc.length / 2000));
  }

  invalidateImages(): void {
    this.imagesChanged = true;
  }

  private forgetImages(): void {
    this.imagesChanged = false;
    for (const u of this.urls) URL.revokeObjectURL(u);
    this.urls = [];
    this.bytes = 0;
    this.images.clear();
  }

  private finding = false;

  find(open: boolean): void {
    if (!this.view || (open ? this.mode() !== "preview" : !this.finding)) return;
    this.finding = open;
    this.apply();
    if (!open) this.pane.focus({ preventScroll: true });
  }

  private mode(): Mode {
    if (this.finding) return "split";
    return (this.tab && this.modes.get(this.tab)) ?? "split";
  }

  private setMode(m: Mode): void {
    if (!this.tab) return;
    if (m === "preview" && this.mode() !== "preview" && this.view) this.tab.scroll = this.view.scrollSnapshot();
    this.keep();
    this.finding = false;
    this.modes.set(this.tab, m);
    this.apply();
    if (m !== "preview") this.view?.focus();
    else this.pane.focus({ preventScroll: true });
  }

  /** Disposizione della modalità della scheda; l'anteprima si aggiorna solo se è visibile. */
  private apply(): void {
    const m = this.mode();
    el("editor").hidden = m === "preview";
    this.pane.hidden = m === "text";
    this.buttons.hidden = false;
    for (const b of this.buttons.children) b.classList.toggle("on", (b as HTMLElement).dataset.mode === m);
    // Con il solo testo l'anteprima non occupa memoria: si ridisegna tornando visibile.
    if (m === "text" && this.body.firstChild) {
      this.forgetImages();
      this.body.replaceChildren();
      this.headings.clear();
      this.stale = true;
    }
    if (m !== "text" && this.stale) this.render();
  }

  /** Blocco in cima all'anteprima visibile. */
  private anchor(): Anchor | undefined {
    const kids = this.body.children;
    if (this.pane.hidden || !kids.length) return undefined;
    const top = this.pane.getBoundingClientRect().top;
    let lo = 0;
    let hi = kids.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (kids[mid].getBoundingClientRect().top <= top) lo = mid;
      else hi = mid - 1;
    }
    return { index: lo, offset: top - kids[lo].getBoundingClientRect().top };
  }

  private restore(a: Anchor | undefined): void {
    const kids = this.body.children;
    const k = a && kids[Math.min(a.index, kids.length - 1)];
    if (k) this.pane.scrollTop += k.getBoundingClientRect().top - this.pane.getBoundingClientRect().top + a.offset;
  }

  /** Ricorda lo scorrimento della scheda mostrata. */
  private keep(): void {
    const a = this.anchor();
    if (this.tab && a) this.scrolls.set(this.tab, a);
  }

  private leave(): void {
    clearTimeout(this.timer);
    this.keep();
    this.forgetImages();
    this.body.replaceChildren();
    this.headings.clear();
  }

  private render(): void {
    clearTimeout(this.timer);
    const t = this.tab;
    const view = this.view;
    if (!t || !view || this.mode() === "text") return;
    this.stale = false;
    const top = this.anchor() ?? this.scrolls.get(t);
    if (this.imagesChanged) this.forgetImages();
    const text = view.state.doc.toString();
    this.headings.clear();
    if (!text.trim()) {
      const empty = document.createElement("div");
      empty.className = "md-empty";
      empty.textContent = "Documento vuoto";
      this.body.replaceChildren(empty);
      return;
    }
    try {
      if (excessive(text)) throw new RangeError();
      const { fragment, found } = sanitize(toHtml(text));
      this.complete(found, t);
      this.body.replaceChildren(fragment);
    } catch (e) {
      this.forgetImages();
      this.body.textContent = e instanceof RangeError ? "Documento troppo complesso per l'anteprima" : "Anteprima non disponibile";
      return;
    }
    const used = new Map<string, number>();
    for (const h of this.body.querySelectorAll<HTMLElement>("h1, h2, h3, h4, h5, h6")) {
      const base = slug(h.textContent ?? "");
      const n = used.get(base) ?? 0;
      used.set(base, n + 1);
      this.headings.set(n ? `${base}-${n}` : base, h);
    }
    this.restore(top);
  }

  /** Colora i blocchi di codice e mette le immagini nei loro contenitori. */
  private complete(found: Found, t: FileTab): void {
    for (const { el: code, lang } of found.code) {
      const l = codeLanguage(lang);
      if (l instanceof Promise) {
        // Il blocco resta di un colore finché il linguaggio non arriva; se nel frattempo l'anteprima è stata
        // ridisegnata o svuotata, il vecchio blocco non è più nella pagina e non si tocca (REQ-187).
        void l.then((ready) => { if (ready && code.isConnected) this.paint(code, ready); });
      } else if (l) this.paint(code, l);
    }
    for (const { box, src, alt } of found.images) this.image(box, src, alt, t);
  }

  /** Colora il blocco con il linguaggio `l`. */
  private paint(code: HTMLElement, l: Language): void {
    const text = code.textContent ?? "";
    if (text.length > 100_000) return;
    code.replaceChildren();
    code.classList.add("md-lang");
    highlightCode(text, l.parser.parse(text), colors, (s, cls) => {
      if (!cls) return void code.append(s);
      const span = document.createElement("span");
      span.className = cls;
      span.textContent = s;
      code.append(span);
    }, () => code.append("\n"));
  }

  private image(box: HTMLElement, src: string, alt: string, t: FileTab): void {
    // REQ-124: niente da Internet né da altri schemi; si mostra solo il riquadro con l'indirizzo.
    if (!src || /^[a-z][a-z0-9+.-]+:|^\/\//i.test(src)) return this.missing(box, alt, src.length > 200 ? `${src.slice(0, 200)}...` : src || "immagine senza indirizzo");
    const paths = local(t.path, src);
    if (!paths.length) return this.missing(box, alt, `Immagine non trovata: ${src}`);
    const key = JSON.stringify([t.root, paths]);
    let loaded = this.images.get(key);
    if (!loaded) {
      if (this.images.size >= 256) return this.missing(box, alt, "Troppe immagini");
      const batch = this.urls;
      loaded = this.loading.then(() => this.load(t.root, paths, batch));
      this.loading = loaded.then(() => {});
      this.images.set(key, loaded);
    }
    void loaded.then((r) => {
      if (!box.isConnected) return;
      if ("url" in r) {
        const img = document.createElement("img");
        img.loading = "lazy";
        img.src = r.url;
        img.alt = alt;
        img.draggable = false;
        if (box.dataset.width) img.style.width = /%$/.test(box.dataset.width) ? box.dataset.width : `${box.dataset.width}px`;
        if (box.dataset.height) img.style.height = /%$/.test(box.dataset.height) ? box.dataset.height : `${box.dataset.height}px`;
        box.replaceChildren(img);
      } else this.missing(box, alt, r.error.kind === "missing" ? `Immagine non trovata: ${src}` : `Immagine non mostrata: ${src} (${r.error.message})`);
    });
  }

  private async load(root: string, paths: string[], batch: string[]): Promise<Loaded> {
    for (const p of paths) {
      try {
        if (batch !== this.urls) break;
        if (this.bytes >= 24 * 1024 * 1024) return { error: { kind: "refused", message: "troppe immagini" } };
        const bytes = new Uint8Array(await readImage(root, p));
        if (batch !== this.urls) break;
        this.bytes += bytes.byteLength;
        if (this.bytes > 24 * 1024 * 1024) return { error: { kind: "refused", message: "troppe immagini" } };
        const url = URL.createObjectURL(new Blob([bytes], { type: imageType(bytes) }));
        this.urls.push(url);
        return { url };
      } catch (e) {
        const err = e as ImageError;
        if (err?.kind !== "missing") return { error: err?.kind === "refused" ? err : { kind: "refused", message: String(e) } };
      }
    }
    return { error: { kind: "missing" } };
  }

  /** Riquadro al posto dell'immagine, con il testo alternativo e l'indirizzo o il motivo. */
  private missing(box: HTMLElement, alt: string, text: string): void {
    box.className = "md-img missing";
    const a = document.createElement("strong");
    a.textContent = alt || "Immagine";
    const s = document.createElement("span");
    s.textContent = text;
    box.replaceChildren(a, s);
  }

  /** REQ-125, REQ-126: titolo dello stesso documento, file del progetto o sito nel browser. */
  private async follow(href: string): Promise<void> {
    const t = this.tab;
    if (!t || !href) return;
    if (href.startsWith("#")) {
      let name = href.slice(1);
      try {
        name = decodeURIComponent(name);
      } catch { /* resta com'è */ }
      const h = this.headings.get(name.toLowerCase()) ?? this.headings.get(slug(name));
      if (h) h.scrollIntoView({ block: "start" });
      else this.on.status(`Titolo non trovato: ${href}`);
      return;
    }
    const absolute = href.startsWith("//") ? `https:${href}` : href;
    const scheme = /^([a-z][a-z0-9+.-]+):/i.exec(absolute)?.[1].toLowerCase();
    if (scheme) {
      if (!["http", "https", "mailto"].includes(scheme)) return this.on.status(`Collegamento non supportato: ${href}`);
      let url: string;
      try {
        url = new URL(absolute).href;
      } catch {
        return this.on.status(`Indirizzo non valido: ${href}`);
      }
      return openUrl(url).catch((e) => this.on.status(String(e)));
    }
    const paths = local(t.path, href);
    const mounted = this.view;
    const request = ++this.linkRequest;
    const found = paths.length ? await previewLink(t.root, paths).catch(() => null) : null;
    if (request !== this.linkRequest || !mounted || this.tab !== t || this.view !== mounted || this.pane.hidden) return;
    if (found) this.on.open(found);
    else this.on.status(`File non trovato: ${href.split(/[?#]/)[0]}`);
  }
}
