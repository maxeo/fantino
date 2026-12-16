// Markdown nell'editor (REQ-115): titoli, enfasi, elenchi, citazioni, collegamenti, tabelle e codice; nei blocchi
// di codice il testo prende i colori del linguaggio scritto dopo i tre apici. Si carica alla prima apertura di un .md.
import { Language, defineLanguageFacet } from "@codemirror/language";
import { GFM, parseCode, parser } from "@lezer/markdown";
import { codeLanguage } from "../editor/setup";

const data = defineLanguageFacet({ commentTokens: { block: { open: "<!--", close: "-->" } } });

// Senza linguaggio riconosciuto il blocco resta di un solo colore, quello del codice.
const configured = parser.configure([GFM, parseCode({ codeParser: (info) => codeLanguage(info)?.parser ?? null })]);

export const markdown = new Language(data, configured, [], "markdown");
