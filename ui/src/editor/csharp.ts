// C# con i colori dei nomi come in Rider: metodi, proprietà e campi privati distinti dagli altri nomi (REQ-116).
// Si guarda solo la riga: senza il compilatore non si sa se un nome è davvero una proprietà.
import { StreamLanguage, type StreamParser, type StringStream } from "@codemirror/language";
import { csharp as base } from "@codemirror/legacy-modes/mode/clike";

const CALL = /^(<[\w\s,.?[\]]+>)?\s*\(/;
/** Nomi qualificati e non membri: `using`, `namespace`, attributi dell'assembly e tipi di base. */
const QUALIFIED = /^\s*(global\s+)?(using\s+(static\s+)?[\w.]+\s*[;=]|namespace\s)|^\s*\[assembly:|\b(class|struct|record|interface)\s+\w+[^{]*:/;
/** Dopo un tipo scritto per esteso c'è un altro nome: `System.Text.Rune lettera`, `A.Lista<B> voci`. */
const TYPE = /^(\.\w+)*(<[\w\s,.?[\]<>]+>)?(\[,*\])*\??\s+(?!(is|as|and|or|not|switch|with|when|in|on|equals|by|into|select|where|orderby|ascending|descending|join|let|from|group)\b)[A-Za-z_]|^(\.\w+)*<[\w\s,.?[\]<>]+>|^(\.\w+)*\??>/;
const MODIFIER = /^\s*(\[[^\]]*\]\s*)*((public|private|protected|internal|static|virtual|override|abstract|sealed|new|required|readonly|partial|extern|unsafe)\s+)+[^=(]*$/;

/** Proprietà o campo: dopo un punto, dove è dichiarata, o assegnata fra le graffe di un oggetto nuovo. */
function isMember(stream: StringStream): boolean {
  const before = stream.string.slice(0, stream.start);
  const after = stream.string.slice(stream.pos);
  if (/(^|[^.])\.\s*$/.test(before)) return !QUALIFIED.test(stream.string) && !TYPE.test(after);
  if (!/^[A-Z]/.test(stream.current())) return false;
  if (/^\s*=(?![=>])/.test(after) && /(^|[{,;])\s*$/.test(before)) return true;
  return /^\s*(\{\s*(\[|get\b|set\b|init\b|(private|protected|internal)\s)|=>|$)/.test(after) && /[\w>?\])]\s+$/.test(before) && MODIFIER.test(before)
    && !/\b(class|struct|record|interface|enum|event|delegate|operator|namespace)\b/.test(before);
}

export const csharpParser: StreamParser<unknown> = {
  ...base,
  token(stream, state) {
    const style = base.token(stream, state as never);
    const word = stream.current();
    // Anche un membro che si chiama come un tipo, per esempio `riga.Object`.
    if (style === "type" && /^[A-Z]/.test(word) && stream.string[stream.start - 1] === "." && !stream.match(CALL, false) && isMember(stream)) return "propertyName";
    if (style !== "variable" && style !== null) return style;
    if (word === ";" || word === ",") return "separator.special";
    if (/^_\w/.test(word)) return "propertyName";
    if (/^[A-Za-z]\w*$/.test(word) && stream.match(CALL, false)) return "variableName.function";
    if (/^[A-Za-z]\w*$/.test(word) && isMember(stream)) return "propertyName";
    return style;
  },
};

export const csharp = StreamLanguage.define(csharpParser);
