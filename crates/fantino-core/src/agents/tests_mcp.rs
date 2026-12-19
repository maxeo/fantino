use super::mcp::{Server, VERSIONS};
use super::wire::{Reply, Request};
use serde_json::{Value, json};
use std::path::PathBuf;

fn cwd() -> PathBuf {
    PathBuf::from(if cfg!(windows) { r"C:\lavoro\Officina" } else { "/lavoro/Officina" })
}

fn ask(server: &mut Server, message: Value, call: &mut dyn FnMut(Request) -> Reply) -> Option<Value> {
    server.handle(&message.to_string(), call).map(|s| serde_json::from_str(&s).unwrap())
}

/// Server già inizializzato con la versione corrente.
fn ready() -> Server {
    let mut s = Server::new(cwd());
    ask(&mut s, json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": VERSIONS[0] } }), &mut never).unwrap();
    assert!(ask(&mut s, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &mut never).is_none());
    s
}

fn never(_: Request) -> Reply {
    panic!("nessuno strumento doveva partire")
}

/// REQ-384: negoziazione della versione, notifiche senza risposta, errori JSON-RPC.
#[test]
fn speaks_json_rpc() {
    let mut s = Server::new(cwd());
    let init = |v: &str| json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": v, "capabilities": {}, "clientInfo": { "name": "prova", "version": "1" } } });
    let r = ask(&mut s, init("2025-06-18"), &mut never).unwrap();
    assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(r["result"]["serverInfo"]["name"], "fantino");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    let r = ask(&mut Server::new(cwd()), init("2099-01-01"), &mut never).unwrap();
    assert_eq!(r["result"]["protocolVersion"], VERSIONS[0]);
    assert!(ask(&mut s, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &mut never).is_none());
    assert_eq!(ask(&mut s, json!({ "jsonrpc": "2.0", "id": "p", "method": "ping" }), &mut never).unwrap()["result"], json!({}));
    assert_eq!(ask(&mut s, json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/list" }), &mut never).unwrap()["error"]["code"], -32601);
    let bad: Value = serde_json::from_str(&s.handle("{non è json", &mut never).unwrap()).unwrap();
    assert_eq!(bad["error"]["code"], -32700);
}

/// REQ-372, REQ-384: strumenti con i nomi dei comandi e i parametri in italiano.
#[test]
fn lists_the_tools() {
    let mut s = ready();
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), &mut never).unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["apri", "evidenzia", "diff", "cerca", "stato", "leggi", "percorso", "compila", "avvia", "output"]);
    for t in tools {
        assert_eq!(t["inputSchema"]["type"], "object");
        assert!(!t["description"].as_str().unwrap().is_empty());
    }
    let cerca = &tools[3]["inputSchema"]["properties"];
    for p in ["testo", "regex", "maiuscole", "parola", "filtro", "fuori_indice", "mostra", "cartella"] {
        assert!(cerca[p]["description"].is_string(), "{p}");
    }
}

/// REQ-372: uno strumento diventa la stessa richiesta della riga di comando, con i percorsi assoluti.
#[test]
fn calls_become_requests() {
    let mut s = ready();
    let mut sent = Vec::new();
    let mut call = |r: Request| {
        sent.push(r);
        Reply { avviso: Some("testo non salvato".into()), ..Reply::done("uno\ndue", json!({ "righe": 2 })) }
    };
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "leggi", "arguments": { "file": "src/A.cs", "da": 1 } } }), &mut call).unwrap();
    assert_eq!(r["result"]["isError"], false);
    assert_eq!(r["result"]["content"][0]["text"], "testo non salvato");
    assert_eq!(r["result"]["content"][1]["text"], "uno\ndue");
    assert_eq!(r["result"]["structuredContent"]["righe"], 2);
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "cerca", "arguments": { "testo": "Totale" } } }), &mut call).unwrap();
    assert_eq!(r["result"]["isError"], false);
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "percorso", "arguments": { "titolo": "T", "tappe": [{ "file": "a.cs", "riga": 2 }] } } }), &mut call).unwrap();
    assert_eq!(r["result"]["isError"], false);
    assert_eq!(sent[0].comando, "leggi");
    assert_eq!(sent[0].argomenti["file"], cwd().join("src").join("A.cs").to_string_lossy().as_ref());
    assert_eq!(sent[1].argomenti["cartella"], cwd().to_string_lossy().as_ref());
    assert_eq!(sent[2].argomenti["cartella"], cwd().to_string_lossy().as_ref());

    // Parametri sbagliati: errore dello strumento, senza chiamare Fantino.
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": { "name": "apri", "arguments": { "riga": 3 } } }), &mut never).unwrap();
    assert_eq!(r["result"]["isError"], true);
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": { "name": "pubblica", "arguments": {} } }), &mut never).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    // Un errore di Fantino è un esito dello strumento, non del protocollo.
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": { "name": "stato" } }), &mut |_| Reply::unreachable("Fantino non è aperto")).unwrap();
    assert_eq!((r["result"]["isError"].as_bool(), r["result"]["content"][0]["text"].as_str()), (Some(true), Some("Fantino non è aperto")));
}

