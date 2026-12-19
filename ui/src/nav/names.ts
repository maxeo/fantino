import type { Text } from "@codemirror/state";

type Name = { from: number; to: number };
type Cursor = { at: number };
/** Tipo di file: C#, componente `.razor` o pagina `.cshtml`, dove i tag HTML hanno i tag helper come `asp-for`. */
export type Kind = "cs" | "razor" | "cshtml";
/**
 * Dove finisce il codice C#. `code`: a `end`. `hole`: graffa o `:` di una stringa interpolata con `hole` dollari.
 * `expr`: chiusura della prima parentesi. `header`: `{` fuori dalle parentesi o `;` (intestazione di `@if` e simili).
 * `block`: chiusura della prima graffa, con il markup Razor che può comparire dentro (REQ-541).
 */
type Mode = { kind: "code" | "hole" | "expr" | "header" | "block"; end: number; hole: number };
const reserved = new Set("abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while".split(" "));
/** Posizione dopo `end` cercato da `from`, senza superare `limit`: un commento o una stringa non chiusi finiscono lì. */
const close = (text: string, from: number, end: string, limit = text.length) => {
  const at = limit < text.length ? text.slice(from, limit).indexOf(end) : text.indexOf(end, from) - from;
  return at < 0 ? Math.max(limit, from) : from + at + end.length;
};
const space = (c: string) => c === " " || c === "\t" || c === "\n" || c === "\r" || c === "\f" || c === "\v";
// Per i caratteri ASCII basta il codice, senza espressioni regolari: sono quasi tutti.
const letter = (n: number) => (n | 32) >= 97 && (n | 32) <= 122;
const digit = (n: number) => n >= 48 && n <= 57;
const identStart = (c: string | undefined) => !!c && (c.charCodeAt(0) < 128 ? letter(c.charCodeAt(0)) || c === "_" : /[\p{L}_]/u.test(c));
const identChar = (c: string | undefined) => !!c && (c.charCodeAt(0) < 128 ? letter(c.charCodeAt(0)) || digit(c.charCodeAt(0)) || c === "_" : /[\p{L}\p{N}\p{M}\p{Cf}_]/u.test(c));
const alnum = (c: string | undefined) => !!c && (c.charCodeAt(0) < 128 ? letter(c.charCodeAt(0)) || digit(c.charCodeAt(0)) : /[\p{L}\p{N}]/u.test(c));
const lineEnd = (text: string, from: number) => {
  const at = text.indexOf("\n", from);
  return at < 0 ? text.length : at;
};

/** Primo carattere utile da `at` fino a `limit`, saltando spazi e commenti; ogni commento finisce alla prima chiusura. */
function ahead(text: string, at: number, limit = text.length): string {
  for (;;) {
    while (at < limit && space(text[at])) at++;
    if (at >= limit) return "";
    if (text.startsWith("/*", at)) at = close(text, at + 2, "*/", limit);
    else if (text.startsWith("//", at)) at = close(text, at + 2, "\n", limit);
    else return text[at];
  }
}

/** Ultimo carattere prima di `at`, saltando gli spazi. */
function behind(text: string, at: number): string {
  while (at > 0 && space(text[at - 1])) at--;
  return text[at - 1] ?? "";
}

// Una sequenza di `$` si consuma tutta in un passo, con la virgoletta che la segue se c'è: la ricerca non torna indietro.
const tokens = /^[\t ]*#[^\n]*|\/\/|\/\*|@\*|@[<:]|(?:\$+@?|@\$+)(?:"{3,}|")?|@?(?:"{3,}|")|'|@?[\p{L}_][\p{L}\p{N}\p{M}\p{Cf}_]*|\d[\p{L}\p{N}_]*|::|<(?=[A-Za-z!])|[()[\]{}:;]/gmu;
const OPEN = "([{", CLOSE = ")]}";

/**
 * Nomi del codice C# da `cursor.at` fino alla fine indicata da `mode`, con le regole del tipo di file. Restituisce, per
 * `header`, se si è fermato su una graffa.
 */
