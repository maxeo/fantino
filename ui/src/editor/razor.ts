// Colorazione Razor con una pila di contesti: markup, tag, attributi e C# si annidano
// come nel linguaggio. Il markup dentro al C# finisce quando si chiude il suo elemento.
import { StreamLanguage, type StreamParser, StringStream } from "@codemirror/language";
import type { Text } from "@codemirror/state";
import { csharpParser as csharp } from "./csharp";

const CONTROL = /^(if|else|for|foreach|while|switch|do|try|catch|finally|using|lock|code|functions)\b/;
const LINE_DIRECTIVE = /^(using(?!\s*\()|inject|inherits|page|implements|namespace|layout|typeparam|attribute|model|rendermode|preservewhitespace|addTagHelper)\b/;
const VOID = /^(area|base|br|col|embed|hr|img|input|link|meta|source|track|wbr)$/i;

type Cs = { tokenize?: unknown };

type Frame =
  /** `nest`: elementi aperti. `inner`: markup dentro al C#, finisce quando `nest` torna a 0. */
  | { kind: "html"; nest: number; inner: boolean }
  | { kind: "tag"; name: string; closing: boolean }
  | { kind: "string"; quote: string }
  | { kind: "comment" | "rcomment" }
  /** `block`: termina con la } finale. `expr`: termina alla chiusura della parentesi. `line`: a fine riga. */
  | { kind: "cs"; until: "block" | "expr" | "line"; depth: number; cs: Cs };

interface State { stack: Frame[] }

const newCs = (until: "block" | "expr" | "line"): Frame => ({ kind: "cs", until, depth: 0, cs: csharp.startState!(4) as Cs });

/** Dopo una @ nel markup o nel valore di un attributo. */
function afterAt(stream: StringStream, state: State, inMarkup: boolean): string {
  const push = (f: Frame) => state.stack.push(f);
  if (stream.match("*")) { push({ kind: "rcomment" }); return "comment"; }
  if (stream.match("@")) return "string";
  if (inMarkup && stream.match(":")) return "keyword";
  if (inMarkup && stream.match(LINE_DIRECTIVE)) { push(newCs("line")); return "keyword"; }
  if (inMarkup && (stream.peek() === "{" || stream.match(CONTROL))) { push(newCs("block")); return "keyword"; }
  if (stream.peek() === "(") { push(newCs("expr")); return "keyword"; }
  stream.match(/^(await\s+)?\w+(\??\.\w+)*/);
  if (stream.peek() === "(" || stream.peek() === "[") push(newCs("expr"));
  return "variableName.special";
}

function csToken(stream: StringStream, state: State, f: Extract<Frame, { kind: "cs" }>): string | null {
  if (!f.cs.tokenize && f.until !== "line") {
    if (stream.match("@*")) { state.stack.push({ kind: "rcomment" }); return "comment"; }
    if (stream.match(/^@(?=<[A-Za-z])/)) { state.stack.push({ kind: "html", nest: 0, inner: true }); return "keyword"; }
    if (f.until === "block" && stream.match(/^<(?=[A-Za-z!])/, false) && /(^|[{};])\s*$/.test(stream.string.slice(0, stream.pos))) {
      state.stack.push({ kind: "html", nest: 0, inner: true });
      return null;
    }
    if (stream.match(/^@(?=(if|for|foreach|while|switch|using|lock)\b)/)) return "keyword";
  }
  const from = stream.pos;
  const style = csharp.token!(stream, f.cs as never) as string | null;
  if (style === "string" || style === "comment") return style;
  for (const c of stream.string.slice(from, stream.pos)) {
    if ("({[".includes(c)) f.depth++;
    else if (")}]".includes(c)) {
      f.depth--;
      if (f.depth > 0 || (f.until === "block" && c !== "}")) continue;
      if (f.until === "expr" || (f.until === "block" && !stream.match(/^\s*(else|catch|finally|while)\b/, false))) {
        state.stack.pop();
        break;
      }
    }
  }
  return style;
}

const copy = (f: Frame): Frame => (f.kind === "cs" ? { ...f, cs: { ...f.cs } } : { ...f });

const parser: StreamParser<State> = {
  name: "razor",
  startState: () => ({ stack: [{ kind: "html", nest: 0, inner: false }] }),
  copyState: (s) => ({ stack: s.stack.map(copy) }),
  token(stream, state) {
    let f = state.stack[state.stack.length - 1];
    if (stream.sol() && f.kind === "cs" && f.until === "line") {
      state.stack.pop();
      f = state.stack[state.stack.length - 1];
    }
    switch (f.kind) {
      case "comment":
      case "rcomment": {
        const end = f.kind === "comment" ? "-->" : "*@";
        if (stream.skipTo(end)) { stream.match(end); state.stack.pop(); } else stream.skipToEnd();
        return "comment";
      }
      case "cs":
        if (stream.eatSpace()) return null;
        return csToken(stream, state, f);
      case "string": {
        if (stream.eat("@")) return afterAt(stream, state, false);
        if (stream.eat(f.quote)) { state.stack.pop(); return "string"; }
        while (!stream.eol() && stream.peek() !== f.quote && stream.peek() !== "@") stream.next();
        return "string";
      }
      case "tag": {
        if (stream.eatSpace()) return null;
        if (!f.name) {
          stream.match(/^[\w.\-:]+/);
          f.name = stream.current();
          return "tagName";
        }
        if (stream.match(/^\/?>/)) {
          state.stack.pop();
          const html = state.stack[state.stack.length - 1];
          if (html.kind === "html") {
            if (f.closing) html.nest--;
            else if (stream.current() === ">" && !VOID.test(f.name)) html.nest++;
            if (html.inner && html.nest <= 0) state.stack.pop();
          }
          return "angleBracket";
        }
        if (stream.match(/^["']/)) { state.stack.push({ kind: "string", quote: stream.current() }); return "string"; }
        if (stream.match(/^@[\w\-:.]+(?=\s*=)/) || stream.match(/^@\w+[:\-][\w\-:.]+/)) return "keyword";
        if (stream.eat("@")) return afterAt(stream, state, false);
        if (stream.match(/^[\w\-:.]+/)) return "attributeName";
        stream.next();
        return null;
      }
      case "html": {
        if (stream.sol()) stream.eatSpace();
        if (stream.match(/^(else|catch|finally)\b(?=\s*(\(|\{|if\b|$))/, false) && !stream.string.slice(0, stream.pos).trim()) {
          if (stream.pos > stream.start) return null;
          state.stack.push(newCs("block"));
          return csToken(stream, state, state.stack[state.stack.length - 1] as Extract<Frame, { kind: "cs" }>);
        }
        if (stream.pos > stream.start) return null;
        if (stream.match("<!--")) { state.stack.push({ kind: "comment" }); return "comment"; }
        if (stream.match(/^<\/?(?=[A-Za-z])/)) {
          state.stack.push({ kind: "tag", name: "", closing: stream.current() === "</" });
          return "angleBracket";
        }
        if (stream.eat("@")) return afterAt(stream, state, true);
        stream.next();
        stream.eatWhile(/[^<@]/);
        return null;
      }
    }
  },
  languageData: { commentTokens: { block: { open: "@*", close: "*@" } } },
};

export const razor = StreamLanguage.define(parser);

/** Se in `pos` c'è codice C# o markup: si ripercorre il file, che in Razor è corto. */
export function razorPlace(doc: Text, pos: number): "code" | "markup" {
  const state = parser.startState!(4);
  const last = doc.lineAt(pos);
  for (let n = 1; n <= last.number; n++) {
    const line = doc.line(n);
    const end = n < last.number ? line.length : pos - line.from;
    const stream = new StringStream(line.text, 4, 4);
    while (stream.pos < end) {
      stream.start = stream.pos;
      // Come fa CodeMirror: un passo può cambiare solo lo stato, senza avanzare.
      for (let i = 0; i < 10 && stream.pos === stream.start; i++) parser.token(stream, state);
      if (stream.pos === stream.start) stream.next();
    }
  }
  let i = state.stack.length - 1;
  const top = state.stack[i];
  // Una direttiva finisce con la sua riga.
  if (pos === last.from && top.kind === "cs" && top.until === "line") i--;
  return state.stack[i].kind === "cs" ? "code" : "markup";
}
