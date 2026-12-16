// Markdown nell'editor (REQ-115): titoli, enfasi, elenchi, citazioni, collegamenti, tabelle e codice; nei blocchi
// di codice il testo prende i colori del linguaggio scritto dopo i tre apici. Si carica alla prima apertura di un .md.
import { Language, ParseContext, defineLanguageFacet } from "@codemirror/language";
import { type Input, Parser, Tree, NodeType, type TreeFragment } from "@lezer/common";
import { excessive, MAX_LENGTH } from "./limits";
import { GFM, parseCode, parser } from "@lezer/markdown";
import { codeLanguage } from "../editor/setup";

const data = defineLanguageFacet({ commentTokens: { block: { open: "<!--", close: "-->" } } });

// Senza linguaggio riconosciuto il blocco resta di un solo colore, quello del codice. Un linguaggio non ancora
// caricato salta il blocco, che si ricolora quando arriva (REQ-187).
const configured = parser.configure([GFM, parseCode({
  codeParser(info) {
    const l = codeLanguage(info);
    return l instanceof Promise ? ParseContext.getSkippingParser(l) : l?.parser ?? null;
  },
})]);

const guarded = new class extends Parser {
  createParse(input: Input, fragments: readonly TreeFragment[], ranges: readonly { from: number; to: number }[]) {
    if (input.length <= MAX_LENGTH && !excessive(input.read(0, input.length))) return configured.createParse(input, fragments, ranges);
    return {
      parsedPos: input.length, stoppedAt: null, stopAt() {},
      advance: () => new Tree(NodeType.none, [], [], input.length),
    };
  }
}();

export const markdown = new Language(data, guarded, [], "markdown");