function* scan(text: string, cursor: Cursor, mode: Mode, kind: Kind = "cs"): Generator<Name, boolean> {
  const razor = kind !== "cs";
  const limit = mode.end;
  let depth = 0;
  // Parentesi tonde e quadre aperte in un blocco: dentro non c'è mai markup, per esempio in `if (Get()<conta)`.
  let parens = 0;
  // Inizio di un'istruzione: in un blocco Razor lì un `<tag` apre il markup.
  let start: boolean = true;
  while (cursor.at < mode.end) {
    tokens.lastIndex = cursor.at;
    const m = tokens.exec(text);
    if (!m || m.index >= mode.end) break;
    const token = m[0];
    cursor.at = tokens.lastIndex;
    const was: boolean = start;
    // I commenti non cambiano l'inizio dell'istruzione.
    const comment = token === "/*" || token === "@*" || token === "//" || token.trimStart().startsWith("#");
    // Una `)` non apre un'istruzione: `Get() <conta` è un confronto.
    start = comment ? was : token === ";" || token === "{" || token === "}" || token === ":" || token === "else" || token === "do";
    const quote = token.indexOf('"');
    if (token === "/*") cursor.at = close(text, cursor.at, "*/", limit);
    else if (token === "//") cursor.at = close(text, cursor.at, "\n", limit);
    else if (token === "@*") {
      if (razor) cursor.at = close(text, cursor.at, "*@", limit);
    } else if (quote >= 0 || token === "'") {
      const prefix = quote >= 0 ? token.slice(0, quote) : "";
      yield* literal(text, cursor, quote >= 0 ? token.slice(quote) : token, prefix.includes("@"), prefix.split("$").length - 1, kind, limit);
    } else if (token.includes("$")) {
      // `$` senza virgolette dopo: non è un nome.
    } else if (mode.kind === "hole" && depth === 0 && (token === "}" || token === ":")) {
      if (token === ":") cursor.at = close(text, cursor.at, "}");
      for (let i = 1; i < mode.hole && text[cursor.at] === "}"; i++) cursor.at++;
      return false;
    } else if (mode.kind === "header" && depth <= 0 && (token === "{" || token === ";")) {
      if (token === "{") cursor.at = m.index;
      return token === "{";
    } else if (mode.kind === "block" && depth > 0 && razor && (token === "@<" || token === "@:" || token === "<" && was && parens === 0)) {
      // Markup dentro il codice: `<tag` all'inizio di un'istruzione, `@<tag`, `@:` testo fino a fine riga.
      if (token === "@:") cursor.at = lineEnd(text, cursor.at);
      else {
        cursor.at = m.index + (token === "@<" ? 1 : 0);
        yield* markup(text, cursor, true, kind);
      }
      start = true;
    } else if (OPEN.includes(token) && token.length === 1) {
      if (mode.kind !== "block" || token === "{") depth++;
      else parens++;
    } else if (CLOSE.includes(token) && token.length === 1) {
      if (mode.kind !== "block" || token === "}") depth--;
      else parens = Math.max(0, parens - 1);
      if (depth === 0 && (mode.kind === "expr" || mode.kind === "block")) return false;
      depth = Math.max(0, depth);
    } else if (/^[@\p{L}_]/u.test(token) && !token.startsWith("@<") && !token.startsWith("@:")) {
      // `new (` o `: this(`, anche con un commento in mezzo come `new /* c */ (`.
      const constructor = /^(new|this|base)$/.test(token) && ahead(text, cursor.at, limit) === "("
        && (token === "new" || behind(text, m.index) === ":");
      // `@class` è un identificatore con escape, anche nel codice dei file Razor.
      if (!reserved.has(token) || constructor) yield { from: m.index, to: cursor.at };
    }
  }
  if (cursor.at > mode.end || mode.kind === "code") cursor.at = Math.min(Math.max(cursor.at, mode.end), text.length);
  return false;
}

