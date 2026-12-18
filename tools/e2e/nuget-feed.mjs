// Feed NuGet V3 finto per le prove (fase 4): serve i pacchetti di una cartella con indice del servizio, contenuto,
// metadati con deprecazioni e vulnerabilità. Sotto `/privato/` risponde 401 senza le credenziali di prova, che dà il
// gestore delle credenziali finto dopo l'accesso con il codice (`/accesso`); sotto `/negato/` risponde sempre 401; sotto
// `/lento/` risponde dopo due minuti.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";

/** Credenziali accettate dal feed privato, come «Basic utente:password». */
export const SECRET = "Basic " + Buffer.from("prova:segreto").toString("base64");

/** Primo file di un archivio ZIP che finisce con `suffix`, scompattato. */
function entry(zip, suffix) {
  for (let at = 0; at + 30 < zip.length && zip.readUInt32LE(at) === 0x04034b50;) {
    const method = zip.readUInt16LE(at + 8), size = zip.readUInt32LE(at + 18), name = zip.readUInt16LE(at + 26), extra = zip.readUInt16LE(at + 28);
    const file = zip.toString("utf8", at + 30, at + 30 + name);
    const data = zip.subarray(at + 30 + name + extra, at + 30 + name + extra + size);
    if (file.endsWith(suffix)) return method === 8 ? inflateRawSync(data) : data;
    at += 30 + name + extra + size;
  }
  return Buffer.alloc(0);
}

/** Pacchetti di `dir` per nome in minuscolo: versione, nome e dipendenze lette dal .nuspec. */
function packages(dir) {
  const all = new Map();
  for (const f of readdirSync(dir).filter((f) => f.endsWith(".nupkg"))) {
    const bytes = readFileSync(join(dir, f));
    const nuspec = entry(bytes, ".nuspec").toString("utf8");
    const id = /<id>([^<]+)<\/id>/.exec(nuspec)[1];
    const version = /<version>([^<]+)<\/version>/.exec(nuspec)[1];
    const deps = [...nuspec.matchAll(/<dependency id="([^"]+)" version="([^"]+)"/g)].map((m) => ({ id: m[1], range: m[2] }));
    const key = id.toLowerCase();
    if (!all.has(key)) all.set(key, []);
    all.get(key).push({ id, version, deps, bytes });
  }
  return all;
}

/** Avvia il feed su una porta libera. `notes`: per nome in minuscolo e versione, `{ deprecated: { reasons, alternative },
 * vulnerable: severità 0-3 }`. Restituisce l'indirizzo base e la funzione che lo chiude. */
export async function startFeed(dir, notes = {}) {
  const all = packages(dir);
  let base = "";
  let signedIn = false;
  const json = (res, body) => { res.writeHead(200, { "content-type": "application/json" }); res.end(JSON.stringify(body)); };
  const index = (prefix) => ({
    version: "3.0.0",
    resources: [
      { "@id": `${base}${prefix}flat/`, "@type": "PackageBaseAddress/3.0.0" },
      { "@id": `${base}${prefix}reg/`, "@type": "RegistrationsBaseUrl/3.6.0" },
      { "@id": `${base}${prefix}vuln/index.json`, "@type": "VulnerabilityInfo/6.7.0" },
    ],
  });
  const note = (key, version) => notes[key]?.[version] ?? {};
  const server = createServer((req, res) => {
    const url = decodeURIComponent(req.url.split("?")[0]);
    let path = url;
    let prefix = "/";
    if (url.startsWith("/negato/")) {
      res.writeHead(401, { "www-authenticate": 'Basic realm="prova"' });
      return res.end();
    }
    if (url.startsWith("/lento/")) return void setTimeout(() => { res.writeHead(404); res.end(); }, 120000);
    if (url.startsWith("/privato/")) {
      if (req.headers.authorization !== SECRET) {
        res.writeHead(401, { "www-authenticate": 'Basic realm="prova"' });
        return res.end();
      }
      path = url.slice("/privato".length);
      prefix = "/privato/";
    }
    let m;
    // Accesso con il codice: il gestore delle credenziali finto aspetta che la prova lo confermi.
    if (url === "/accesso/stato") { res.writeHead(200); return res.end(signedIn ? "ok" : "attesa"); }
    if (url === "/accesso") { signedIn = true; res.writeHead(200); return res.end("ok"); }
    if (path === "/v3/index.json") return json(res, index(prefix));
    if (path === "/vuln/index.json") return json(res, [{ "@name": "base", "@id": `${base}${prefix}vuln/base.json`, "@updated": "2026-01-01T00:00:00Z", comment: "" }]);
    if (path === "/vuln/base.json") {
      const out = {};
      for (const [key, list] of all) {
        for (const p of list) {
          const s = note(key, p.version).vulnerable;
          if (s !== undefined) (out[key] ??= []).push({ url: `https://example.org/avvisi/${key}-${p.version}`, severity: s, versions: `[${p.version}, ${p.version}]` });
        }
      }
      return json(res, out);
    }
    if ((m = /^\/flat\/([^/]+)\/index\.json$/.exec(path)) && all.has(m[1])) return json(res, { versions: all.get(m[1]).map((p) => p.version.toLowerCase()) });
    if ((m = /^\/flat\/([^/]+)\/([^/]+)\/[^/]+\.nupkg$/.exec(path)) && all.has(m[1])) {
      const p = all.get(m[1]).find((p) => p.version.toLowerCase() === m[2]);
      if (p) { res.writeHead(200, { "content-type": "application/octet-stream" }); return res.end(p.bytes); }
    }
    if ((m = /^\/reg\/([^/]+)\/index\.json$/.exec(path)) && all.has(m[1])) {
      const list = all.get(m[1]);
      const items = list.map((p) => {
        const n = note(m[1], p.version);
        const entry = {
          "@id": `${base}${prefix}reg/${m[1]}/${p.version}.json`, id: p.id, version: p.version, listed: true,
          dependencyGroups: [{ dependencies: p.deps.map((d) => ({ id: d.id, range: d.range })) }],
        };
        if (n.deprecated) entry.deprecation = { reasons: n.deprecated.reasons, ...(n.deprecated.alternative ? { alternatePackage: { id: n.deprecated.alternative, range: "*" } } : {}) };
        if (n.vulnerable !== undefined) entry.vulnerabilities = [{ advisoryUrl: `https://example.org/avvisi/${m[1]}-${p.version}`, severity: String(n.vulnerable) }];
        return { "@id": entry["@id"], catalogEntry: entry, packageContent: `${base}${prefix}flat/${m[1]}/${p.version}/${m[1]}.${p.version}.nupkg` };
      });
      return json(res, { count: 1, items: [{ "@id": `${base}${prefix}reg/${m[1]}/index.json#page`, count: items.length, lower: list[0].version, upper: list.at(-1).version, items }] });
    }
    res.writeHead(404);
    res.end();
  });
  await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
  base = `http://127.0.0.1:${server.address().port}`;
  return { base, close: () => new Promise((ok) => { server.closeAllConnections(); server.close(ok); }) };
}

