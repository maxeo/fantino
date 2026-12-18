import type { Text } from "@codemirror/state";

type Name = { from: number; to: number };
type Cursor = { at: number };
/**
 * Dove finisce il codice C#. `code`: a `end`. `hole`: graffa o `:` di una stringa interpolata con `hole` dollari.
 * `expr`: chiusura della prima parentesi. `header`: `{` fuori dalle parentesi o `;` (intestazione di `@if` e simili).
 * `block`: chiusura della prima graffa, con il markup Razor che può comparire dentro (REQ-541).
 */
type Mode = { kind: "code" | "hole" | "expr" | "header" | "block"; end: number; hole: number };
const reserved = new Set("abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while".split(" "));
const close = (text: string, from: number, end: string) => {
  const at = text.indexOf(end, from);
  return at < 0 ? text.length : at + end.length;
};
const space = (c: string) => c === " " || c === "\t" || c === "\n" || c === "\r" || c === "\f" || c === "\v";
const identStart = (c: string | undefined) => !!c && /[\p{L}_]/u.test(c);
const identChar = (c: string | undefined) => !!c && /[\p{L}\p{N}\p{M}\p{Cf}_]/u.test(c);
const alnum = (c: string | undefined) => !!c && /[\p{L}\p{N}]/u.test(c);
const lineEnd = (text: string, from: number) => {
  const at = text.indexOf("\n", from);
  return at < 0 ? text.length : at;
};

/** Primo carattere utile da `at` in avanti, saltando spazi e commenti; ogni commento finisce alla prima chiusura. */
function ahead(text: string, at: number): string {
  for (;;) {
    while (at < text.length && space(text[at])) at++;
    if (text.startsWith("/*", at)) at = close(text, at + 2, "*/");
    else if (text.startsWith("//", at)) at = close(text, at + 2, "\n");
    else return text[at] ?? "";
  }
}

/** Ultimo carattere prima di `at`, saltando gli spazi. */
function behind(text: string, at: number): string {
  while (at > 0 && space(text[at - 1])) at--;
  return text[at - 1] ?? "";
}

const tokens = /^[\t ]*#[^\n]*|\/\/[^\n]*|\/\*|@\*|@[<:]|(?:\$*@?|@\$+)("{3,}|")|'|@?[\p{L}_][\p{L}\p{N}\p{M}\p{Cf}_]*|\d[\p{L}\p{N}_]*|::|<(?=[A-Za-z!])|[()[\]{}:;]/gmu;
const OPEN = "([{", CLOSE = ")]}";

/**
 * Nomi del codice C# da `cursor.at` fino alla fine indicata da `mode`; `razor` vale nei file Razor. Restituisce, per
 * `header`, se si è fermato su una graffa.
 */
