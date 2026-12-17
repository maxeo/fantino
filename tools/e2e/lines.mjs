// Prova dal vivo REQ-182: righe aggiunte e tolte sommate su cartelle, progetti .NET e file principali chiusi, su una
// soluzione finta in una cartella temporanea (solo Windows).
// Uso: FANTINO_EXE=target/prova-veloce/release/fantino.exe node tools/e2e/lines.mjs
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const base = mkdtempSync(join(tmpdir(), "fantino-righe-"));
const repo = join(base, "Bottega");
const at = (p) => join(repo, p);
const write = (p, t) => {
  mkdirSync(join(at(p), ".."), { recursive: true });
  writeFileSync(at(p), t);
};
const lines = (n, word = "riga") => Array.from({ length: n }, (_, i) => `${word} ${i + 1}\n`).join("");
const committed = {
  "Bottega.slnx": `<Solution><Project Path="app/App.csproj" /><Project Path="Lib/Lib.csproj" /><Project Path="Tutto.csproj" /><Project Path="App/Servizi/Interno.csproj" /></Solution>`,
  "Tutto.csproj": "<Project/>",
  "App/Servizi/Interno.csproj": "<Project/>",
  "App/App.csproj": "<Project>\n</Project>\n",
  "App/Pagine/Ordini.razor": lines(3),
  "App/Pagine/Ordini.razor.cs": lines(2),
  "App/Pagine/Ordini.razor.css": lines(2),
  "App/Servizi/Conto.cs": lines(3),
  "App/.config/impostazioni.json": "{}\n",
  "App/Vecchio.cs": lines(4),
  "Lib/Lib.csproj": "<Project>\n</Project>\n",
  "Lib/Util.cs": lines(2),
  "Leggimi.md": "# Bottega\n",
};
for (const [p, t] of Object.entries(committed)) write(p, t);
writeFileSync(at("App/logo.bin"), Buffer.from([0, 1, 2, 3]));
const git = (...a) => execFileSync("git", ["-c", "user.name=Prova", "-c", "user.email=prova@example.invalid", ...a], { cwd: repo });
git("init", "-q");
git("add", "-A");
git("commit", "-q", "-m", "iniziale");
// Modifiche: +2 -1, +3, +1 -1, +1 nascosto, +1 file di progetto, binario, eliminato, +2 nuovo, +1 fuori dai progetti.
write("App/Pagine/Ordini.razor", "riga 1\nnuova\nriga 3\naltra\n");
write("App/Pagine/Ordini.razor.cs", lines(2) + "a\nb\nc\n");
write("App/Servizi/Conto.cs", "riga 1\ncambiata\nriga 3\n");
write("App/.config/impostazioni.json", "{}\n\n");
write("App/App.csproj", "<Project>\n<!-- x -->\n</Project>\n");
writeFileSync(at("App/logo.bin"), Buffer.from([0, 9, 9, 9, 9]));
unlinkSync(at("App/Vecchio.cs"));
write("App/Nuovo.cs", "class Nuovo\n{}\n");
write("Leggimi.md", "# Bottega\nnote\n");

let failed = 0;
function check(name, ok, detail = "") {
  console.log(`${ok ? "OK  " : "NO  "} ${name}${ok || !detail ? "" : `: ${detail}`}`);
  if (!ok) failed++;
}

