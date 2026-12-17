// Testo con le parti cercate evidenziate.

/** `words`: parole in minuscolo. */
export function marked(className: string, text: string, words: string[]): HTMLElement {
  const out = document.createElement("span");
  out.className = className;
  const lower = text.toLowerCase();
  const hit = new Uint8Array(text.length);
  for (const w of words) for (let i = lower.indexOf(w); i >= 0; i = lower.indexOf(w, i + 1)) hit.fill(1, i, i + w.length);
  for (let from = 0, i = 1; i <= text.length; i++) {
    if (i < text.length && hit[i] === hit[from]) continue;
    const part = text.slice(from, i);
    if (hit[from]) {
      const mark = document.createElement("mark");
      mark.textContent = part;
      out.append(mark);
    } else out.append(part);
    from = i;
  }
  return out;
}
