//! Server MCP di `fantino mcp` (REQ-384): JSON-RPC sul trasporto stdio, un messaggio per riga. Gli strumenti hanno i
//! nomi e i parametri dei comandi (REQ-372); ogni chiamata diventa una richiesta sul canale locale.
use super::args::{Diff, Highlight, Open, Read, Search, State, Stop, Tour};
use super::wire::{Reply, Request, version};
use crate::startup::absolute;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Versioni della specifica MCP, dalla più nuova: si risponde con quella chiesta se c'è, altrimenti con la più nuova.
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub struct Server {
    /// Cartella da cui è partito il server: vale per i percorsi relativi e per `cerca` senza cartella.
    cwd: PathBuf,
}

fn string(desc: &str) -> Value {
    json!({ "type": "string", "description": desc })
}
fn integer(desc: &str) -> Value {
    json!({ "type": "integer", "minimum": 1, "description": desc })
}
fn boolean(desc: &str) -> Value {
    json!({ "type": "boolean", "description": desc })
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required, "additionalProperties": false },
    })
}

/// Strumenti, con descrizioni e parametri in italiano.
pub fn tools() -> Value {
    let file = || string("Percorso del file, assoluto o relativo alla cartella da cui è partito il server");
    json!([
        tool("apri", "Apre un file in Fantino alla riga e alla colonna indicate e porta la finestra in primo piano. Non modifica il file.",
            json!({ "file": file(), "riga": integer("Riga da mostrare, da 1"), "colonna": integer("Colonna, da 1") }), &["file"]),
        tool("evidenzia", "Apre un file in Fantino ed evidenzia delle righe, con una nota facoltativa sopra la prima. Non modifica il file.",
            json!({ "file": file(), "riga": integer("Prima riga da evidenziare"), "fine": integer("Ultima riga da evidenziare"), "nota": string("Nota da mostrare sopra la prima riga") }), &["file", "riga"]),
        tool("diff", "Mostra in Fantino le differenze tra l'ultimo commit (o la versione rif) e il file su disco; con testo confronta il file con una modifica proposta, senza cambiarlo.",
            json!({ "file": file(), "rif": string("Commit o branch con cui confrontare il file su disco"), "testo": string("Testo proposto per il file, al massimo 10 MB") }), &["file"]),
        tool("cerca", "Cerca un testo nei file del progetto e risponde con file, riga, colonna e testo della riga, fino a 2000 risultati.",
            json!({
                "testo": string("Testo da cercare"), "regex": boolean("Il testo è un'espressione regolare"), "maiuscole": boolean("Distingue maiuscole e minuscole"),
                "parola": boolean("Solo parole intere"), "filtro": string("Modelli dei file, per esempio *.cs;*.razor"),
                "fuori_indice": boolean("Cerca anche nei file fuori indice"), "mostra": boolean("Mostra la ricerca anche in Fantino"),
                "cartella": string("Cartella del progetto in cui cercare; senza, quella da cui è partito il server"),
            }), &["testo"]),
        tool("stato", "Dice progetto attivo, file della scheda attiva, posizione del cursore, selezioni, schede aperte e percorso a tappe. Non cambia nulla.", json!({}), &[]),
        tool("leggi", "Legge un file come lo vede l'utente: il testo della scheda, anche non salvato, o quello su disco.",
            json!({ "file": file(), "da": integer("Prima riga da leggere"), "a": integer("Ultima riga da leggere") }), &["file"]),
        tool("percorso", "Mostra all'utente un percorso a tappe nel codice: da 1 a 200 tappe dello stesso progetto, ciascuna con file, riga, riga di fine facoltativa e nota.",
            json!({
                "titolo": string("Titolo del percorso"),
                "tappe": { "type": "array", "minItems": 1, "maxItems": 200, "items": { "type": "object", "properties": {
                    "file": file(), "riga": integer("Prima riga della tappa"), "fine": integer("Ultima riga della tappa"), "nota": string("Nota della tappa, testo semplice"),
                }, "required": ["file", "riga"], "additionalProperties": false } },
            }), &["titolo", "tappe"]),
    ])
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn value<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

fn take<T: DeserializeOwned>(args: &Value) -> Result<T, String> {
    serde_json::from_value(if args.is_null() { json!({}) } else { args.clone() }).map_err(|e| format!("Parametri non validi: {e}"))
}

impl Server {
    pub fn new(cwd: PathBuf) -> Self {
        Server { cwd }
    }

    fn path(&self, p: &str) -> String {
        absolute(&self.cwd, Path::new(p)).to_string_lossy().into_owned()
    }

    /// Richiesta sul canale per uno strumento, con i percorsi resi assoluti.
    pub fn request(&self, name: &str, args: &Value) -> Result<Request, String> {
        let argomenti = match name {
            "apri" => { let a: Open = take(args)?; value(&Open { file: self.path(&a.file), ..a }) }
            "evidenzia" => { let a: Highlight = take(args)?; value(&Highlight { file: self.path(&a.file), ..a }) }
            "diff" => { let a: Diff = take(args)?; value(&Diff { file: self.path(&a.file), ..a }) }
            "cerca" => {
                let a: Search = take(args)?;
                let cartella = self.path(if a.cartella.is_empty() { "." } else { &a.cartella });
                value(&Search { cartella, ..a })
            }
            "stato" => value(&take::<State>(args)?),
            "leggi" => { let a: Read = take(args)?; value(&Read { file: self.path(&a.file), ..a }) }
            "percorso" => {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Given { titolo: String, tappe: Vec<Stop> }
                let g: Given = take(args)?;
                value(&Tour { titolo: g.titolo, tappe: g.tappe, cartella: self.cwd.to_string_lossy().into_owned() })
            }
            _ => return Err(format!("Strumento sconosciuto: {name}")),
        };
        Ok(Request::new(name, argomenti))
    }

    /// Risponde a una riga ricevuta; `None` per le notifiche. `call` porta la richiesta al Fantino aperto.
    pub fn handle(&mut self, line: &str, call: &mut dyn FnMut(Request) -> Reply) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(_) => return Some(rpc_error(Value::Null, -32700, "JSON non valido").to_string()),
        };
        let Some(id) = message.get("id").cloned() else { return None };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = match message.get("method").and_then(Value::as_str) {
            Some("initialize") => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let chosen = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[0]);
                json!({
                    "protocolVersion": chosen,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "fantino", "title": "Fantino", "version": version() },
                    "instructions": "Strumenti per mostrare all'utente file, righe, differenze e percorsi a tappe in Fantino, cercare nel progetto e leggere ciò che l'utente ha aperto. Non modificano file e non fanno commit.",
                })
            }
            Some("ping") => json!({}),
            Some("tools/list") => json!({ "tools": tools() }),
            Some("tools/call") => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let request = match self.request(name, params.get("arguments").unwrap_or(&Value::Null)) {
                    Ok(r) => r,
                    Err(e) if name.is_empty() || e.starts_with("Strumento") => return Some(rpc_error(id, -32602, &e).to_string()),
                    Err(e) => return Some(json!({ "jsonrpc": "2.0", "id": id, "result": result(&Reply::unreachable(e)) }).to_string()),
                };
                result(&call(request))
            }
            Some(_) => return Some(rpc_error(id, -32601, "Metodo non disponibile").to_string()),
            None => return Some(rpc_error(id, -32600, "Richiesta non valida").to_string()),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
    }
}

/// Esito di uno strumento: il testo, l'eventuale avviso prima, e i dati strutturati.
pub fn result(r: &Reply) -> Value {
    let mut content = Vec::new();
    if let Some(a) = &r.avviso {
        content.push(json!({ "type": "text", "text": a }));
    }
    content.push(json!({ "type": "text", "text": r.testo }));
    let mut out = json!({ "content": content, "isError": !r.ok });
    if r.dati.is_object() {
        out["structuredContent"] = r.dati.clone();
    }
    out
}
