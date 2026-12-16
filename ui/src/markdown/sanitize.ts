// Pulizia dell'HTML dell'anteprima (REQ-127). Il contenuto del documento è da considerare ostile: l'HTML si legge in un
// documento inerte, che non esegue nulla e non carica nulla, e nella pagina si ricostruiscono solo elementi e attributi
// ammessi. Collegamenti e immagini non portano mai un indirizzo: li gestisce preview.ts.

/** Elementi ricostruiti così come sono. */
const KEEP = new Set([
  "p", "br", "hr", "h1", "h2", "h3", "h4", "h5", "h6", "strong", "b", "em", "i", "u", "s", "del", "ins", "strike", "mark", "small",
  "sub", "sup", "kbd", "code", "pre", "samp", "var", "blockquote", "ul", "ol", "li", "dl", "dt", "dd", "table", "thead", "tbody",
  "tfoot", "tr", "th", "td", "caption", "div", "span", "details", "summary", "abbr", "cite", "q", "figure", "figcaption", "a", "img",
]);
/** Elementi tolti con tutto il contenuto: codice, moduli, contenuti incorporati, grafica attiva. */
const DROP = new Set([
  "script", "style", "template", "noscript", "iframe", "frame", "frameset", "object", "embed", "applet", "svg", "math", "video",
  "audio", "canvas", "map", "head", "title", "meta", "link", "base", "textarea", "select", "option", "optgroup", "button", "input",
  "portal", "xmp", "plaintext", "noembed", "noframes", "param", "source", "track", "datalist", "output", "fencedframe", "dialog",
]);
const ALIGN = new Set(["left", "center", "right", "justify"]);
const MAX_DEPTH = 200;

/** Immagine da caricare e blocco di codice da colorare, trovati durante la pulizia. */
export interface Found { images: { box: HTMLElement; src: string; alt: string }[]; code: { el: HTMLElement; lang: string }[] }

const number = (v: string | null, max: number, percent = false) => {
  const m = v && (percent ? /^\s*(\d{1,5})(%?)\s*$/ : /^\s*(\d{1,5})()\s*$/).exec(v);
  return m && Number(m[1]) > 0 && Number(m[1]) <= max ? `${m[1]}${m[2]}` : undefined;
};

class Cleaner {
  private cells = 0;
  readonly found: Found = { images: [], code: [] };

  /** Copia l'elemento `from` del documento inerte nel nuovo elemento, con i soli attributi ammessi. */
  element(from: Element, depth: number): Node | undefined {
    const tag = from.localName;
    if (from.namespaceURI !== "http://www.w3.org/1999/xhtml" || DROP.has(tag)) {
      // Le caselle delle liste di controllo restano come disegno, senza modulo.
      if (tag === "input" && (from as HTMLInputElement).type === "checkbox") return this.check(from.hasAttribute("checked"));
      return undefined;
    }
    if (!KEEP.has(tag)) return this.children(from, document.createDocumentFragment(), depth);
    if (tag === "img") return this.image(from);
    const to = document.createElement(tag);
    const title = from.getAttribute("title");
    if (title) to.title = title.slice(0, 1000);
    const align = from.getAttribute("align")?.toLowerCase();
    if (align && ALIGN.has(align) && /^(p|div|h\d|td|th|table)$/.test(tag)) to.setAttribute("align", align);
    if (tag === "a") {
      const href = from.getAttribute("href")?.trim();
      // Nessun href nella pagina: un clic, un trascinamento o il tasto centrale non possono far navigare la finestra.
      if (href) {
        if (href.length > 4096) return this.children(from, to, depth);
        to.dataset.href = href;
        to.title = title ? `${title.slice(0, 1000)}\n${href}` : href;
        to.className = "md-link";
      }
    } else if (tag === "td" || tag === "th") {
      let area = 1;
      for (const a of ["colspan", "rowspan"]) {
        const v = number(from.getAttribute(a), 1000);
        if (v) { area *= Number(v); to.setAttribute(a, v); }
      }
      if ((this.cells += area) > 30_000) throw new RangeError();
    } else if (tag === "ol") {
      const start = number(from.getAttribute("start"), 1e5);
      if (start) to.setAttribute("start", start);
    } else if (tag === "details" && from.hasAttribute("open")) to.setAttribute("open", "");
    else if (tag === "code") {
      const lang = [...from.classList].find((c) => /^lang(uage)?-/.test(c));
      if (lang) this.found.code.push({ el: to, lang: lang.slice(lang.indexOf("-") + 1) });
    }
    return this.children(from, to, depth);
  }

  children<T extends Node>(from: Node, to: T, depth: number): T {
    for (let c = from.firstChild; c; c = c.nextSibling) {
      if (c.nodeType === Node.TEXT_NODE) to.appendChild(document.createTextNode((c as Text).data));
      else if (c.nodeType !== Node.ELEMENT_NODE) continue;
      else if (depth >= MAX_DEPTH) to.appendChild(document.createTextNode(c.textContent ?? ""));
      else {
        const n = this.element(c as Element, depth + 1);
        if (n) to.appendChild(n);
      }
    }
    return to;
  }

  /** Al posto dell'immagine un contenitore: preview.ts ci mette l'immagine letta dal progetto o il riquadro. */
  private image(from: Element): Node {
    const box = document.createElement("span");
    box.className = "md-img";
    const src = from.getAttribute("src")?.trim() ?? "";
    const alt = from.getAttribute("alt") ?? "";
    const title = from.getAttribute("title");
    if (title) box.title = title.slice(0, 1000);
    for (const a of ["width", "height"]) {
      const v = number(from.getAttribute(a), 10000, true);
      if (v) box.dataset[a] = v;
    }
    const align = from.getAttribute("align")?.toLowerCase();
    if (align === "left" || align === "right") box.style.float = align;
    this.found.images.push({ box, src, alt });
    return box;
  }

  private check(on: boolean): Node {
    const box = document.createElement("span");
    box.className = on ? "md-check on" : "md-check";
    return box;
  }
}

/** Contenuto pulito, pronto per la pagina, e le parti da completare. */
export function sanitize(html: string): { fragment: DocumentFragment; found: Found } {
  // Il contenuto di template resta inerte anche nei motori che caricano risorse durante il parsing.
  const inert = document.createElement("template");
  inert.innerHTML = html;
  const c = new Cleaner();
  const fragment = c.children(inert.content, document.createDocumentFragment(), 0);
  return { fragment, found: c.found };
}
