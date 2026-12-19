//! Server MCP di `fantino mcp` (REQ-384): JSON-RPC sul trasporto stdio, un messaggio per riga. Gli strumenti hanno i
//! nomi e i parametri dei comandi (REQ-372); ogni chiamata diventa una richiesta sul canale locale.
use super::args::{Build, Diff, Highlight, Launch, Open, Output, Read, Search, State, Stop, Tour};
use super::wire::{Reply, Request, version};
use crate::startup::absolute;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Versioni della specifica MCP, dalla più nuova: si risponde con quella chiesta se c'è, altrimenti con la più nuova.
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Versioni in cui JSON-RPC ammette più richieste in un array.
const BATCH: [&str; 2] = ["2025-03-26", "2024-11-05"];

pub struct Server {
    /// Cartella da cui è partito il server: vale per i percorsi relativi e per `cerca` senza cartella.
    cwd: PathBuf,
    /// Versione scelta all'inizializzazione.
    version: Option<&'static str>,
    /// Il client ha confermato l'inizializzazione: solo da qui si usano gli strumenti.
    ready: bool,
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
    let place = || string("Percorso che sceglie il progetto, assoluto o relativo; senza, la cartella da cui è partito il server");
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
        tool("compila", "Compila, come «Compila» di Fantino, il progetto aperto in Fantino che contiene il percorso, senza cambiare il progetto attivo. Aspetta la fine e risponde con esito, durata, tutti gli errori e i primi 200 avvisi, ognuno con file, riga, colonna, codice, messaggio e progetto .NET.",
            json!({ "percorso": place() }), &[]),
        tool("avvia", "Compila e avvia una configurazione di un progetto aperto in Fantino, come «Avvia» o «Avvia con debugger». Risponde quando l'app è partita, con il PID, o con gli errori; non aspetta la fine dell'app. Non ferma app già aperte: in quel caso non fa nulla.",
            json!({
                "percorso": place(), "configurazione": string("Nome della configurazione da avviare; senza, quella scelta nel progetto"),
                "debugger": boolean("Avvia con il debugger attaccato"),
            }), &[]),
        tool("output", "Ultime righe del pannello «Avvio» o, con compilazione, del pannello «Compilazione» di un progetto aperto, con lo stato dell'app o della compilazione. Non cambia nulla.",
            json!({
                "percorso": place(), "compilazione": boolean("Righe del pannello «Compilazione» invece di «Avvio»"),
                "righe": { "type": "integer", "minimum": 1, "maximum": 5000, "description": "Quante righe, 200 se non indicato" },
            }), &[]),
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
        Server { cwd, version: None, ready: false }
    }

    fn path(&self, p: &str) -> String {
        absolute(&self.cwd, Path::new(p)).to_string_lossy().into_owned()
    }

    /// Percorso che sceglie il progetto; senza, la cartella del server (REQ-377).
    fn place(&self, p: &str) -> String {
        self.path(if p.is_empty() { "." } else { p })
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
            "compila" => { let a: Build = take(args)?; value(&Build { percorso: self.place(&a.percorso) }) }
            "avvia" => { let a: Launch = take(args)?; value(&Launch { percorso: self.place(&a.percorso), ..a }) }
            "output" => { let a: Output = take(args)?; value(&Output { percorso: self.place(&a.percorso), ..a }) }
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

    /// Come `handle`, ma una sola chiamata di uno strumento non si esegue qui: torna come `Step::Call`, da eseguire in un
    /// altro thread mentre si continua a leggere (per `ping` e `notifications/cancelled`), e da chiudere con `finish`.
    pub fn prepare(&mut self, line: &str) -> Step {
        let parsed = serde_json::from_str::<Value>(line).ok();
        // Le richieste multiple possono chiamare strumenti: si eseguono con `handle`, una dopo l'altra.
        if parsed.as_ref().is_some_and(Value::is_array) {
            return Step::Batch;
        }
        let single = parsed.filter(|m| m.get("method").and_then(Value::as_str) == Some("tools/call"));
        let Some(message) = single else { return Step::Done(self.handle(line, &mut |_| Reply::default())) };
        let mut asked = None;
        let answer = self.one(&message, &mut |r| {
            asked = Some(r);
            Reply::default()
        }, false);
        match (asked, message.get("id")) {
            (Some(request), Some(id)) => Step::Call { id: id.clone(), request },
            _ => Step::Done(answer.map(|v| v.to_string())),
        }
    }

    /// Risponde a una riga ricevuta; `None` per le notifiche e le risposte. `call` porta la richiesta al Fantino aperto.
    pub fn handle(&mut self, line: &str, call: &mut dyn FnMut(Request) -> Reply) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(_) => return Some(rpc_error(Value::Null, -32700, "JSON non valido").to_string()),
        };
        let Value::Array(batch) = message else { return self.one(&message, call, false).map(|v| v.to_string()) };
        // Richieste multiple: solo nelle versioni della specifica che le prevedono, e mai per l'inizializzazione.
        if !self.version.is_some_and(|v| BATCH.contains(&v)) {
            return Some(rpc_error(Value::Null, -32600, "Richieste multiple non ammesse in questa versione").to_string());
        }
        if batch.is_empty() {
            return Some(rpc_error(Value::Null, -32600, "Richiesta non valida").to_string());
        }
        let out: Vec<Value> = batch.iter().filter_map(|m| self.one(m, call, true)).collect();
        (!out.is_empty()).then(|| Value::Array(out).to_string())
    }

    /// Un messaggio JSON-RPC 2.0: richiesta con `id` stringa o intero, notifica senza `id`, o risposta da ignorare.
    fn one(&mut self, m: &Value, call: &mut dyn FnMut(Request) -> Reply, in_batch: bool) -> Option<Value> {
        let invalid = || Some(rpc_error(Value::Null, -32600, "Richiesta non valida"));
        let Some(obj) = m.as_object() else { return invalid() };
        let id = obj.get("id");
        let id_ok = id.is_some_and(|i| i.is_string() || i.is_i64() || i.is_u64());
        if obj.get("jsonrpc") != Some(&json!("2.0")) {
            return id_ok.then(|| rpc_error(id.cloned().unwrap_or_default(), -32600, "Manca jsonrpc 2.0")).or_else(invalid);
        }
        let Some(method) = obj.get("method").and_then(Value::as_str) else {
            // Una risposta del client: non c'è nulla da rispondere.
            return if id_ok && (obj.contains_key("result") || obj.contains_key("error")) { None } else { invalid() };
        };
        if id.is_none() {
            if method == "notifications/initialized" && self.version.is_some() {
                self.ready = true;
            }
            return None;
        }
        if !id_ok {
            return invalid();
        }
        let id = id.cloned().unwrap_or_default();
        let params = obj.get("params").cloned().unwrap_or(Value::Null);
        let result = match method {
            "initialize" => {
                if in_batch || self.version.is_some() {
                    return Some(rpc_error(id, -32600, "Inizializzazione già fatta o in una richiesta multipla"));
                }
                let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
                    return Some(rpc_error(id, -32602, "Manca protocolVersion"));
                };
                let chosen = VERSIONS.iter().find(|v| **v == asked).copied().unwrap_or(VERSIONS[0]);
                self.version = Some(chosen);
                json!({
                    "protocolVersion": chosen,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "fantino", "title": "Fantino", "version": version() },
                    "instructions": "Strumenti per mostrare all'utente file, righe, differenze e percorsi a tappe in Fantino, cercare nel progetto, leggere ciò che l'utente ha aperto, compilare e avviare i progetti aperti e leggere il loro output. Non modificano file e non fanno commit.",
                })
            }
            "ping" => json!({}),
            _ if !self.ready => return Some(rpc_error(id, -32002, "Server non inizializzato")),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let request = match self.request(name, params.get("arguments").unwrap_or(&Value::Null)) {
                    Ok(r) => r,
                    Err(e) if name.is_empty() || e.starts_with("Strumento") => return Some(rpc_error(id, -32602, &e)),
                    Err(e) => return Some(json!({ "jsonrpc": "2.0", "id": id, "result": result(&Reply::unreachable(e)) })),
                };
                // Parametri controllati prima di arrivare a Fantino, come dalla riga di comando.
                match super::args::check(&request) {
                    Ok(()) => result(&call(request)),
                    Err(e) => result(&e),
                }
            }
            _ => return Some(rpc_error(id, -32601, "Metodo non disponibile")),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }
}

/// Passo del server: una risposta pronta, o la chiamata di uno strumento da eseguire.
pub enum Step {
    Done(Option<String>),
    /// Richiesta multipla: va passata a `handle` con la chiamata vera.
    Batch,
    Call { id: Value, request: Request },
}

/// Risposta alla chiamata `id` di uno strumento.
pub fn finish(id: Value, reply: &Reply) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result(reply) }).to_string()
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
