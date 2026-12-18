// Prova dei nomi da sottolineare con Ctrl (ui/src/nav/names.ts), senza finestra: node tools/e2e/navigation/names.mjs
// Node importa il file TypeScript togliendo i tipi.
import assert from "node:assert/strict";

const { nameAt } = await import(new URL("../../../ui/src/nav/names.ts", import.meta.url).href);

/** Nome sotto la prima occorrenza di `word` (o la `nth`-esima) nel testo. */
function at(src, word, nth = 1) {
  let pos = -1;
  for (let i = 0; i < nth; i++) pos = src.indexOf(word, pos + 1);
  assert(pos >= 0, `«${word}» non trovato`);
  const name = nameAt({ toString: () => src }, pos);
  return name ? src.slice(name.from, name.to) : undefined;
}

// REQ-520: `@"""` apre una stringa verbatim che comincia con una virgoletta; senza `@` tre virgolette aprono una raw.
assert.equal(at('var a = @"""Uno" + Due;', "Uno"), undefined);
assert.equal(at('var a = @"""Uno" + Due;', "Due"), "Due");
assert.equal(at('var a = """Raw "x" """ + Tre;', "Tre"), "Tre");
assert.equal(at('var a = """Raw "x" """ + Tre;', "Raw"), undefined);

// REQ-556: `new (` e `: this(` sono nomi anche con commenti in mezzo; `new /*a*/ T /*b*/ ()` no, il nome è `T`.
assert.equal(at("object o = new /* c */ ();", "new"), "new");
assert.equal(at("object o = new // riga\n ();", "new"), "new");
assert.equal(at("A() : this /* x */ (1) { }", "this"), "this");
assert.equal(at("object o = new /*a*/ T /*b*/ ();", "new"), undefined);
assert.equal(at("object o = new /*a*/ T /*b*/ ();", "T"), "T");

// Molti commenti dopo `new`: la scansione è lineare e resta sotto i 5 ms.
const many = "object o = new " + "/**/".repeat(1000) + " Type();";
const started = performance.now();
assert.equal(at(many, "new"), undefined);
assert.equal(at(many, "Type"), "Type");
const ms = performance.now() - started;
assert(ms < 5, `1.000 commenti in ${ms.toFixed(1)} ms`);
console.log(`Nomi: tutte le verifiche riuscite (1.000 commenti in ${ms.toFixed(2)} ms)`);
