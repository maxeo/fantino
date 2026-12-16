// Misura tempi, RAM e CPU su sky-sd-net e salva le schermate della ricerca.
// Uso: node tools/misura.mjs <repo> <cartella schermate> [opzioni WebView2]
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pilota, sleep } from "./pilota.mjs";

const [repo, out, args] = process.argv.slice(2);
await pilota({ repo, out, args }, async ({ js, until, shot, text, ram }) => {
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
  await search("propri");
  await search("class DocumentoProvider", "DocumentoProvider.cs");
  await openFirst();
  await shot("csharp");
  await search("@foreach", "LottiTab.razor");
  await openFirst();
  await shot("razor");
  const blocco = readFileSync(join(repo, "src/SkySdApp/Business/Entities/Barcode.cs"), "utf8").replace(/\r\n/g, "\n").split("\n").slice(47, 54).join("\n").trim();
  await search(blocco);
  await sleep(400);
  await shot("blocco");
  await search("public");
  await js(`document.getElementById("search").close()`);
  await sleep(4000);
  console.log("dopo l'uso:", ram());
  await sleep(20000);
  console.log("dopo 20 s fermo:", ram());
});
