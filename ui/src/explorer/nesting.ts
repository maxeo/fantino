// Raggruppamento dei file collegati, con le stesse coppie di Rider e Visual Studio.
// Ogni regola: file figlio -> possibili file padre, in ordine di preferenza.
const RULES: [RegExp, string[]][] = [
  [/^(.+\.(?:razor|cshtml|xaml|axaml))\.(?:cs|css|scss|js|ts)$/i, ["$1"]],
  [/^(.+)\.designer\.(cs|vb)$/i, ["$1.$2", "$1.resx", "$1.settings"]],
  [/^(.+)\.[a-z]{2}(?:-[a-z]{2,4})?\.resx$/i, ["$1.resx"]],
  [/^(.+)\.resx$/i, ["$1.cs", "$1.razor"]],
  [/^(.+)\.min\.(js|css)$/i, ["$1.$2"]],
  [/^(.+)\.map$/i, ["$1"]],
  [/^(appsettings)\..+\.json$/i, ["$1.json"]],
];

/** File padre -> figli. I file senza padre non compaiono tra i valori. */
export function nest(files: string[]): Map<string, string[]> {
  const names = new Map(files.map((f) => [f.toLowerCase(), f]));
  const children = new Map<string, string[]>();
  for (const file of files) {
    for (const [rule, parents] of RULES) {
      if (!rule.test(file)) continue;
      const parent = parents.map((p) => names.get(file.replace(rule, p).toLowerCase())).find((p) => p && p !== file);
      if (!parent) continue;
      children.set(parent, [...(children.get(parent) ?? []), file]);
      break;
    }
  }
  return children;
}