function* literal(text: string, cursor: Cursor, quote: string, verbatim: boolean, dollars: number, kind: Kind, limit: number): Generator<Name> {
  // `@"""a"` è verbatim e comincia con una virgoletta raddoppiata: solo senza `@` tre virgolette aprono una raw.
  if (verbatim && quote.length >= 3) {
    cursor.at -= quote.length - 1;
    quote = '"';
  }
  const raw = quote.length >= 3;
  if (raw && !dollars) {
    cursor.at = close(text, cursor.at, quote, limit);
  } else {
    while (cursor.at < limit) {
      const c = text[cursor.at];
      if (!raw && !verbatim && c === "\n") return;
      if (!raw && !verbatim && c === "\\") cursor.at += 2;
      else if (verbatim && !raw && text.startsWith('""', cursor.at)) cursor.at += 2;
      else if (text.startsWith(quote, cursor.at)) { cursor.at += quote.length; break; }
      else if (dollars && c === "{") {
        const from = cursor.at;
        do cursor.at++; while (text[cursor.at] === "{");
        const count = cursor.at - from;
        if (count >= dollars && (dollars > 1 || count % 2 === 1)) yield* scan(text, cursor, { kind: "hole", end: limit, hole: dollars }, kind);
      } else cursor.at++;
    }
  }
  if (text.startsWith("u8", cursor.at)) cursor.at += 2;
}

/** Codice C# tra `from` e `to`, con un cursore suo. */
function code(text: string, from: number, to: number, kind: Kind): Generator<Name, boolean> {
  return scan(text, { at: from }, { kind: "code", end: to, hole: 0 }, kind);
}

// Regole della lettura Razor del motore (`crates/fantino-core/src/nav/razor_scan.rs`), REQ-541 - REQ-545.
const CONTROL = new Set(["if", "for", "foreach", "while", "switch", "do", "try", "using", "lock", "code", "functions", "section", "else"]);
const LINE = new Set(["using", "inject", "inherits", "page", "implements", "namespace", "layout", "typeparam", "attribute", "model", "rendermode", "preservewhitespace", "addTagHelper", "removeTagHelper", "tagHelperPrefix"]);
const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);
/** Suffissi di `@bind` il cui valore è testo, salvo un'espressione con `@`. */
const TEXT_SUFFIX = [":event", ":format", ":culture"];
/** Attributi dei tag helper delle pagine `.cshtml` con un'espressione sul modello. */
const HELPERS = new Set(["asp-for", "asp-items", "for", "model"]);
/** Codice C# fino alla fine della sua parte, come in `Mode`. */
const part = (text: string, kind: "expr" | "header" | "block"): Mode => ({ kind, end: text.length, hole: 0 });

function word(text: string, at: number): string {
  let end = at;
  while (alnum(text[end]) || text[end] === "_") end++;
  return text.slice(at, end);
}

/** Markup fino alla fine (`inner` falso) o fino alla chiusura dell'elemento aperto per primo. */
/** Testo del markup senza `<`, `@` e `}`: si salta in un passo. */
const plain = /[^<@}]+/y;

function* markup(text: string, cursor: Cursor, inner: boolean, kind: Kind): Generator<Name> {
  let nest = 0;
  while (cursor.at < text.length) {
    plain.lastIndex = cursor.at;
    if (plain.test(text)) cursor.at = plain.lastIndex;
    if (cursor.at >= text.length) return;
    const at = cursor.at, c = text[at];
    if (c === "<" && text.startsWith("<!--", at)) cursor.at = close(text, at + 4, "-->");
    else if (c === "<" && (letter(text.charCodeAt(at + 1)) || text[at + 1] === "/")) {
      const closing = text[at + 1] === "/";
      const [selfClosing, name] = yield* tag(text, cursor, closing, kind);
      if (closing) nest--;
      else if (!selfClosing && !VOID.has(name.toLowerCase())) nest++;
      if (inner && nest <= 0) return;
    } else if (c === "@" && text[at + 1] === "*") cursor.at = close(text, at + 2, "*@");
    // `@@` è una `@` scritta, anche dopo una lettera: `test@@nome` non è codice.
    else if (c === "@" && text[at + 1] === "@") cursor.at += 2;
    else if (c === "@") {
      cursor.at++;
      // Un indirizzo email non è codice; `ID@(numero)` sì.
      if (!alnum(text[at - 1]) || text[at + 1] === "(") yield* transition(text, cursor, true, kind);
    } else if (c === "}" && inner && nest === 0) return;
    else cursor.at++;
  }
}