/// REQ-372, REQ-377: `compila`, `avvia` e `output` con il percorso relativo al server, o la sua cartella se manca.
#[test]
fn build_start_and_output_tools() {
    let mut s = ready();
    let mut sent = Vec::new();
    let mut call = |r: Request| {
        sent.push(r);
        Reply::done("ok", json!({}))
    };
    let here = cwd().to_string_lossy().into_owned();
    for (id, name, args) in [(1, "compila", json!({})), (2, "avvia", json!({ "percorso": "src", "configurazione": "App", "debugger": true })), (3, "output", json!({ "compilazione": true, "righe": 10 }))] {
        let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } }), &mut call).unwrap();
        assert_eq!(r["result"]["isError"], false, "{name}");
    }
    assert_eq!(sent[0].argomenti, json!({ "percorso": here }));
    assert_eq!(sent[1].argomenti, json!({ "percorso": cwd().join("src").to_string_lossy(), "configurazione": "App", "debugger": true }));
    assert_eq!(sent[2].argomenti, json!({ "percorso": here, "compilazione": true, "righe": 10 }));
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "output", "arguments": { "righe": 0 } } }), &mut never).unwrap();
    assert_eq!(r["result"]["isError"], true);
}

/// REQ-384: JSON-RPC 2.0 rispettato, strumenti solo dopo l'inizializzazione.
#[test]
fn rejects_what_is_not_json_rpc() {
    let mut s = Server::new(cwd());
    let r = |s: &mut Server, m: Value| ask(s, m, &mut never);
    let tools = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    assert_eq!(r(&mut s, tools.clone()).unwrap()["error"]["code"], -32002);
    assert_eq!(r(&mut s, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" })).unwrap()["error"]["code"], -32602);
    assert_eq!(r(&mut s, json!({ "jsonrpc": "1.0", "id": 1, "method": "ping" })).unwrap()["error"]["code"], -32600);
    assert_eq!(r(&mut s, json!({ "jsonrpc": "2.0", "id": 1.5, "method": "ping" })).unwrap()["error"]["code"], -32600);
    assert_eq!(r(&mut s, json!({ "jsonrpc": "2.0", "id": null, "method": "ping" })).unwrap()["error"]["code"], -32600);
    assert_eq!(r(&mut s, json!({ "jsonrpc": "2.0", "id": [1], "method": "ping" })).unwrap()["error"]["code"], -32600);
    assert_eq!(r(&mut s, json!({ "jsonrpc": "2.0" })).unwrap()["error"]["code"], -32600);
    assert_eq!(r(&mut s, json!("ciao")).unwrap()["error"]["code"], -32600);
    assert!(r(&mut s, json!({ "jsonrpc": "2.0", "id": 9, "result": {} })).is_none());
    let init = json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    assert!(r(&mut s, init.clone()).unwrap()["result"].is_object());
    assert_eq!(r(&mut s, init).unwrap()["error"]["code"], -32600);
    // Prima della notifica gli strumenti non partono.
    assert_eq!(r(&mut s, tools.clone()).unwrap()["error"]["code"], -32002);
    assert!(r(&mut s, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    assert!(r(&mut s, tools).unwrap()["result"]["tools"].is_array());
    // Con 2025-06-18 le richieste multiple non sono ammesse.
    assert_eq!(r(&mut s, json!([{ "jsonrpc": "2.0", "id": 3, "method": "ping" }])).unwrap()["error"]["code"], -32600);
    // Parametri sbagliati per Fantino: errore dello strumento senza chiamarlo.
    let bad = r(&mut s, json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "evidenzia", "arguments": { "file": "a.cs", "riga": 5, "fine": 2 } } })).unwrap();
    assert_eq!(bad["result"]["isError"], true);
}

/// REQ-384: con la versione 2025-03-26 le richieste multiple ricevono una risposta per ciascuna, le notifiche nessuna.
#[test]
fn answers_batches_in_2025_03_26() {
    let mut s = Server::new(cwd());
    ask(&mut s, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }), &mut never).unwrap();
    let out = s.handle(&json!([{ "jsonrpc": "2.0", "method": "notifications/initialized" }, { "jsonrpc": "2.0", "id": "a", "method": "ping" }, { "jsonrpc": "2.0", "id": 2, "method": "tools/list" }]).to_string(), &mut never).unwrap();
    let out: Value = serde_json::from_str(&out).unwrap();
    let ids: Vec<_> = out.as_array().unwrap().iter().map(|r| r["id"].clone()).collect();
    assert_eq!(ids, [json!("a"), json!(2)]);
    assert!(out[1]["result"]["tools"].is_array());
    assert!(s.handle(&json!([{ "jsonrpc": "2.0", "method": "notifications/cancelled" }]).to_string(), &mut never).is_none());
    assert_eq!(ask(&mut s, json!([]), &mut never).unwrap()["error"]["code"], -32600);
    let again = ask(&mut s, json!([{ "jsonrpc": "2.0", "id": 5, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }]), &mut never).unwrap();
    assert_eq!(again[0]["error"]["code"], -32600);
}

/// REQ-384: una chiamata di uno strumento si esegue fuori dal ciclo di lettura; `ping` intanto risponde.
#[test]
fn tool_calls_run_apart() {
    use super::mcp::{Step, finish};
    let mut s = ready();
    let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "stato" } }).to_string();
    let Step::Call { id, request } = s.prepare(&call) else { panic!("doveva essere una chiamata") };
    assert_eq!((id.clone(), request.comando.as_str()), (json!(7), "stato"));
    let Step::Done(Some(pong)) = s.prepare(&json!({ "jsonrpc": "2.0", "id": 8, "method": "ping" }).to_string()) else { panic!("ping") };
    assert!(pong.contains("\"result\":{}"));
    let out: Value = serde_json::from_str(&finish(id, &Reply::done("ok", json!({})))).unwrap();
    assert_eq!((out["id"].clone(), out["result"]["isError"].clone()), (json!(7), json!(false)));
    // Parametri sbagliati: risposta subito, senza chiamata.
    let bad = json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "apri", "arguments": {} } }).to_string();
    assert!(matches!(s.prepare(&bad), Step::Done(Some(_))));
    assert!(matches!(s.prepare("[]"), Step::Batch));
}
