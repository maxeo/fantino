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
    let r = ask(&mut s, init("2099-01-01"), &mut never).unwrap();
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
    let mut s = Server::new(cwd());
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }), &mut never).unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["apri", "evidenzia", "diff", "cerca", "stato", "leggi", "percorso"]);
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
    let mut s = Server::new(cwd());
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
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": { "name": "compila", "arguments": {} } }), &mut never).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    // Un errore di Fantino è un esito dello strumento, non del protocollo.
    let r = ask(&mut s, json!({ "jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": { "name": "stato" } }), &mut |_| Reply::unreachable("Fantino non è aperto")).unwrap();
    assert_eq!((r["result"]["isError"].as_bool(), r["result"]["content"][0]["text"].as_str()), (Some(true), Some("Fantino non è aperto")));
}