await launchApp({ repo: at("Bottega.slnx"), out: process.env.FANTINO_SHOTS ?? base, data: join(base, "dati") }, async ({ js, until, shot }) => {
  await js(`
    window.qs = (s) => document.querySelector(s);
    window.row = (name) => [...document.querySelectorAll("#tree .row")].find((r) => r.querySelector(".label").textContent === name);
    window.counts = (name) => [...(row(name)?.querySelectorAll(".counts span") ?? [])].map((s) => s.textContent).join(" ");
    window.toggle = (name) => row(name).querySelector("i").click();
  `);
  await until(`!!row("App") && counts("App") !== ""`);
  check("REQ-182 progetto .NET chiuso: somma di tutti i suoi file, anche nascosti, senza eliminati e binari", (await js(`counts("App")`)) === "+10 -2", await js(`counts("App")`));
  check("REQ-182 progetto senza righe cambiate: nessun numero", (await js(`counts("Lib")`)) === "");
  check("REQ-182 la radice della soluzione non mostra numeri", (await js(`counts("Bottega")`)) === "");
  check("REQ-182 progetto nella radice e progetto annidato", await js(`counts("Tutto") === "+11 -2" && counts("Interno") === "+1 -1"`));
  await js(`toggle("App")`);
  await until(`!!row("Pagine")`);
  check("REQ-182 aperto, il progetto non mostra numeri", (await js(`counts("App")`)) === "");
  check("REQ-182 cartelle chiuse con la loro somma", (await js(`counts("Pagine")`)) === "+5 -1" && (await js(`counts("Servizi")`)) === "+1 -1", `${await js(`counts("Pagine")`)} ${await js(`counts("Servizi")`)}`);
  check("REQ-182 i file restano come prima", (await js(`counts("Nuovo.cs")`)) === "+2 -0" && (await js(`counts("logo.bin")`)) === "binario");
  await js(`toggle("Pagine")`);
  await until(`!!row("Ordini.razor")`);
  check("REQ-182 file principale chiuso: somma dei suoi numeri e di quelli dei collegati", (await js(`counts("Ordini.razor")`)) === "+5 -1", await js(`counts("Ordini.razor")`));
  check("REQ-182 la cartella aperta non mostra numeri", (await js(`counts("Pagine")`)) === "");
  await js(`toggle("Ordini.razor")`);
  await until(`!!row("Ordini.razor.cs")`);
  check("REQ-182 file principale aperto: solo i suoi numeri", (await js(`counts("Ordini.razor")`)) === "+2 -1" && (await js(`counts("Ordini.razor.cs")`)) === "+3 -0" && (await js(`counts("Ordini.razor.css")`)) === "");
  await shot("righe-soluzione");
  await js(`qs("#btn-filter").click(); qs("#filter-text").value = ".css"; qs("#filter-text").dispatchEvent(new Event("input"))`);
  await until(`!!row("Ordini.razor.css") && !row("Ordini.razor.cs")`);
  await js(`toggle("Ordini.razor")`);
  await until(`!row("Ordini.razor.css")`);
  check("REQ-182 il gruppo chiuso include i collegati esclusi dal filtro", await js(`counts("Ordini.razor") === "+5 -1"`));
  await js(`qs("#filter-close").click()`);
  await until(`!!row("Ordini.razor.cs")`);

  // Vista Cartelle: radice e cartelle chiuse.
  await js(`qs('[data-view="folders"]').click()`);
  await until(`!!row("Leggimi.md") && !!row("App")`);
  check("REQ-182 vista Cartelle: cartella chiusa con la somma", (await js(`counts("App")`)) === "+10 -2" && (await js(`counts("Leggimi.md")`)) === "+1 -0", await js(`counts("App")`));
  await js(`toggle("Bottega")`);
  await until(`!row("App")`);
  check("REQ-182 radice chiusa: somma di tutto il progetto", (await js(`counts("Bottega")`)) === "+11 -2", await js(`counts("Bottega")`));
  await js(`toggle("Bottega")`);
  await until(`!!row("App")`);

  // I numeri si aggiornano insieme ai colori (REQ-52).
  write("Lib/Util.cs", lines(2) + "aggiunta\n");
  await until(`counts("Lib") === "+1 -0"`).catch(() => {});
  check("REQ-182 la somma si aggiorna dopo una modifica su disco", (await js(`counts("Lib")`)) === "+1 -0", await js(`counts("Lib")`));
  await sleep(200);
  await shot("righe-cartelle");
});

await sleep(500);
rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
console.log(failed ? `${failed} verifiche non riuscite` : "Tutte le verifiche riuscite");
process.exit(failed ? 1 : 0);