function* scan(text: string, cursor: Cursor, mode: Mode, razor = false): Generator<Name, boolean> {
  let depth = 0;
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
    const comment = token === "/*" || token === "@*" || token.startsWith("//") || token.trimStart().startsWith("#");
    start = comment ? was : token === ";" || token === "{" || token === "}" || token === ":" || token === ")" || token === "else" || token === "do";
    if (token === "/*") cursor.at = close(text, cursor.at, "*/");
    else if (token === "@*") {
      if (razor) cursor.at = close(text, cursor.at, "*@");
    } else if (m[1] || token === "'") {
      yield* literal(text, cursor, m[1] ?? token, token.includes("@"), token.split("$").length - 1, razor);
    } else if (mode.kind === "hole" && depth === 0 && (token === "}" || token === ":")) {
      if (token === ":") cursor.at = close(text, cursor.at, "}");
      for (let i = 1; i < mode.hole && text[cursor.at] === "}"; i++) cursor.at++;
      return false;
    } else if (mode.kind === "header" && depth <= 0 && (token === "{" || token === ";")) {
      if (token === "{") cursor.at = m.index;
      return token === "{";
    } else if (mode.kind === "block" && depth > 0 && razor && (token === "@<" || token === "@:" || token === "<" && was)) {
      // Markup dentro il codice: `<tag` all'inizio di un'istruzione, `@<tag`, `@:` testo fino a fine riga.
      if (token === "@:") cursor.at = lineEnd(text, cursor.at);
      else {
        cursor.at = m.index + (token === "@<" ? 1 : 0);
        yield* markup(text, cursor, true);
      }
      start = true;
    } else if (OPEN.includes(token) && token.length === 1) {
      if (mode.kind !== "block" || token === "{") depth++;
    } else if (CLOSE.includes(token) && token.length === 1) {
      if (mode.kind !== "block" || token === "}") depth--;
      if (depth === 0 && (mode.kind === "expr" || mode.kind === "block")) return false;
      depth = Math.max(0, depth);
    } else if (/^[@\p{L}_]/u.test(token) && !token.startsWith("@<") && !token.startsWith("@:")) {
      // `new (` o `: this(`, anche con un commento in mezzo come `new /* c */ (`.
      const constructor = /^(new|this|base)$/.test(token) && ahead(text, cursor.at) === "("
        && (token === "new" || behind(text, m.index) === ":");
      // Nei file Razor `@if` dentro un blocco è una parola chiave, non l'identificatore `if`.
      const keyword = reserved.has(token) || razor && token[0] === "@" && reserved.has(token.slice(1));
      if (!keyword || constructor) yield { from: m.index, to: cursor.at };
    }
  }
  if (cursor.at > mode.end || mode.kind === "code") cursor.at = Math.min(Math.max(cursor.at, mode.end), text.length);
  return false;
}

function* literal(text: string, cursor: Cursor, quote: string, verbatim: boolean, dollars: number, razor: boolean): Generator<Name> {
  // `@"""a"` è verbatim e comincia con una virgoletta raddoppiata: solo senza `@` tre virgolette aprono una raw.
  if (verbatim && quote.length >= 3) {
    cursor.at -= quote.length - 1;
    quote = '"';
  }
  const raw = quote.length >= 3;
  if (raw && !dollars) {
    cursor.at = close(text, cursor.at, quote);
  } else {
    while (cursor.at < text.length) {
      const c = text[cursor.at];
      if (!raw && !verbatim && c === "\n") return;
      if (!raw && !verbatim && c === "\\") cursor.at += 2;
      else if (verbatim && !raw && text.startsWith('""', cursor.at)) cursor.at += 2;
      else if (text.startsWith(quote, cursor.at)) { cursor.at += quote.length; break; }
      else if (dollars && c === "{") {
        const from = cursor.at;
        do cursor.at++; while (text[cursor.at] === "{");
        const count = cursor.at - from;
        if (count >= dollars && (dollars > 1 || count % 2 === 1)) yield* scan(text, cursor, { kind: "hole", end: text.length, hole: dollars }, razor);
      } else cursor.at++;
    }
  }
  if (text.startsWith("u8", cursor.at)) cursor.at += 2;
}

/** Codice C# tra `from` e `to`, con un cursore suo. */
function code(text: string, from: number, to: number, razor = true): Generator<Name, boolean> {
  return scan(text, { at: from }, { kind: "code", end: to, hole: 0 }, razor);
}

// Regole della lettura Razor del motore (`crates/fantino-core/src/nav/razor_scan.rs`), REQ-541 - REQ-545.
const CONTROL = new Set(["if", "for", "foreach", "while", "switch", "do", "try", "using", "lock", "code", "functions", "section", "else"]);
const LINE = new Set(["using", "inject", "inherits", "page", "implements", "namespace", "layout", "typeparam", "attribute", "model", "rendermode", "preservewhitespace", "addTagHelper", "removeTagHelper", "tagHelperPrefix"]);
const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);
/** Suffissi di `@bind` il cui valore è testo. */
const TEXT_SUFFIX = [":event", ":format", ":culture"];

function word(text: string, at: number): string {
  let end = at;
  while (alnum(text[end]) || text[end] === "_") end++;
  return text.slice(at, end);
}

