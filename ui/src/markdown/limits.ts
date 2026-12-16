// Verifica prima di entrare nel parser, anche per la colorazione nell'editor.
export const MAX_LENGTH = 2_000_000;
export function excessive(text: string): boolean {
  if (text.length > MAX_LENGTH) return true;
  let lines = 0, marks = 0, inLine = 0, width = 0, last = "";
  // Le immagini scritte nel documento sono lunghe ma semplici da leggere.
  for (const ch of text.replace(/;base64,[A-Za-z0-9+/=]+/g, "")) {
    // Le file di trattini separano le intestazioni delle tabelle larghe: contano una volta.
    const repeated = ch === "-" && last === "-";
    last = ch;
    if (ch === "\n") {
      if (++lines > 30_000) return true;
      inLine = width = 0;
      continue;
    }
    if (++width > 32_768) return true;
    if (!repeated && "><|[]()*_~-+`".includes(ch)) {
      if (++marks > 90_000 || ++inLine > 512) return true;
    }
  }
  return false;
}