/** Gestore delle credenziali finto (protocollo dei plug-in di NuGet): per il feed privato chiede l'accesso con un codice,
 * come l'accesso dal browser, con un messaggio su più righe come quello dei gestori veri; aspetta che il feed lo confermi
 * e dà le credenziali di prova. */
const PLUGIN = `using System.Text.Json.Nodes;
var output = Console.Out;
var gate = new object();
void Send(JsonObject m) { lock (gate) { output.WriteLine(m.ToJsonString()); output.Flush(); } }
JsonObject Reply(JsonNode q, JsonObject p) => new() { ["RequestId"] = q["RequestId"]!.GetValue<string>(), ["Type"] = "Response", ["Method"] = q["Method"]!.GetValue<string>(), ["Payload"] = p };
JsonObject Request(string method, JsonObject p) => new() { ["RequestId"] = Guid.NewGuid().ToString(), ["Type"] = "Request", ["Method"] = method, ["Payload"] = p };
Send(Request("Handshake", new() { ["ProtocolVersion"] = "2.0.0", ["MinimumProtocolVersion"] = "1.0.0" }));
string? line;
while ((line = Console.In.ReadLine()) != null)
{
    if (string.IsNullOrWhiteSpace(line)) continue;
    var q = JsonNode.Parse(line)!;
    if (q["Type"]!.GetValue<string>() != "Request") continue;
    switch (q["Method"]!.GetValue<string>())
    {
        case "Handshake": Send(Reply(q, new() { ["ResponseCode"] = "Success", ["ProtocolVersion"] = "2.0.0" })); break;
        case "GetOperationClaims": Send(Reply(q, new() { ["ResponseCode"] = "Success", ["Claims"] = new JsonArray("Authentication") })); break;
        case "GetAuthenticationCredentials":
            var uri = new Uri(q["Payload"]!["Uri"]!.GetValue<string>());
            var site = uri.Scheme + "://" + uri.Authority;
            _ = Task.Run(async () =>
            {
                if (!uri.AbsolutePath.StartsWith("/privato/")) { Send(Reply(q, new() { ["ResponseCode"] = "NotFound" })); return; }
                using var http = new HttpClient();
                if (await http.GetStringAsync(site + "/accesso/stato") != "ok")
                    Send(Request("Log", new() { ["LogLevel"] = "Minimal", ["Message"] = "[CredentialProvider]ATTENZIONE: serve l'accesso.\\n\\n**********\\n\\nTo sign in, use a web browser to open the page " + site + "/accesso and enter the code PROVA1234 to authenticate.\\n\\n**********" }));
                while (await http.GetStringAsync(site + "/accesso/stato") != "ok") await Task.Delay(200);
                Send(Reply(q, new() { ["ResponseCode"] = "Success", ["Username"] = "prova", ["Password"] = "segreto", ["Message"] = "", ["AuthenticationTypes"] = new JsonArray("Basic") }));
            });
            break;
        case "Close": Send(Reply(q, new() { ["ResponseCode"] = "Success" })); return;
        default: Send(Reply(q, new() { ["ResponseCode"] = "Success" })); break;
    }
}
`;

/** Compila il gestore delle credenziali finto in `dir` e restituisce il percorso della .dll, per NUGET_PLUGIN_PATHS. */
export function buildPlugin(dir, env) {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "Program.cs"), PLUGIN);
  writeFileSync(join(dir, "Plugin.csproj"), `<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net${env.major}.0</TargetFramework><ImplicitUsings>enable</ImplicitUsings><Nullable>enable</Nullable><AssemblyName>CredentialProvider.Prova</AssemblyName></PropertyGroup></Project>\n`);
  execFileSync("dotnet", ["build", "-o", join(dir, "out"), "-v", "q", "-nologo"], { cwd: dir, env: env.vars, stdio: "ignore" });
  return join(dir, "out", "CredentialProvider.Prova.dll");
}
