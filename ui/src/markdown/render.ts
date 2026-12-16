// Da Markdown a HTML. Il risultato non va mai nella pagina così com'è: passa sempre da sanitize.ts.
import type { SyntaxNode } from "@lezer/common";
import { GFM, parser } from "@lezer/markdown";

const md = parser.configure(GFM);
/** Oltre questa profondità (citazioni o elenchi annidati) il contenuto diventa testo semplice. */
const MAX_DEPTH = 48;
const SKIPPED = new Set(["QuoteMark", "HeaderMark", "ListMark", "EmphasisMark", "StrikethroughMark", "CodeMark", "LinkMark", "TaskMarker", "Comment", "ProcessingInstruction"]);

const ENTITIES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
export const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ENTITIES[c]);

interface Ref { url: string; title: string }
const label = (s: string) => s.slice(1, -1).trim().replace(/\s+/g, " ").toLowerCase();

function children(n: SyntaxNode): SyntaxNode[] {
  const out: SyntaxNode[] = [];
  for (let c = n.firstChild; c; c = c.nextSibling) out.push(c);
  return out;
}

/** Testo del titolo di un collegamento, senza virgolette o parentesi. */
const unquote = (s: string) => (s.length >= 2 ? s.slice(1, -1) : s);
/** Toglie le barre rovesciate davanti alla punteggiatura e le parentesi angolari della destinazione. */
const destination = (s: string) => s.replace(/^<(.*)>$/s, "$1").replace(/\\([!-/:-@[-`{-~])/g, "$1");

class Renderer {
  private expanded = 0;
  private refs = new Map<string, Ref>();

  constructor(private src: string) {}

  text(from: number, to: number): string {
    return this.src.slice(from, to);
  }

  document(top: SyntaxNode): string {
    this.collect(top, 0);
    return this.blocks(top, 0);
  }

  /** Definizioni dei collegamenti `[nome]: indirizzo "titolo"`, ovunque siano. */
  private collect(n: SyntaxNode, depth: number): void {
    for (const c of children(n)) {
      if (c.name === "LinkReference") {
        const name = c.getChild("LinkLabel");
        const url = c.getChild("URL");
        const title = c.getChild("LinkTitle");
        const key = name ? label(this.text(name.from, name.to)) : "";
        if (key && !this.refs.has(key)) {
          this.refs.set(key, { url: url ? destination(this.text(url.from, url.to)) : "", title: title ? unquote(this.text(title.from, title.to)) : "" });
        }
      } else if (depth < MAX_DEPTH && (c.name === "Blockquote" || c.name.endsWith("List") || c.name === "ListItem")) this.collect(c, depth + 1);
    }
  }

  private blocks(n: SyntaxNode, depth: number): string {
    return children(n).map((c) => this.block(c, depth)).join("\n");
  }

  private block(n: SyntaxNode, depth: number): string {
    if (depth > MAX_DEPTH) return `<p>${escape(this.text(n.from, n.to))}</p>`;
    const name = n.name;
    const heading = /^(?:ATX|Setext)Heading(\d)$/.exec(name);
    if (heading) {
      const mark = name.startsWith("Setext") ? n.getChild("HeaderMark") : null;
      return `<h${heading[1]}>${this.inline(n, n.from, mark ? mark.from : n.to).trim()}</h${heading[1]}>`;
    }
    switch (name) {
      case "Paragraph": return `<p>${this.inline(n, n.from, n.to)}</p>`;
      case "Blockquote": return `<blockquote>${this.blocks(n, depth + 1)}</blockquote>`;
      case "BulletList": return `<ul>${this.blocks(n, depth + 1)}</ul>`;
      case "OrderedList": {
        const start = parseInt(this.text(n.firstChild?.firstChild?.from ?? 0, n.firstChild?.firstChild?.to ?? 0), 10);
        return `<ol${Number.isFinite(start) && start !== 1 ? ` start="${start}"` : ""}>${this.blocks(n, depth + 1)}</ol>`;
      }
      case "ListItem": return `<li>${this.blocks(n, depth + 1)}</li>`;
      case "Task": {
        const marker = n.getChild("TaskMarker");
        const done = marker ? /x/i.test(this.text(marker.from, marker.to)) : false;
        return `<p><input type="checkbox"${done ? " checked" : ""}> ${this.inline(n, marker ? marker.to : n.from, n.to).trim()}</p>`;
      }
      case "FencedCode":
      case "CodeBlock": return this.code(n);
      case "HTMLBlock": return this.text(n.from, n.to);
      case "HorizontalRule": return "<hr>";
      case "Table": return this.table(n);
      case "ListMark":
      case "QuoteMark":
      case "LinkReference":
      case "CommentBlock":
      case "ProcessingInstructionBlock": return "";
      default: return `<p>${escape(this.text(n.from, n.to))}</p>`;
    }
  }

  private code(n: SyntaxNode): string {
    const info = n.getChild("CodeInfo");
    const lang = info ? this.text(info.from, info.to).trim().split(/[\s{,]/)[0] : "";
    let code = n.getChildren("CodeText").map((c) => this.text(c.from, c.to)).join("");
    if (code.endsWith("\n")) code = code.slice(0, -1);
    const cls = lang ? ` class="language-${escape(lang.replace(/[^\w#+.-]/g, ""))}"` : "";
    return `<pre><code${cls}>${escape(code)}</code></pre>`;
  }

  private table(n: SyntaxNode): string {
    const delimiter = children(n).find((c) => c.name === "TableDelimiter");
    const aligns = delimiter
      ? this.text(delimiter.from, delimiter.to).replace(/^\s*\||\|\s*$/g, "").split("|").map((c) => {
        const t = c.trim();
        return t.startsWith(":") && t.endsWith(":") ? "center" : t.endsWith(":") ? "right" : t.startsWith(":") ? "left" : "";
      })
      : [];
    const row = (r: SyntaxNode, tag: string) => {
      // Il parser omette le celle vuote. I separatori conservano la colonna di ogni valore.
      const cells: string[] = [];
      let value = "";
      for (const c of children(r)) {
        if (c.name === "TableCell") value = this.inline(c, c.from, c.to);
        else if (c.name === "TableDelimiter" && c.from !== r.from) {
          cells.push(value);
          value = "";
        }
      }
      if (value) cells.push(value);
      if ((this.expanded += aligns.length * 10) > 2_000_000) throw new RangeError();
      return `<tr>${aligns.map((a, i) =>
        `<${tag}${a ? ` align="${a}"` : ""}>${cells[i] ?? ""}</${tag}>`).join("")}</tr>`;
    };
    const head = n.getChild("TableHeader");
    const rows = n.getChildren("TableRow");
    return `<table>${head ? `<thead>${row(head, "th")}</thead>` : ""}${rows.length ? `<tbody>${rows.map((r) => row(r, "td")).join("")}</tbody>` : ""}</table>`;
  }

  /** Contenuto in linea del nodo tra `from` e `to`: il testo tra i figli resta testo. */
  private inline(n: SyntaxNode, from: number, to: number, depth = 0): string {
    let out = "";
    let at = from;
    for (const c of children(n)) {
      if (c.to <= from || c.from >= to) continue;
      if (c.from > at) out += escape(this.text(at, c.from));
      out += this.inlineNode(c, depth + 1);
      at = Math.max(at, c.to);
    }
    if (at < to) out += escape(this.text(at, to));
    return out;
  }

  private inlineNode(n: SyntaxNode, depth: number): string {
    if (depth > MAX_DEPTH) return escape(this.text(n.from, n.to));
    const inner = () => this.inline(n, n.from, n.to, depth);
    switch (n.name) {
      case "Emphasis": return `<em>${inner()}</em>`;
      case "StrongEmphasis": return `<strong>${inner()}</strong>`;
      case "Strikethrough": return `<del>${inner()}</del>`;
      case "InlineCode": {
        const marks = n.getChildren("CodeMark");
        let code = this.text(marks[0]?.to ?? n.from, marks[1]?.from ?? n.to).replace(/\r?\n/g, " ");
        if (n.parent?.name === "TableCell") code = code.replace(/\\\|/g, "|");
        if (code.startsWith(" ") && code.endsWith(" ") && /[^ ]/.test(code)) code = code.slice(1, -1);
        return `<code>${escape(code)}</code>`;
      }
      case "Link":
      case "Image": return this.link(n, depth);
      case "Autolink": {
        const url = n.getChild("URL");
        return url ? this.autolink(this.text(url.from, url.to)) : escape(this.text(n.from, n.to));
      }
      case "URL": return this.autolink(this.text(n.from, n.to));
      case "Escape": return escape(this.text(n.from + 1, n.to));
      // Un'entità riconosciuta (`&amp;`, `&#123;`) resta tale: la legge il documento inerte.
      case "Entity": return this.text(n.from, n.to);
      case "HardBreak": return "<br>";
      case "HTMLTag": return this.text(n.from, n.to);
      default: return SKIPPED.has(n.name) ? "" : inner();
    }
  }

  private autolink(url: string): string {
    const href = /^www\./i.test(url) ? `http://${url}` : !/^[a-z][a-z0-9+.-]*:/i.test(url) && url.includes("@") ? `mailto:${url}` : url;
    return `<a href="${escape(href)}">${escape(url)}</a>`;
  }

  private link(n: SyntaxNode, depth: number): string {
    const marks = n.getChildren("LinkMark");
    const open = marks[0];
    const close = marks.find((m) => this.text(m.from, m.to) === "]");
    if (!open || !close) return escape(this.text(n.from, n.to));
    const content = this.inline(n, open.to, close.from, depth);
    const url = n.getChild("URL");
    const title = n.getChild("LinkTitle");
    let ref: Ref | undefined;
    if (url || this.text(close.to, close.to + 1) === "(") {
      ref = { url: url ? destination(this.text(url.from, url.to)) : "", title: title ? unquote(this.text(title.from, title.to)) : "" };
    } else {
      const named = n.getChild("LinkLabel");
      ref = this.refs.get(label(named && named.to - named.from > 2 ? this.text(named.from, named.to) : this.text(open.to - 1, close.to)));
    }
    // Riferimento non definito: resta il testo scritto.
    if (!ref) return escape(this.text(n.from, n.to));
    this.expanded += ref.url.length + ref.title.length;
    if (this.expanded > 2_000_000) throw new RangeError();
    const t = ref.title ? ` title="${escape(ref.title)}"` : "";
    if (n.name === "Image") {
      const alt = this.text(open.to, close.from).replace(/[*_`~[\]]/g, "");
      return `<img src="${escape(ref.url)}" alt="${escape(alt)}"${t}>`;
    }
    return `<a href="${escape(ref.url)}"${t}>${content}</a>`;
  }
}

/** HTML del documento, da ripulire prima di mostrarlo. */
export function toHtml(src: string): string {
  return new Renderer(src).document(md.parse(src).topNode);
}
