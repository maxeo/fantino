// C# con i colori dei nomi come in Rider: metodi e campi privati distinti dagli altri nomi.
import { StreamLanguage, type StreamParser } from "@codemirror/language";
import { csharp as base } from "@codemirror/legacy-modes/mode/clike";

const CALL = /^(<[\w\s,.?[\]]+>)?\s*\(/;

export const csharpParser: StreamParser<unknown> = {
  ...base,
  token(stream, state) {
    const style = base.token(stream, state as never);
    if (style !== "variable" && style !== null) return style;
    const word = stream.current();
    if (/^_\w/.test(word)) return "propertyName";
    if (/^[A-Za-z]\w*$/.test(word) && stream.match(CALL, false)) return "variableName.function";
    return style;
  },
};

export const csharp = StreamLanguage.define(csharpParser);
