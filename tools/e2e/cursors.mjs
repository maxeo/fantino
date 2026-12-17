// Prova dal vivo i cursori multipli dell'editor su un progetto finto creato in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova/release/fantino.exe node tools/e2e/cursors.mjs
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-cursori-"));
const repo = join(base, "Negozio");
mkdirSync(repo);
writeFileSync(join(repo, "note.txt"), "testo\n");
let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await launchApp({ repo, out: base, data: join(base, "dati") }, async ({ js, until, key, type, cdp }) => {
  // La finestra di prova può non essere in primo piano: la pagina si comporta come se lo fosse.
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
  await js(`window.text = () => [...document.querySelectorAll("#editor .cm-line")].map((l) => l.textContent).join("\\n")`);
  await until(`!!document.querySelector("#tree .row[data-path='note.txt']")`);
  await js(`document.querySelector("#tree .row[data-path='note.txt']").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))`);
  await until(`document.querySelector(".ftab.on .name")?.textContent === "note.txt"`);

  // REQ-179: più cursori con Alt, con il puntatore vero
  await js(`document.querySelector("#editor .cm-content").focus()`);
  await key("a", { ctrl: true });
  await type("abcd\nefgh\nijkl");
  await sleep(200);
  /** Punto della pagina sulla riga `n`, prima del carattere `col`. */
  const point = (n, col) => js(`(() => { const r = document.createRange(); const l = document.querySelectorAll("#editor .cm-line")[${n}]; const w = document.createTreeWalker(l, NodeFilter.SHOW_TEXT); let left = ${col}, x; while ((x = w.nextNode()) && left >= x.length) left -= x.length; r.setStart(x, left); r.setEnd(x, left + 1); const b = r.getBoundingClientRect(); return { x: b.left + 0.5, y: b.top + b.height / 2 }; })()`);
  const mouse = (type, p, modifiers, buttons = 1) => cdp("Input.dispatchMouseEvent", { type, ...p, modifiers, button: "left", buttons, clickCount: 1 });
  const drag = async (a, b, modifiers) => { await mouse("mousePressed", a, modifiers); await mouse("mouseMoved", b, modifiers); await mouse("mouseReleased", b, modifiers, 0); await sleep(100); };
  // I cursori si ridisegnano al fotogramma successivo.
  const cursors = async () => { await sleep(100); return js(`document.querySelectorAll("#editor .cm-cursor").length`); };
  await drag(await point(0, 1), await point(2, 3), 1);
  check("REQ-179 Alt e trascinamento: un cursore per riga", (await cursors()) === 3, String(await cursors()));
  await type("-");
  check("REQ-179 si scrive al posto del rettangolo", (await js(`text()`)) === "a-d\ne-h\ni-l", await js(`text()`));
  await key("ArrowLeft");
  await type("X");
  check("REQ-179 freccia sinistra sposta tutti i cursori", (await js(`text()`)) === "aX-d\neX-h\niX-l", await js(`text()`));
  await key("Home", { shift: true });
  await type("_");
  check("REQ-179 Maiusc+Home seleziona su tutte le righe", (await js(`text()`)) === "_-d\n_-h\n_-l", await js(`text()`));
  await js(`Object.defineProperty(navigator, "clipboard", { configurable: true, value: { readText: async () => "1\\n2\\n3" } }); document.querySelector("#editor .cm-content").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 600, clientY: 300 })); document.querySelectorAll("#menu button")[2].click()`);
  await sleep(200);
  check("REQ-179 Incolla: una riga per cursore", (await js(`text()`)) === "_1-d\n_2-h\n_3-l", await js(`text()`));
  await key("z", { ctrl: true });
  check("REQ-179 un Ctrl+Z annulla su tutti i cursori", (await js(`text()`)) === "_-d\n_-h\n_-l", await js(`text()`));
  await key("Escape");
  check("REQ-179 Esc lascia un solo cursore", (await cursors()) === 1, String(await cursors()));
  const third = await point(2, 1);
  await mouse("mousePressed", third, 9);
  await mouse("mouseReleased", third, 9, 0);
  check("REQ-179 Alt+Maiusc+clic aggiunge un cursore", (await cursors()) === 2, String(await cursors()));
  await key("Escape");
  await js(`delete navigator.clipboard`);

  // REQ-179: rettangolo da tastiera, anche su righe corte
  const keyboard = async (keys) => { for (const k of keys) await key(k, { alt: true, shift: true }); };
  const write = async (t) => { await key("a", { ctrl: true }); await type(t); await key("Home"); };
  await write("abcdef\nxy\nghijkl");
  await js(`document.querySelector("#editor .cm-scroller").scrollTop = 0`);
  await keyboard(["ArrowUp", "ArrowUp", "ArrowRight", "ArrowRight", "ArrowRight"]);
  check("REQ-179 Alt+Maiusc+frecce: un cursore per riga, testo invariato", (await cursors()) === 3 && (await js(`text()`)) === "abcdef\nxy\nghijkl", `${await cursors()} ${await js(`text()`)}`);
  await keyboard(["ArrowLeft"]);
  await type("-");
  check("REQ-179 Alt+Maiusc+sinistra restringe il rettangolo", (await js(`text()`)) === "-cdef\n-\n-ijkl", await js(`text()`));
  await write("abcdef\nxy\nghijkl");
  await keyboard(["ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowUp", "ArrowUp"]);
  await type("+");
  check("REQ-179 le righe corte non accorciano il rettangolo", (await js(`text()`)) === "+ef\n+\n+kl", await js(`text()`));
  await write("😀ab\n😀cd");
  await keyboard(["ArrowUp", "ArrowRight", "ArrowLeft"]);
  await type("+");
  check("REQ-179 sinistra attraversa un carattere composto", (await js(`text()`)) === "+😀ab\n+😀cd", await js(`text()`));
  await write("abcd\nefgh\nijkl");
  await drag(await point(0, 1), await point(1, 2), 1);
  await keyboard(["ArrowDown", "ArrowRight"]);
  await type("*");
  check("REQ-179 le frecce continuano il rettangolo fatto con il mouse", (await js(`text()`)) === "a*d\ne*h\ni*l", await js(`text()`));
});
await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