/** Dopo una `@`: direttive e blocchi sono ammessi solo nel markup (`inMarkup`). */
function* transition(text: string, cursor: Cursor, inMarkup: boolean, kind: Kind): Generator<Name> {
  const c = text[cursor.at];
  if (c === "@") cursor.at++;
  else if (c === "*") cursor.at = close(text, cursor.at + 1, "*@");
  else if (c === ":" && inMarkup) cursor.at = lineEnd(text, cursor.at);
  else if (c === "{") yield* scan(text, cursor, part(text, "block"), kind);
  else if (c === "(") yield* scan(text, cursor, part(text, "expr"), kind);
  else {
    const w = word(text, cursor.at);
    if (inMarkup && LINE.has(w) && !(w === "using" && ahead(text, cursor.at + w.length) === "(")) {
      // Direttiva su una riga: `@inherits Tipo`, `@inject Tipo Nome`...
      const end = lineEnd(text, cursor.at);
      yield* code(text, cursor.at + w.length, end, kind);
      cursor.at = end;
    } else if (inMarkup && CONTROL.has(w)) yield* control(text, cursor, w, kind);
    else yield* implicit(text, cursor, kind);
  }
}

/** `@if (...) { ... } else { ... }`, `@foreach`, `@code { ... }` e gli altri blocchi. */
function* control(text: string, cursor: Cursor, w: string, kind: Kind): Generator<Name> {
  if (w === "code" || w === "functions") {
    cursor.at += w.length;
    while (space(text[cursor.at])) cursor.at++;
    if (text[cursor.at] === "{") yield* scan(text, cursor, part(text, "block"), kind);
    return;
  }
  if (w === "section") {
    const brace = text.indexOf("{", cursor.at);
    cursor.at = brace < 0 ? text.length : brace + 1;
    yield* markup(text, cursor, true, kind);
    if (text[cursor.at] === "}") cursor.at++;
    return;
  }
  // Intestazione fino alla graffa, blocco, poi gli eventuali rami `else`, `catch`, `finally`, `while`.
  while (yield* scan(text, cursor, part(text, "header"), kind)) {
    yield* scan(text, cursor, part(text, "block"), kind);
    let next = cursor.at;
    while (space(text[next])) next++;
    if (text[next] === "@") next++;
    if (!["else", "catch", "finally", "while"].includes(word(text, next))) return;
    cursor.at = next;
  }
}

/** `@nome.membro(argomenti)[indice]`, senza spazi fuori dalle parentesi. */
function* implicit(text: string, cursor: Cursor, kind: Kind): Generator<Name> {
  let at = cursor.at;
  if (word(text, at) === "await") {
    at += 5;
    while (text[at] === " " || text[at] === "\t") at++;
  }
  let first = true;
  for (;;) {
    if (first || text[at] === "." || (text[at] === "?" || text[at] === "!") && text[at + 1] === ".") {
      const from = first ? at : at + (text[at] === "." ? 1 : 2);
      if (!identStart(text[from])) break;
      let to = from + 1;
      while (identChar(text[to])) to++;
      if (!reserved.has(text.slice(from, to))) yield { from, to };
      at = to;
      first = false;
    } else if (text[at] === "(" || text[at] === "[" || text[at] === "?" && text[at + 1] === "[") {
      const c = { at: at + (text[at] === "?" ? 1 : 0) };
      yield* scan(text, c, part(text, "expr"), kind);
      at = c.at;
    } else break;
  }
  cursor.at = at;
}

