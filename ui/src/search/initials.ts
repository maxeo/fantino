// Ricerca dei file per iniziali delle parole del nome (REQ-157): «gp» e «gespre» trovano GestionePresenze.cs.

/** Tipo di carattere per le regole delle parole; i caratteri ASCII, quasi tutti, senza espressioni regolari. */
const UPPER = 1, LETTER = 2, DIGIT = 3, SEPARATOR = 4, OTHER = 0;
function kind(c: string): number {
  const u = c.charCodeAt(0);
  if (u < 0x80) {
    if (u >= 65 && u <= 90) return UPPER;
    if (u >= 97 && u <= 122) return LETTER;
    if (u >= 48 && u <= 57) return DIGIT;
    return u === 46 || u === 45 || u === 95 || u === 32 ? SEPARATOR : OTHER;
  }
  return /\p{Lu}|\p{Lt}/u.test(c) ? UPPER : /\p{L}/u.test(c) ? LETTER : OTHER;
}

/** Vero se le lettere di `query` compaiono in `lower` nello stesso ordine: scarta subito quasi tutti i nomi. */
function subsequence(lower: string, query: string): boolean {
  let j = 0;
  for (let i = 0; i < lower.length && j < query.length; i++) if (lower.charCodeAt(i) === query.charCodeAt(j)) j++;
  return j === query.length;
}

/**
 * Parti del nome trovate per iniziali, come coppie inizio e fine nel nome (unità UTF-16); `undefined` se il nome non
 * corrisponde. `query` è in minuscolo: ogni suo pezzo è l'inizio di una parola, in parole consecutive a partire da
 * una qualsiasi. Una parola comincia con una maiuscola, con una cifra dopo una lettera o dopo `.`, `-`, `_` e spazio.
 */
export function initials(name: string, query: string, lower = name.toLowerCase()): number[] | undefined {
  if (!query || !subsequence(lower, query)) return undefined;
  // Testo in minuscolo, inizio delle parole in quel testo e, se le posizioni non coincidono, carattere del nome per
  // ogni sua unità: «İ» in minuscolo diventa due unità, che rimandano entrambe allo stesso carattere.
  let text = lower;
  let from: number[] | undefined;
  const words: number[] = [];
  if (lower.length !== name.length) {
    text = "";
    from = [];
  }
  let prev = OTHER;
  for (let i = 0; i < name.length; ) {
    const wide = name.charCodeAt(i) >= 0xd800 && name.charCodeAt(i) < 0xdc00;
    const c = wide ? name.slice(i, i + 2) : name[i];
    const k = kind(c);
    const start = from ? text.length : i;
    // Comincia una parola: maiuscola, cifra dopo una lettera, qualsiasi carattere dopo `.`, `-`, `_` e spazio.
    if (i === 0 || k === UPPER || (k === DIGIT && (prev === UPPER || prev === LETTER)) || (prev === SEPARATOR && k !== SEPARATOR)) {
      words.push(start);
    }
    if (from) {
      const l = c.toLowerCase();
      for (let n = 0; n < l.length; n++) from.push(i);
      text += l;
    }
    prev = k;
    i += c.length;
  }
  const m = query.length;
  const pieces: number[] = [];
  /** Stati già provati senza successo: parola da cui ripartire e lettere già trovate. */
  const failed = new Set<number>();
  const walk = (w: number, j: number): boolean => {
    if (j === m) return true;
    if (w >= words.length || failed.has(w * (m + 1) + j)) return false;
    const start = words[w];
    const end = words[w + 1] ?? text.length;
    let len = 0;
    while (start + len < end && j + len < m && text.charCodeAt(start + len) === query.charCodeAt(j + len)) len++;
    // Prima i pezzi più lunghi: «gespre» evidenzia «Ges» e «Pre».
    for (; len > 0; len--) {
      pieces.push(start, start + len);
      if (walk(w + 1, j + len)) return true;
      pieces.length -= 2;
    }
    failed.add(w * (m + 1) + j);
    return false;
  };
  for (let w = 0; w < words.length; w++) {
    if (text.charCodeAt(words[w]) !== query.charCodeAt(0) || !walk(w, 0)) continue;
    if (!from) return pieces;
    // Da unità in minuscolo a caratteri interi del nome.
    return pieces.map((p, k) => (k % 2 ? from[p - 1] + (name.codePointAt(from[p - 1])! > 0xffff ? 2 : 1) : from[p]));
  }
  return undefined;
}
