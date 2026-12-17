// Prova dal vivo scorciatoie tolte (REQ-7), testi e errori in italiano (REQ-6), motivo della sola lettura (REQ-102) e
// colori di .mjs e .cjs (REQ-113), su un progetto finto in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/texts.mjs
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-testi-"));
const repo = join(base, "Banco");
const files = {
  "Righe.cs": "class Righe\n{\n    int uno;\n    int uno2;\n}\n",
  "Cassa.cs": "using Banco.Testi;\nclass Cassa\n{\n    public int Totale { get; set; }\n    void Somma(Banco.Voce voce, int altro)\n    {\n        voce.Prezzo = altro;\n    }\n}\n",
  "modulo.mjs": "export const valore = 1;\n",
  "vecchio.cjs": "const fs = require(\"fs\");\n",
  "controllo.txt": "prima\x01dopo\n",
  "trova.txt": "cerca qui\n",
  "trova2.txt": "cerca anche qui\n",
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(repo, p, ".."), { recursive: true });
  writeFileSync(join(repo, p), t);
}
// UTF-8 con BOM ma con un byte non valido: si legge, ma in sola lettura.
writeFileSync(join(repo, "rotto.txt"), Buffer.from([0xef, 0xbb, 0xbf, 0x61, 0xff, 0x62, 0x0a]));

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await launchApp({ repo, out: base, data: join(base, "dati") }, async ({ js, until, key, cdp, text }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.row = (p) => qs('#tree .row[data-path="' + p + '"]');
    window.open = (p) => row(p).dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    window.doc = () => [...document.querySelectorAll("#editor .cm-line")].map((l) => l.textContent).join("\\n");
  `);
  await until(`!!row("Righe.cs")`);

  // REQ-7: le scorciatoie di CodeMirror che in Rider fanno altro non fanno nulla.
  await js(`open("Righe.cs")`);
  await until(`qs(".ftab.on .name")?.textContent === "Righe.cs" && qs("#editor .cm-content")?.contentEditable === "true"`);
  const before = await js(`doc()`);
  await js(`qs("#editor .cm-content").focus()`);
  for (const [k, mods] of [["g", { ctrl: true }], ["g", { ctrl: true, shift: true }], ["g", { ctrl: true, alt: true }], ["m", { ctrl: true }]]) {
    await key(k, mods);
    await sleep(100);
  }
  check("REQ-7 Ctrl+G, Ctrl+Shift+G, Ctrl+Alt+G e Ctrl+M non cambiano il testo", (await js(`doc()`)) === before, await js(`doc()`));
  check("REQ-7 nessuna finestra o pannello aperto, nessuna selezione aggiunta", await js(`!qs(".cm-dialog, .cm-panel, dialog[open]") && document.querySelectorAll(".cm-selectionBackground").length === 0 && location.protocol !== "about:"`));
  check("la pagina è ancora Fantino", await js(`!!qs("#tree") && document.activeElement === qs("#editor .cm-content")`));

  // REQ-6: i linguaggi di Fantino non ripiegano blocchi; nel margine resta solo lo spaziatore, che ha il titolo in italiano.
  const titles = await js(`[...document.querySelectorAll("#editor .cm-foldGutter [title]")].map((e) => e.title).join()`);
  check("REQ-6 margine del ripiegamento in italiano", titles === "Riapri il blocco", titles);
  await js(`open("controllo.txt")`);
  await until(`!!qs("#editor .cm-specialChar")`);
  check("REQ-6 carattere di controllo", (await js(`qs("#editor .cm-specialChar").title`)).startsWith("Carattere di controllo"), await js(`qs("#editor .cm-specialChar").title`));

  // REQ-102: motivo della sola lettura nel lucchetto e, provando a scrivere, nella barra di stato.
  await js(`open("rotto.txt")`);
  await until(`qs(".ftab.on .name")?.textContent === "rotto.txt" && !!qs(".ftab.on .lock")`);
  const reason = "File in sola lettura: il file contiene byte non validi per la sua codifica";
  check("REQ-102 il lucchetto dice il motivo", (await js(`qs(".ftab.on .lock").title`)) === reason, await js(`qs(".ftab.on .lock").title`));
  await js(`qs("#editor .cm-content").focus()`);
  await cdp("Input.insertText", { text: "x" });
  await until(`qs("#status").textContent.startsWith("File in sola lettura")`);
  check("REQ-102 scrivendo, la barra di stato dice il motivo", (await text("#status")) === reason, await text("#status"));

  // REQ-113: .mjs e .cjs colorati come JavaScript.
  for (const f of ["modulo.mjs", "vecchio.cjs"]) {
    await js(`open(${JSON.stringify(f)})`);
    await until(`qs(".ftab.on .name")?.textContent === ${JSON.stringify(f)} && !!qs("#editor .cm-line span")`).catch(() => {});
    const kw = await js(`[...document.querySelectorAll("#editor .cm-line span")].filter((s) => s.textContent === "const" && !s.firstElementChild).map((s) => getComputedStyle(s).color).join()`);
    check(`REQ-113 ${f} colorato come JavaScript`, kw === "rgb(204, 120, 50)", kw);
  }

  // REQ-116: proprietà, virgole e punti e virgola del C# come in Rider.
  await js(`open("Cassa.cs")`);
  await until(`qs(".ftab.on .name")?.textContent === "Cassa.cs" && !!qs("#editor .cm-line span")`);
  const colorOf = (word) => js(`(() => { const s = [...document.querySelectorAll("#editor .cm-line span")].find((s) => s.textContent === ${JSON.stringify(word)} && !s.firstElementChild); return s ? getComputedStyle(s).color : ""; })()`);
  for (const [word, want] of [["Totale", "rgb(167, 130, 187)"], ["Prezzo", "rgb(167, 130, 187)"], ["Somma", "rgb(255, 198, 109)"], [";", "rgb(204, 120, 50)"], [",", "rgb(204, 120, 50)"], ["Testi", ""], ["Voce", ""]]) {
    const got = await colorOf(word);
    // I nomi di namespace e tipi restano del colore del testo.
    check(`REQ-116 C#: «${word}»`, want ? got === want : !got || got === "rgb(207, 210, 213)", got);
  }

  // REQ-6: errori della ricerca nei file in italiano.
  const info = async (q, { regex = false, mask = "" } = {}) => {
    await js(`(() => {
      if (!qs("#search").open) qs("#btn-search").click();
      qs("#regex").checked = ${regex};
      qs("#mask").value = ${JSON.stringify(mask)};
      qs("#info").textContent = "";
      const q = qs("#q");
      q.value = ${JSON.stringify(q)};
      q.dispatchEvent(new Event("input"));
    })()`);
    await until(`qs("#info").textContent !== ""`);
    return text("#info");
  };
  let m = await info("(cerca", { regex: true });
  check("REQ-6 REQ-150 espressione regolare non valida in italiano", m === "Espressione regolare non valida: gruppo non chiuso", m);
  m = await info("cerca", { mask: "*.{txt" });
  check("REQ-6 REQ-151 filtro non valido in italiano", m === "Filtro non valido «*.{txt»: manca la } che chiude le alternative", m);
  m = await info("cerca");
  check("la ricerca valida trova i file", m.startsWith("2 risultati"), m);
  await until(`!!qs("#preview .cm-editor")`);
  rmSync(join(repo, "trova2.txt"));
  await sleep(300);
  await js(`[...document.querySelectorAll(".hit")].find((h) => h.textContent.includes("anche"))?.click()`);
  await until(`(qs("#preview")?.textContent ?? "").includes("non trovati")`).catch(() => {});
  check("REQ-6 REQ-155 file eliminato: il motivo nell'anteprima è in italiano", (await text("#preview")).includes("file o cartella non trovati"), await text("#preview"));
  await key("Escape");
});

await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
