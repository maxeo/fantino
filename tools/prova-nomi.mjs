// Prova dal vivo la ricerca dei file per nome (Ctrl+Shift+N) su un progetto finto in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/prova-nomi.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pilota, sleep } from "./pilota.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-nomi-"));
const repo = join(base, "Bottega");
const files = {
  ".gitignore": "Generato.cs\n",
  "src/Ordini/OrdiniService.cs": "class OrdiniService {}\n",
  "src/Ordini/Index.razor": "<h1>Ordini</h1>\n",
  "src/Clienti/Index.razor": "<h1>Clienti</h1>\n",
  "src/Clienti/ClientiService.cs": "class ClientiService {}\n",
  "src/Generato.cs": "class Generato {}\n",
  "bin/Debug/OrdiniService.xml": "<x/>\n",
  "obj/Vecchio.cs": "class Vecchio {}\n",
  ".interno/Segreto.cs": "class Segreto {}\n",
  "Leggimi.md": "# Bottega\n",
  "İßProva.txt": "testo",
};
for (const [p, t] of Object.entries(files)) {
  mkdirSync(join(repo, p, ".."), { recursive: true });
  writeFileSync(join(repo, p), t);
}
execFileSync("git", ["init", "-q"], { cwd: repo });

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await pilota({ repo, out: process.env.FANTINO_SHOTS ?? base, data: join(base, "dati") }, async ({ js, until, key, type, cdp, shot }) => {
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.found = () => [...document.querySelectorAll("#names-list .nrow")].map((r) => r.querySelector(".name").textContent + "|" + r.querySelector(".dir").textContent);
    window.chosen = () => qs("#names-list .nrow.sel .name")?.textContent + "|" + qs("#names-list .nrow.sel .dir")?.textContent;
    window.search = (t) => { const i = qs("#names-text"); i.value = t; i.dispatchEvent(new Event("input")); };
  `);
  await key("n", { ctrl: true, shift: true });
  await until(`!qs("#names").hidden`);
  const box = await js(`(() => { const r = qs("#names").getBoundingClientRect(); return { center: r.left + r.width / 2, top: r.top, width: innerWidth }; })()`);
  check("REQ-7 REQ-156 Ctrl+Shift+N apre la casella in alto al centro", Math.abs(box.center - box.width / 2) < 2 && box.top < 120 && (await js(`document.activeElement === qs("#names-text")`)), JSON.stringify(box));
  check("REQ-156 suggerimento della casella", (await js(`qs("#names-text").placeholder`)) === "Cerca un file per nome");
  check("REQ-156 nessun pulsante per aprirla", !(await js(`[...document.querySelectorAll("button")].some((b) => /per nome/i.test(b.textContent + b.title))`)));

  await type("index");
  await until(`found().length === 2`);
  await shot("nomi-index");
  check("REQ-157 nome, parte trovata evidenziata e cartella in grigio", (await js(`found().join()`)) === "Index.razor|src/Clienti,Index.razor|src/Ordini" && (await js(`[...document.querySelectorAll("#names-list mark")].every((m) => m.textContent === "Index")`)), await js(`found().join()`));
  check("REQ-157 ogni risultato ha la sua icona", await js(`[...document.querySelectorAll("#names-list .nrow")].every((r) => r.querySelector(".ic"))`));
  await js(`search("ORDINI")`);
  check("REQ-157 senza distinguere maiuscole e minuscole, solo nel nome", (await js(`found().join()`)) === "OrdiniService.cs|src/Ordini", await js(`found().join()`));
  await js(`search("service")`);
  check("REQ-158 bin e obj restano fuori", (await js(`found().join()`)) === "ClientiService.cs|src/Clienti,OrdiniService.cs|src/Ordini", await js(`found().join()`));
  for (const t of ["generato", "segreto", "vecchio"]) {
    await js(`search(${JSON.stringify(t)})`);
    check(`REQ-158 REQ-160 "${t}" fuori indice: Nessun file trovato`, (await js(`found().length`)) === 0 && (await js(`qs("#names-list .empty")?.textContent`)) === "Nessun file trovato");
  }

  await js(`search("prova")`);
  check("REQ-157 evidenzia dopo İ e ß", await js(`qs("#names-list mark").textContent === "Prova"`));
  writeFileSync(join(repo, "Prova2.txt"), "testo");
  await until(`found().length === 2`);
  check("REQ-157 indice aggiornato a casella aperta", await js(`found().includes("Prova2.txt|")`));

  // Frecce e clic scelgono, Invio apre e l'albero si apre sul file.
  await js(`search("index")`);
  check("REQ-159 il primo risultato è già scelto", (await js(`chosen()`)) === "Index.razor|src/Clienti", await js(`chosen()`));
  await key("ArrowDown");
  check("REQ-159 freccia giù sceglie il successivo", (await js(`chosen()`)) === "Index.razor|src/Ordini", await js(`chosen()`));
  await js(`qs("#names-list .nrow").click()`);
  check("REQ-159 un clic sceglie senza aprire", (await js(`chosen()`)) === "Index.razor|src/Clienti" && !(await js(`qs("#names").hidden`)) && (await js(`document.querySelectorAll(".ftab").length`)) === 0);
  await key("ArrowDown");
  await key("Enter");
  await until(`qs(".ftab.on")?.title?.includes("Ordini")`);
  await sleep(300);
  check("REQ-159 Invio apre il file in una scheda e chiude la casella", await js(`qs("#names").hidden && qs(".ftab.on .name").textContent.startsWith("Index.razor")`));
  check("REQ-48 l'albero si apre sul file", (await js(`qs("#tree .row.sel")?.dataset.path`)) === "src/Ordini/Index.razor", await js(`qs("#tree .row.sel")?.dataset.path`));

  // Riaperta la casella è vuota; doppio clic apre.
  await key("n", { ctrl: true, shift: true });
  await until(`!qs("#names").hidden`);
  check("REQ-156 riaperta, la casella è vuota", (await js(`qs("#names-text").value`)) === "" && (await js(`qs("#names-list").hidden`)));
  await type("leggimi");
  await until(`found().length === 1`);
  await js(`qs("#names-list .nrow").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`qs(".ftab.on .name")?.textContent === "Leggimi.md"`);
  check("REQ-159 il doppio clic apre il file", await js(`qs("#names").hidden && qs("#tree .row.sel")?.dataset.path === "Leggimi.md"`));

  // Il menu del clic destro della casella non la chiude (REQ-12); Esc e un clic fuori sì, senza aprire nulla.
  await key("n", { ctrl: true, shift: true });
  await until(`!qs("#names").hidden`);
  await type("ordini");
  const at = await js(`(() => { const r = qs("#names-text").getBoundingClientRect(); return { x: r.left + 40, y: r.top + 10 }; })()`);
  for (const t of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type: t, ...at, button: "right", clickCount: 1 });
  await until(`qs("#menu:popover-open")`);
  check("REQ-12 menu del clic destro nella casella", (await js(`[...document.querySelectorAll("#menu button")].map((b) => b.firstChild.textContent).join()`)) === "Taglia,Copia,Incolla,Seleziona tutto" && !(await js(`qs("#names").hidden`)));
  await key("Escape");
  check("Esc chiude prima il menu, la casella resta", !(await js(`qs("#names").hidden`)));
  const tabs = await js(`document.querySelectorAll(".ftab").length`);
  await key("Escape");
  check("REQ-159 Esc chiude senza aprire nulla", (await js(`qs("#names").hidden`)) && (await js(`document.querySelectorAll(".ftab").length`)) === tabs);
  await key("n", { ctrl: true, shift: true });
  await until(`!qs("#names").hidden`);
  await type("ordini");
  const out = await js(`(() => { const r = qs("#tree").getBoundingClientRect(); return { x: r.left + 20, y: r.bottom - 20 }; })()`);
  for (const t of ["mousePressed", "mouseReleased"]) await cdp("Input.dispatchMouseEvent", { type: t, ...out, button: "left", clickCount: 1 });
  await sleep(100);
  check("REQ-159 un clic fuori chiude senza aprire nulla", (await js(`qs("#names").hidden`)) && (await js(`document.querySelectorAll(".ftab").length`)) === tabs);
});

await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