/** Tag su `<`: nome e attributi. Restituisce se si chiude da solo e il nome. */
function* tag(text: string, cursor: Cursor, closing: boolean, kind: Kind): Generator<Name, [boolean, string]> {
  cursor.at += closing ? 2 : 1;
  const from = cursor.at;
  while (alnum(text[cursor.at]) || "_.-:".includes(text[cursor.at] ?? " ")) cursor.at++;
  const name = text.slice(from, cursor.at);
  // Componente o elemento figlio che può essere un parametro `RenderFragment` (REQ-543, REQ-545).
  const first = name.charCodeAt(0);
  const component = (first < 128 ? first >= 65 && first <= 90 : /\p{Lu}/u.test(name[0])) || name.includes(".");
  if (component) yield { from, to: cursor.at };
  if (closing) {
    cursor.at = close(text, cursor.at, ">");
    return [false, name];
  }
  return [yield* attributes(text, cursor, component, kind), name];
}

/** Fine del nome di un attributo. */
const nameEnd = (text: string, at: number) => {
  const c = text[at];
  return c === undefined || space(c) || c === "=" || c === ">" || c === '"' || c === "'" || c === "/" && text[at + 1] === ">";
};

/** Vero se `c` compare tra `from` e `to`. */
function has(text: string, c: string, from: number, to: number): boolean {
  for (let i = from; i < to; i++) if (text[i] === c) return true;
  return false;
}

/** Attributi fino a `>` o `/>`; per un componente i nomi sono parametri (REQ-544). Restituisce se il tag si chiude. */
function* attributes(text: string, cursor: Cursor, component: boolean, kind: Kind): Generator<Name, boolean> {
  for (;;) {
    while (space(text[cursor.at] ?? "x")) cursor.at++;
    const at = cursor.at;
    if (at >= text.length) return false;
    if (text.startsWith("/>", at)) { cursor.at += 2; return true; }
    if (text[at] === ">") { cursor.at++; return false; }
    if (text.startsWith("@*", at)) { cursor.at = close(text, at + 2, "*@"); continue; }
    const directive = text[at] === "@";
    if (directive && (text[at + 1] === "(" || text[at + 1] === "@")) {
      cursor.at++;
      yield* transition(text, cursor, false, kind);
      continue;
    }
    const start = at + (directive ? 1 : 0);
    let end = start;
    while (end < text.length && !nameEnd(text, end)) end++;
    end = Math.max(end, start + 1);
    const full = text.slice(start, end);
    // `@bind-Valore:after` e `Valore:after` sono usi di `Valore`.
    const param = !component ? "" : directive ? (full.startsWith("bind-") ? full.slice(5) : "") : full;
    const paramFrom = directive ? start + 5 : start;
    const colon = param.indexOf(":");
    const length = colon < 0 ? param.length : colon;
    if (length) yield { from: paramFrom, to: paramFrom + length };
    cursor.at = end;
    while (text[cursor.at] === " " || text[cursor.at] === "\t") cursor.at++;
    if (text[cursor.at] !== "=") continue;
    cursor.at++;
    while (space(text[cursor.at] ?? "x")) cursor.at++;
    const [from, to] = value(text, cursor, kind);
    // `@@` è una `@` scritta e `@*` un commento: il valore non comincia con un'espressione.
    const expr = from < to && text[from] === "@" && text[from + 1] !== "@" && text[from + 1] !== "*";
    if (directive) {
      // `@bind:format="yyyy"` è testo; `@bind:culture="@cultura"` è un'espressione.
      if (expr) yield* code(text, from + 1, to, kind);
      else if (text[from] !== "@" && !TEXT_SUFFIX.some((s) => full.endsWith(s)) && full !== "formname") yield* code(text, from, to, kind);
      else yield* textValue(text, from, to, kind);
    } else if (component) {
      // Senza `@` il valore è codice se il parametro non è `string`: lo decide il motore.
      if (expr) yield* code(text, from + 1, to, kind);
      else if (!has(text, "@", from, to) && !full.includes(":")) yield* code(text, from, to, kind);
      else yield* textValue(text, from, to, kind);
    } else if (kind === "cshtml" && HELPERS.has(full) && (expr || text[from] !== "@")) {
      // Solo le pagine `.cshtml` hanno i tag helper.
      yield* code(text, from + (expr ? 1 : 0), to, kind);
    } else yield* textValue(text, from, to, kind);
  }
}