/** Markup fino alla fine (`inner` falso) o fino alla chiusura dell'elemento aperto per primo. */
function* markup(text: string, cursor: Cursor, inner: boolean): Generator<Name> {
  let nest = 0;
  while (cursor.at < text.length) {
    const at = cursor.at, c = text[at];
    if (c === "<" && text.startsWith("<!--", at)) cursor.at = close(text, at + 4, "-->");
    else if (c === "<" && (/[A-Za-z]/.test(text[at + 1] ?? "") || text[at + 1] === "/")) {
      const closing = text[at + 1] === "/";
      const [selfClosing, name] = yield* tag(text, cursor, closing);
      if (closing) nest--;
      else if (!selfClosing && !VOID.has(name.toLowerCase())) nest++;
      if (inner && nest <= 0) return;
    } else if (c === "@" && text[at + 1] === "*") cursor.at = close(text, at + 2, "*@");
    else if (c === "@") {
      cursor.at++;
      // Un indirizzo email non è codice.
      if (!alnum(text[at - 1])) yield* transition(text, cursor, true);
    } else if (c === "}" && inner && nest === 0) return;
    else cursor.at++;
  }
}

/** Dopo una `@`: direttive e blocchi sono ammessi solo nel markup (`inMarkup`). */
function* transition(text: string, cursor: Cursor, inMarkup: boolean): Generator<Name> {
  const c = text[cursor.at];
  if (c === "@") cursor.at++;
  else if (c === "*") cursor.at = close(text, cursor.at + 1, "*@");
  else if (c === ":" && inMarkup) cursor.at = lineEnd(text, cursor.at);
  else if (c === "{") yield* scan(text, cursor, { kind: "block", end: text.length, hole: 0 }, true);
  else if (c === "(") yield* scan(text, cursor, { kind: "expr", end: text.length, hole: 0 }, true);
  else {
    const w = word(text, cursor.at);
    if (inMarkup && LINE.has(w) && !(w === "using" && ahead(text, cursor.at + w.length) === "(")) {
      // Direttiva su una riga: `@inherits Tipo`, `@inject Tipo Nome`...
      const end = lineEnd(text, cursor.at);
      yield* code(text, cursor.at + w.length, end);
      cursor.at = end;
    } else if (inMarkup && CONTROL.has(w)) yield* control(text, cursor, w);
    else yield* implicit(text, cursor);
  }
}

/** `@if (...) { ... } else { ... }`, `@foreach`, `@code { ... }` e gli altri blocchi. */
function* control(text: string, cursor: Cursor, w: string): Generator<Name> {
  if (w === "code" || w === "functions") {
    cursor.at += w.length;
    while (space(text[cursor.at])) cursor.at++;
    if (text[cursor.at] === "{") yield* scan(text, cursor, { kind: "block", end: text.length, hole: 0 }, true);
    return;
  }
  if (w === "section") {
    const brace = text.indexOf("{", cursor.at);
    cursor.at = brace < 0 ? text.length : brace + 1;
    yield* markup(text, cursor, true);
    if (text[cursor.at] === "}") cursor.at++;
    return;
  }
  // Intestazione fino alla graffa, blocco, poi gli eventuali rami `else`, `catch`, `finally`, `while`.
  while (yield* scan(text, cursor, { kind: "header", end: text.length, hole: 0 }, true)) {
    yield* scan(text, cursor, { kind: "block", end: text.length, hole: 0 }, true);
    let next = cursor.at;
    while (space(text[next])) next++;
    if (text[next] === "@") next++;
    if (!["else", "catch", "finally", "while"].includes(word(text, next))) return;
    cursor.at = next;
  }
}

/** `@nome.membro(argomenti)[indice]`, senza spazi fuori dalle parentesi. */
function* implicit(text: string, cursor: Cursor): Generator<Name> {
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
      yield* scan(text, c, { kind: "expr", end: text.length, hole: 0 }, true);
      at = c.at;
    } else break;
  }
  cursor.at = at;
}

