// Misura tempi, RAM e CPU su una repo e salva le schermate della ricerca.
// Uso: node tools/bench/general.mjs <repo> <cartella schermate> <file.cs> <file.razor> [opzioni WebView2]
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { launchApp, sleep } from "../driver.mjs";

const [repo, out, cs, razor, args] = process.argv.slice(2);
await launchApp({ repo, out, args }, async ({ js, until, shot, text, ram }) => {
  const search = async (query, mask = "") => {
    await js(`{ if (!document.getElementById("search").open) document.getElementById("btn-search").click();
      document.getElementById("info").textContent = ""; document.getElementById("mask").value = ${JSON.stringify(mask)};
      const q = document.getElementById("q"); q.value = ${JSON.stringify(query)}; q.dispatchEvent(new Event("input")); }`);
    await until(`document.getElementById("info").textContent !== ""`);
    console.log(`ricerca "${query.split("\n")[0]}" ${mask}:`, await text("#info"));
  };
  // Apre un file passando dalla ricerca, come farebbe l'utente con Invio.
  const openFirst = async () => {
    await until(`!!document.querySelector(".hit.sel")`);
    await js(`document.getElementById("status").textContent = ""; document.getElementById("q").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))`);
    await until(`document.getElementById("status").textContent !== ""`);
    console.log("file:", await text("#file"), "-", await text("#status"));
    await sleep(400);
  };
  await sleep(4000);
  console.log("a vuoto:", ram());
  await search("string");
  await search("class", basename(cs));
  await openFirst();
  await shot("csharp");
  await search("</", basename(razor));
  await openFirst();
  await shot("razor");
  const block = readFileSync(join(repo, cs), "utf8").replace(/\r\n/g, "\n").split("\n").slice(0, 7).join("\n").trim();
  await search(block);
  await sleep(400);
  await shot("blocco");
  await search("public");
  await js(`document.getElementById("search").close()`);
  await sleep(4000);
  console.log("dopo l'uso:", ram());
  await sleep(20000);
  console.log("dopo 20 s fermo:", ram());
});