/** Valore dell'attributo nel cursore, con le regole di `value_range` in `razor_attr.rs`: restituisce il testo interno. */
function value(text: string, cursor: Cursor, kind: Kind): [number, number] {
  const q = text[cursor.at];
  if (q === '"' || q === "'") {
    const start = cursor.at + 1;
    const [stop, next] = valueEnd(text, start, q);
    cursor.at = next;
    return [start, stop];
  }
  const start = cursor.at;
  // `@(...)` arriva almeno alla parentesi che chiude l'espressione, letta come C#.
  const expr = { at: start + 1 };
  if (text.startsWith("@(", start)) [...transition(text, expr, false, kind)];
  let end = expr.at > start + 1 ? expr.at : start;
  while (end < text.length && !space(text[end]) && !(text[end] === ">" && (end === start || text[end - 1] !== "="))) end++;
  if (end > start && text[end - 1] === "/" && text[end] === ">") end--;
  cursor.at = end;
  return [start, end];
}

/** Ultimo `*@` dei testi letti di recente: un `@*` dopo non si chiude, senza cercarlo ogni volta. */
const lastCloses = new Map<string, number>();
const lastClose = (text: string) => lastCloses.get(text) ?? (lastCloses.size > 8 && lastCloses.clear(), lastCloses.set(text, text.lastIndexOf("*@")).get(text)!);

/** Fine del valore di un attributo tra virgolette `q` da `start`, in una scansione sola: regole di `value_end` in `razor_attr.rs`. */
function valueEnd(text: string, start: number, q: string): [number, number] {
  const n = text.length;
  const tagAt = (p: number) => text[p] === "<" && (letter(text.charCodeAt(p + 1)) || text[p + 1] === "/");
  // Il `>` di una freccia `=>`, come in `OnClick="(_) => Salva()"`, non chiude il tag.
  const closes = (p: number) => text[p] === ">" && text[p - 1] !== "=";
  let depth = 0, i = start, str = "", gt = -1, nl = -1, stringGt = -1, lineStart = false, newLine = false;
  while (i < n) {
    const c = text[i];
    if (c === "\n") {
      if (nl < 0) nl = i;
      if (str === '"' || str === "'") break;
      newLine ||= depth === 0 && !str;
      lineStart = true;
      i++;
      continue;
    }
    if (lineStart && (c === " " || c === "\t" || c === "\r")) { i++; continue; }
    const atLine = lineStart;
    lineStart = false;
    // Una riga che comincia con un tag, o un tag dopo un a capo fuori dalle espressioni: il valore non si è chiuso.
    if (!str && (atLine || depth === 0 && newLine) && tagAt(i)) break;
    if (str) {
      if (c === ">" && stringGt < 0) stringGt = i;
      if (str !== "@" && c === "\\") { i += 2; continue; }
      if (str === "@" && text.startsWith('""', i)) { i += 2; continue; }
      if (c === (str === "'" ? "'" : '"')) { str = ""; stringGt = -1; }
      i++;
      continue;
    }
    if (c === "@" && text[i + 1] === "*") {
      const end = lastClose(text) >= i + 2 ? text.indexOf("*@", i + 2) : -1;
      if (end >= 0) { i = end + 2; continue; }
      // Commento senza chiusura: il valore va alla fine della riga.
      if (nl < 0) nl = lineEnd(text, i);
      break;
    }
    if (depth > 0) {
      if (c === "(" || c === "[") depth++;
      else if (c === ")" || c === "]") depth--;
      else if (c === '"') str = text[i - 1] === "@" ? "@" : '"';
      else if (c === "'") str = "'";
      else if (closes(i) && gt < 0) gt = i;
      i++;
      continue;
    }
    if (c === q) return [i, i + 1];
    if (closes(i)) { gt = i; break; }
    if (c === "@" && text[i + 1] === "@") { i += 2; continue; }
    if (c === "@" && text[i + 1] === "(") { depth = 1; i += 2; continue; }
    if (c === "@") {
      // `@nome.membro(...)` e `@await nome(...)`: la chiamata si segue come `@(...)`.
      let p = i + 1;
      if (text.startsWith("await", p) && !identChar(text[p + 5])) {
        p += 5;
        while (text[p] === " " || text[p] === "\t") p++;
      }
      if (identStart(text[p])) {
        do {
          p += text[p] === "." ? 1 : text[p] === "?" || text[p] === "!" ? 2 : 0;
          while (identChar(text[p])) p++;
        } while ((text[p] === "." || (text[p] === "?" || text[p] === "!") && text[p + 1] === ".") && identStart(text[p + (text[p] === "." ? 1 : 2)]));
        const open = text.startsWith("?[", p) ? 1 : 0;
        if (text[p + open] === "(" || text[p + open] === "[") { depth = 1; p += open + 1; }
        i = p;
        continue;
      }
    }
    i++;
  }
  // Una stringa senza chiusura non è una stringa: i suoi `>` contano.
  const found = [gt, nl, str ? stringGt : -1].filter((x) => x >= 0);
  const end = found.length ? Math.min(...found) : Math.min(i, n);
  return [end, end];
}

