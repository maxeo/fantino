// Percorsi dei collegamenti e delle immagini dell'anteprima, e nomi dei titoli per i collegamenti `#sezione`.

/** Percorso dentro il progetto senza `.` e `..`; `undefined` se esce dal progetto. */
function normalize(path: string): string | undefined {
  const out: string[] = [];
  for (const part of path.split(/[\\/]+/)) {
    if (!part || part === ".") continue;
    if (part !== "..") out.push(part);
    else if (!out.pop()) return undefined;
  }
  return out.length ? out.join("/") : undefined;
}

/** Dove cercare il file indicato in un documento: prima rispetto al documento, poi rispetto al progetto.
 * Un percorso che comincia con `/` vale dal progetto. */
export function local(doc: string, target: string): string[] {
  let path = target.split(/[?#]/)[0];
  try {
    path = decodeURIComponent(path);
  } catch { /* resta com'è */ }
  if (!path) return [];
  const dir = doc.slice(0, Math.max(doc.lastIndexOf("/"), 0));
  const tries = /^[\\/]/.test(path) ? [path] : [dir ? `${dir}/${path}` : path, path];
  return [...new Set(tries.map(normalize).filter((p): p is string => !!p))];
}

/** Nome di un titolo come nei collegamenti di GitHub: «Prima parte!» diventa `prima-parte`. */
export function slug(text: string): string {
  return text.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").replace(/\s/g, "-");
}
