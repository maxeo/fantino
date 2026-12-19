// Prova delle righe della tabella dei risultati e della risposta degli utilizzi (ui/src/nav/rows.ts), senza finestra: node tools/e2e/navigation/rows.mjs
// Node importa il file TypeScript togliendo i tipi.
import assert from "node:assert/strict";

const { RowSet, LIMIT, usageOrder, usagesOutcome, hierarchyTitle } = await import(new URL("../../../ui/src/nav/rows.ts", import.meta.url).href);

const row = (i, certain = true) => ({
  path: `Dir/File${String(i % 97).padStart(3, "0")}.cs`, line: 1 + Math.floor(i / 97), column: 5, len: 4,
  text: `int M${i}() => t.Nome;`, mark: [15, 19], kind: "field", certain, reason: null, project: "P", container: "C",
});
/** 3.000 righe in ordine sparso, una su dieci possibile, in 300 pacchetti da 10. */
const rows = Array.from({ length: 3000 }, (_, k) => row((k * 7919) % 3000, k % 10 !== 0));
const batches = Array.from({ length: 300 }, (_, b) => rows.slice(b * 10, b * 10 + 10));
const sorted = [...rows].sort(usageOrder);
const key = (t) => `${t.path}:${t.line}:${t.column}`;

// REQ-570, REQ-591: pacchetti accumulati senza ricopiare tutto, con le righe da mostrare dopo ogni pacchetto (un
// ridisegno per pacchetto è più di quanto fa la tabella, che ridisegna al più una volta per fotogramma).
const set = new RowSet(usageOrder);
const started = performance.now();
for (const b of batches) {
  set.add(b);
  set.shown();
}
const elapsed = performance.now() - started;
assert(elapsed < 50, `3.000 righe in 300 pacchetti in ${elapsed.toFixed(1)} ms`);
assert.equal(set.size, 3000);
assert.equal(set.matching, 3000);
assert.deepEqual(set.top.map(key), sorted.slice(0, LIMIT).map(key));
assert.equal(set.hidden(), 3000 - LIMIT);

// Il filtro vale per le righe nuove senza rileggere le altre, e per tutte quando cambia.
const filtered = new RowSet(usageOrder);
filtered.filter("M1");
for (const b of batches) filtered.add(b);
const expected = sorted.filter((t) => t.text.includes("M1"));
assert.equal(filtered.matching, expected.length);
assert.deepEqual(filtered.top.map(key), expected.slice(0, LIMIT).map(key));
filtered.filter("file005");
assert.deepEqual(filtered.top.map(key), sorted.filter((t) => t.path.includes("File005")).slice(0, LIMIT).map(key));

// REQ-565: la riga scelta resta la stessa quando arrivano righe che vengono prima, anche oltre le prime 500, e
// dopo la risposta finale, che porta oggetti nuovi con lo stesso file, riga e colonna.
// Le righe mostrate restano al più 500 (REQ-566): la scelta prende il posto dell'ultima, e ordine e gruppo dei
// possibili restano quelli.
const ordered = (list) => list.every((t, i) => i === 0 || usageOrder(list[i - 1], t) <= 0);
const chosen = new RowSet(usageOrder);
chosen.add(sorted.slice(2800, 2810));
chosen.chosen = chosen.top[3];
const picked = key(chosen.chosen);
assert(!chosen.chosen.certain, "la riga scelta della prova è un risultato possibile");
chosen.add(sorted.slice(0, 1000));
let shown = chosen.shown();
assert.equal(shown.length, LIMIT);
assert.equal(key(shown[chosen.index(shown)]), picked);
assert.equal(chosen.index(shown), LIMIT - 1);
assert.deepEqual(shown.slice(0, LIMIT - 1).map(key), sorted.slice(0, LIMIT - 1).map(key));
assert(ordered(shown), "righe mostrate fuori ordine");
assert.equal(chosen.hidden(), 1010 - LIMIT);
chosen.replace(sorted.map((t) => ({ ...t })));
shown = chosen.shown();
assert.equal(shown.length, LIMIT);
assert.equal(key(shown[chosen.index(shown)]), picked);
assert(ordered(shown), "righe mostrate fuori ordine dopo la risposta");
assert.equal(chosen.hidden(), 3000 - LIMIT);
// Una riga certa scelta oltre le prime resta tra i certi, prima dei possibili.
const certain = new RowSet(usageOrder);
const certainRows = sorted.filter((t) => t.certain);
certain.add(certainRows.slice(600, 601));
certain.chosen = certain.top[0];
certain.add(sorted);
shown = certain.shown();
assert.equal(shown.length, LIMIT);
assert.equal(key(shown[LIMIT - 1]), key(certainRows[600]));
assert(shown.every((t) => t.certain) && ordered(shown), "riga certa fuori dal suo gruppo");