/** Testo con eventuali `@espressione`; `@@` è una `@` scritta e un commento `@*` finisce con il testo. */
function* textValue(text: string, from: number, to: number, kind: Kind): Generator<Name> {
  // Le transizioni non superano la fine del valore: il testo dopo si legge una volta sola.
  const bounded = text.slice(0, to);
  for (let at = from; at < to; at++) {
    if (text[at] !== "@") continue;
    if (text[at + 1] === "@") { at++; continue; }
    if (text[at + 1] === "*") { at = close(text, at + 2, "*@", to) - 1; continue; }
    if (alnum(text[at - 1]) && text[at + 1] !== "(") continue;
    const c = { at: at + 1 };
    yield* transition(bounded, c, false, kind);
    at = Math.max(c.at, at + 1) - 1;
  }
}

const caches = { cs: new WeakMap<Text, Cache>(), razor: new WeakMap<Text, Cache>(), cshtml: new WeakMap<Text, Cache>() };
type Cache = { names: Name[]; scan: Generator<Name> };

/** Nome da sottolineare in `pos`, senza consultare l'indice (REQ-512), con le regole del tipo di file. */
export function nameAt(doc: Text, pos: number, edge = false, kind: Kind = "cs"): Name | undefined {
  const cache = caches[kind];
  let data = cache.get(doc);
  if (!data) {
    const text = doc.toString();
    data = { names: [], scan: kind === "cs" ? code(text, 0, text.length, kind) : markup(text, { at: 0 }, false, kind) };
    cache.set(doc, data);
  }
  const { names } = data;
  while (!names.length || names[names.length - 1].to <= pos) {
    let next;
    try {
      next = data.scan.next();
    } catch {
      // Migliaia di blocchi annidati superano la pila: oltre quel punto i nomi non si riconoscono.
      data.scan = (function* () {})();
      break;
    }
    if (next.done) break;
    names.push(next.value);
  }
  let lo = 0, hi = names.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (names[mid].from <= pos) lo = mid + 1;
    else hi = mid;
  }
  const name = names[lo - 1];
  return name && (pos < name.to || edge && pos === name.to) ? name : undefined;
}