/** Tag su `<`: nome e attributi. Restituisce se si chiude da solo e il nome. */
function* tag(text: string, cursor: Cursor, closing: boolean): Generator<Name, [boolean, string]> {
  cursor.at += closing ? 2 : 1;
  const from = cursor.at;
  while (alnum(text[cursor.at]) || "_.-:".includes(text[cursor.at] ?? " ")) cursor.at++;
  const name = text.slice(from, cursor.at);
  // Componente o elemento figlio che può essere un parametro `RenderFragment` (REQ-543, REQ-545).
  const component = /\p{Lu}/u.test(name[0] ?? "") || name.includes(".");
  if (component) yield { from, to: cursor.at };
  if (closing) {
    cursor.at = close(text, cursor.at, ">");
    return [false, name];
  }
  return [yield* attributes(text, cursor, component), name];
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
function* attributes(text: string, cursor: Cursor, component: boolean): Generator<Name, boolean> {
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
      yield* transition(text, cursor, false);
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
    const length = param.split(":")[0].length;
    if (length) yield { from: paramFrom, to: paramFrom + length };
    cursor.at = end;
    while (text[cursor.at] === " " || text[cursor.at] === "\t") cursor.at++;
    if (text[cursor.at] !== "=") continue;
    cursor.at++;
    while (space(text[cursor.at] ?? "x")) cursor.at++;
    const [from, to] = value(text, cursor);
    const at0 = text[from] === "@" ? 1 : 0;
    if (directive) {
      if (!TEXT_SUFFIX.some((s) => full.endsWith(s)) && full !== "formname") yield* code(text, from + at0, to);
    } else if (component) {
      // Senza `@` il valore è codice se il parametro non è `string`: lo decide il motore.
      if (at0) yield* code(text, from + 1, to);
      else if (!has(text, "@", from, to) && !full.includes(":")) yield* code(text, from, to);
      else yield* textValue(text, from, to);
    } else if (full === "asp-for" || full === "asp-items" || full === "for" || full === "model") {
      yield* code(text, from + at0, to);
    } else yield* textValue(text, from, to);
  }
}

/** Valore dell'attributo nel cursore, tra virgolette o fino a uno spazio: restituisce il testo interno. */
function value(text: string, cursor: Cursor): [number, number] {
  const q = text[cursor.at];
  if (q === '"' || q === "'") {
    const start = cursor.at + 1;
    // `"@(f("x"))"`: le virgolette dentro l'espressione non chiudono il valore.
    const inside = { at: start + 1 };
    if (text.startsWith("@(", start)) for (const _ of scan(text, inside, { kind: "expr", end: text.length, hole: 0 }, true));
    const end = text.indexOf(q, text.startsWith("@(", start) ? inside.at : start);
    const stop = end < 0 ? text.length : end;
    cursor.at = Math.min(stop + 1, text.length);
    return [start, stop];
  }
  const start = cursor.at;
  let end = start;
  while (end < text.length && !space(text[end]) && text[end] !== ">") end++;
  if (end > start && text[end - 1] === "/" && text[end] === ">") end--;
  cursor.at = end;
  return [start, end];
}

/** Testo con eventuali `@espressione`. */
function* textValue(text: string, from: number, to: number): Generator<Name> {
  for (let at = from; at < to; at++) {
    if (text[at] !== "@" || alnum(text[at - 1])) continue;
    const c = { at: at + 1 };
    yield* transition(text, c, false);
    at = Math.max(c.at, at + 1) - 1;
  }
}

const caches = [new WeakMap<Text, { names: Name[]; scan: Generator<Name> }>(), new WeakMap<Text, { names: Name[]; scan: Generator<Name> }>()];

/** Nome da sottolineare in `pos`, senza consultare l'indice (REQ-512). `razor` vale per i file `.razor` e `.cshtml`. */
export function nameAt(doc: Text, pos: number, edge = false, razor = false): Name | undefined {
  const cache = caches[razor ? 1 : 0];
  let data = cache.get(doc);
  if (!data) {
    const text = doc.toString();
    data = { names: [], scan: razor ? markup(text, { at: 0 }, false) : code(text, 0, text.length, false) };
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