// Le righe mostrate sono una copia: un pacchetto con righe che vengono prima, arrivato prima del ridisegno, non sposta
// quelle su cui valgono frecce e Invio.
const drawn = new RowSet(usageOrder);
drawn.add(sorted.slice(10, 20));
const lines = drawn.shown();
const before = lines.map(key);
drawn.add(sorted.slice(0, 5));
assert.deepEqual(lines.map(key), before, "righe disegnate cambiate da un pacchetto");
assert.equal(key(drawn.shown()[0]), key(sorted[0]));

// Dichiarazioni: righe già in ordine, mostrate così come arrivano.
const declarations = RowSet.of(sorted.slice(0, 3).reverse());
assert.deepEqual(declarations.shown().map(key), sorted.slice(0, 3).reverse().map(key));

// Risposta degli utilizzi: una risposta non più attuale (arrivata dopo Esc o dopo un altro comando) non salta mai,
// nemmeno se la ricerca è finita con un solo utilizzo; al più riempie la tabella ancora aperta.
const one = { certain: 1, possible: 0, complete: true };
assert.equal(usagesOutcome(one, true, false), "jump");
assert.equal(usagesOutcome(one, false, false), "close");
assert.equal(usagesOutcome(one, false, true), "fill");
assert.equal(usagesOutcome({ certain: 4, possible: 1, complete: true }, false, false), "close");
assert.equal(usagesOutcome({ certain: 4, possible: 1, complete: true }, true, false), "table");
assert.equal(usagesOutcome({ certain: 4, possible: 1, complete: false }, true, true), "fill");
assert.equal(usagesOutcome({ certain: 1, possible: 0, complete: false }, true, false), "close");
assert.equal(usagesOutcome({ certain: 0, possible: 0, complete: true }, true, false), "none");
assert.equal(usagesOutcome({ certain: 0, possible: 0, complete: true }, false, false), "close");
// Con il file di partenza cambiato si chiude anche la tabella aperta, che dopo Esc invece si riempie.
assert.equal(usagesOutcome({ certain: 4, possible: 1, complete: false }, false, true, true), "close");
assert.equal(usagesOutcome({ certain: 4, possible: 1, complete: true }, true, true, true), "close");
assert.equal(usagesOutcome(one, true, false, true), "close");

// REQ-571, REQ-572: titolo della tabella di Ctrl+U e Ctrl+Alt+B dal genere dei risultati.
assert.equal(hierarchyTitle("Ordine", false, "class"), "Tipi da cui eredita Ordine");
assert.equal(hierarchyTitle("Home", false, "component"), "Tipi da cui eredita Home");
assert.equal(hierarchyTitle("Salva", false, "method"), "Membri base di Salva");
assert.equal(hierarchyTitle("Salva", true, "method"), "Derivate di Salva");
assert.equal(hierarchyTitle("Documento", true, "class"), "Derivate di Documento");

console.log(`Righe della tabella: tutte le verifiche riuscite (3.000 righe in 300 pacchetti in ${elapsed.toFixed(1)} ms)`);
