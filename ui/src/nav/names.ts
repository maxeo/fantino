import type { Text } from "@codemirror/state";

type Name = { from: number; to: number };
type Cursor = { at: number };
const reserved = new Set("abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while".split(" "));
const close = (text: string, from: number, end: string) => {
  const at = text.indexOf(end, from);
  return at < 0 ? text.length : at + end.length;
};
const space = (c: string) => c === " " || c === "\t" || c === "\n" || c === "\r" || c === "\f" || c === "\v";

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

/** Riconosce solo i nomi da sottolineare, senza consultare l'indice. */
function* scan(text: string, cursor: Cursor, hole = 0): Generator<Name> {
  const tokens = /^[\t ]*#[^\n]*|\/\/[^\n]*|\/\*|(?:\$*@?|@\$+)("{3,}|")|'|@?[\p{L}_][\p{L}\p{N}\p{M}\p{Cf}_]*|\d[\p{L}\p{N}_]*|::|[()[\]{}:]/gmu;
  let depth = 0;
  while (cursor.at < text.length) {
    tokens.lastIndex = cursor.at;
    const m = tokens.exec(text);
    if (!m) return;
    const token = m[0];
    cursor.at = tokens.lastIndex;
    if (token === "/*") cursor.at = close(text, cursor.at, "*/");
    else if (m[1] || token === "'") {
      yield* literal(text, cursor, m[1] ?? token, token.includes("@"), token.split("$").length - 1);
    } else if (hole && depth === 0 && (token === "}" || token === ":")) {
      if (token === ":") cursor.at = close(text, cursor.at, "}");
      for (let i = 1; i < hole && text[cursor.at] === "}"; i++) cursor.at++;
      return;
    } else if (hole && "([{".includes(token)) depth++;
    else if (hole && ")]}".includes(token)) depth = Math.max(0, depth - 1);
    else if (/^[@\p{L}_]/u.test(token)) {
      // `new (` o `: this(`, anche con un commento in mezzo come `new /* c */ (`.
      const constructor = /^(new|this|base)$/.test(token) && ahead(text, cursor.at) === "("
        && (token === "new" || behind(text, m.index) === ":");
      if (!reserved.has(token) || constructor) yield { from: m.index, to: cursor.at };
    }
  }
}

function* literal(text: string, cursor: Cursor, quote: string, verbatim: boolean, dollars: number): Generator<Name> {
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
        if (count >= dollars && (dollars > 1 || count % 2 === 1)) yield* scan(text, cursor, dollars);
      } else cursor.at++;
    }
  }
  if (text.startsWith("u8", cursor.at)) cursor.at += 2;
}

const cache = new WeakMap<Text, { names: Name[]; scan: Generator<Name> }>();

export function nameAt(doc: Text, pos: number, edge = false): Name | undefined {
  let data = cache.get(doc);
  if (!data) {
    data = { names: [], scan: scan(doc.toString(), { at: 0 }) };
    cache.set(doc, data);
  }
  const { names } = data;
  while (!names.length || names[names.length - 1].to <= pos) {
    const next = data.scan.next();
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
