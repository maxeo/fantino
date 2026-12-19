//! Avvio con il debugger incluso, `netcoredbg` (REQ-365 - REQ-371), che parla il protocollo DAP sul suo stdin e sul suo
//! stdout (`--interpreter=vscode`). L'app si ferma solo per le eccezioni non gestite e per `Debugger.Break()`: niente
//! breakpoint (REQ-366). L'output dell'app arriva come messaggi DAP; quelli per il debugger, come `Debug.WriteLine`,
//! hanno in più il file da cui sono scritti.
use super::start::Program;
use crate::process::{LONG_LINE, Splitter};
use serde_json::{Map, Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Cartella del debugger accanto all'eseguibile di Fantino.
pub const FOLDER: &str = "netcoredbg";

/// Il debugger incluso, nella cartella `netcoredbg` accanto all'eseguibile di Fantino `dir` (REQ-365, REQ-411); mai
/// uno installato altrove.
pub fn find(dir: &Path) -> Option<PathBuf> {
    let exe = dir.join(FOLDER).join(if cfg!(windows) { "netcoredbg.exe" } else { "netcoredbg" });
    exe.is_file().then_some(exe)
}

/// Il debugger incluso per l'eseguibile di Fantino `exe`: nella cartella `netcoredbg` accanto all'eseguibile e, nei
/// pacchetti per Linux, che mettono l'eseguibile in `/usr/bin` e i file che lo accompagnano in `/usr/lib/Fantino`, nella
/// cartella `netcoredbg` di quella cartella (REQ-411).
pub fn find_for(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    find(dir).or_else(|| if cfg!(target_os = "linux") { find(&dir.join("../lib/Fantino")) } else { None })
}

/// Comando del debugger per il programma `p`: le variabili dell'avvio valgono già per il debugger, che le passa all'app.
pub fn command(debugger: &Path, p: &Program) -> Command {
    let mut c = Command::new(debugger);
    c.arg("--interpreter=vscode").current_dir(&p.dir).envs(p.env.iter().map(|(k, v)| (k, v)));
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

/// Richiesta DAP numero `seq`, con la sua intestazione.
pub fn request(seq: u64, command: &str, arguments: Value) -> Vec<u8> {
    let body = json!({ "seq": seq, "type": "request", "command": command, "arguments": arguments }).to_string();
    let mut bytes = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    bytes.extend(body.as_bytes());
    bytes
}

/// Argomenti di `launch`: l'app parte subito, con argomenti, cartella e variabili dell'avvio.
pub fn launch(p: &Program) -> Value {
    let env: Map<String, Value> = p.env.iter().map(|(k, v)| (k.clone(), Value::from(v.as_str()))).collect();
    json!({
        "program": p.program.to_string_lossy(),
        "args": p.args,
        "cwd": p.dir.to_string_lossy(),
        "env": env,
        "stopAtEntry": false,
        "justMyCode": true,
    })
}

/// Byte al massimo dell'intestazione di un messaggio.
const MAX_HEAD: usize = 1024;
/// Byte al massimo del testo di un messaggio: oltre, il debugger non si può più seguire.
pub const MAX_BODY: usize = 64 << 20;

/// Divide in messaggi i byte che arrivano dal debugger: intestazione con `Content-Length`, riga vuota e JSON. Con
/// un'intestazione o una lunghezza oltre i limiti il canale non si legge più: `broken` dice perché.
#[derive(Default)]
pub struct Framer {
    buf: Vec<u8>,
    pub broken: Option<String>,
}

impl Framer {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Value> {
        let mut found = Vec::new();
        if self.broken.is_some() {
            return found;
        }
        self.buf.extend_from_slice(bytes);
        loop {
            let head = &self.buf[..self.buf.len().min(MAX_HEAD + 4)];
            let Some(end) = head.windows(4).position(|w| w == b"\r\n\r\n") else {
                if self.buf.len() > MAX_HEAD + 4 {
                    self.fail("intestazione troppo lunga");
                }
                break;
            };
            let head = String::from_utf8_lossy(&self.buf[..end]);
            let length = head.lines().find_map(|l| l.trim().strip_prefix("Content-Length:")).and_then(|n| n.trim().parse::<usize>().ok());
            let Some(length) = length else {
                // Un'intestazione senza lunghezza non si può leggere: si salta.
                self.buf.drain(..end + 4);
                continue;
            };
            if length > MAX_BODY {
                self.fail("messaggio troppo lungo");
                break;
            }
            // Con la lunghezza entro il limite la somma non può traboccare.
            let total = end + 4 + length;
            if self.buf.len() < total {
                break;
            }
            let body = &self.buf[end + 4..total];
            // L'output dell'app può contenere byte che non sono UTF-8.
            let value = serde_json::from_slice(body).or_else(|_| serde_json::from_str(&String::from_utf8_lossy(body)));
            if let Ok(value) = value {
                found.push(value);
            }
            self.buf.drain(..total);
        }
        found
    }

    fn fail(&mut self, why: &str) {
        self.broken = Some(format!("protocollo del debugger non valido: {why}"));
        self.buf = Vec::new();
    }
}

/// Da dove viene una riga dell'app (REQ-354, REQ-366).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stream {
    Out,
    Err,
    /// Messaggio per il debugger, per esempio `Debug.WriteLine`.
    Debug,
}

/// Messaggio del debugger che conta per Fantino.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Initialized,
    /// L'app è partita, con il suo numero di processo.
    Process(u32),
    Output(Stream, String),
    /// L'app è ferma nel thread `thread`; `exception` per un'eccezione non gestita.
    Stopped { thread: i64, reason: String, exception: bool },
    Exited(i32),
    Terminated,
    Response { request: u64, success: bool, body: Value, message: String },
    /// Messaggi interni, come il caricamento dei moduli: non si mostrano (REQ-366).
    Other,
}

pub fn parse(m: &Value) -> Message {
    let body = &m["body"];
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    match (m["type"].as_str(), m["event"].as_str()) {
        (Some("response"), _) => Message::Response {
            request: m["request_seq"].as_u64().unwrap_or_default(),
            success: m["success"].as_bool().unwrap_or(false),
            body: body.clone(),
            message: text(&m["message"]),
        },
        (_, Some("initialized")) => Message::Initialized,
        (_, Some("process")) => body["systemProcessId"].as_u64().map_or(Message::Other, |pid| Message::Process(pid as u32)),
        (_, Some("output")) => match body["category"].as_str() {
            Some("stdout") if body.get("source").is_some() => Message::Output(Stream::Debug, text(&body["output"])),
            Some("stdout") => Message::Output(Stream::Out, text(&body["output"])),
            Some("stderr") => Message::Output(Stream::Err, text(&body["output"])),
            _ => Message::Other,
        },
        (_, Some("stopped")) => {
            let reason = text(&body["reason"]);
            Message::Stopped { thread: body["threadId"].as_i64().unwrap_or_default(), exception: reason == "exception", reason }
        }
        (_, Some("exited")) => Message::Exited(body["exitCode"].as_i64().unwrap_or_default() as i32),
        (_, Some("terminated")) => Message::Terminated,
        _ => Message::Other,
    }
}

/// Eccezione non gestita, dalla risposta a `exceptionInfo` (REQ-367): `title` è «<tipo>: <messaggio>», `stack` l'elenco
/// delle chiamate, `text` il testo completo con le eccezioni interne, come lo scrive .NET.
#[derive(Debug, Clone, PartialEq)]
pub struct Exception {
    pub title: String,
    pub stack: Vec<String>,
    pub text: Vec<String>,
}

/// Tipo e messaggio di un'eccezione dei dettagli.
fn heading(d: &Value, fallback: &str) -> String {
    let name = d["fullTypeName"].as_str().filter(|s| !s.is_empty()).unwrap_or(fallback);
    match d["message"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(message) => format!("{name}: {message}"),
        None => name.to_string(),
    }
}

fn stack(d: &Value) -> Vec<String> {
    d["stackTrace"].as_str().unwrap_or_default().lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).map(String::from).collect()
}

pub fn exception(body: &Value) -> Exception {
    let fallback = body["exceptionId"].as_str().unwrap_or("Eccezione").trim_start_matches("CLR/");
    let outer = &body["details"];
    // Le eccezioni interne, dalla più esterna alla più interna.
    let mut chain = vec![outer];
    while let Some(inner) = chain.last().unwrap()["innerException"].as_array().and_then(|a| a.first()) {
        chain.push(inner);
    }
    let title = heading(outer, fallback);
    let mut text = vec![format!("Eccezione non gestita: {title}")];
    text.extend(chain[1..].iter().map(|d| format!(" ---> {}", heading(d, "Eccezione"))));
    for (i, d) in chain.iter().enumerate().rev() {
        text.extend(stack(d));
        if i > 0 {
            text.push("   --- Fine della traccia dello stack dell'eccezione interna ---".into());
        }
    }
    // Nell'output il testo passa da `Splitter` come le righe dell'app: un messaggio enorme arriva a pezzi.
    let mut lines = Vec::new();
    let mut parts = Splitter::default();
    for line in text {
        parts.push(line.as_bytes(), |l| lines.push(l.to_string()));
        parts.push(b"\n", |l| lines.push(l.to_string()));
    }
    let stack = stack(outer).into_iter().map(|l| short(l.trim())).collect();
    Exception { title: short(&title), stack, text: lines }
}

/// Testo per la barra (REQ-367): al massimo `LONG_LINE` caratteri, poi «…».
pub fn short(text: &str) -> String {
    match text.char_indices().nth(LONG_LINE) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

/// Perché l'app è ferma nel debugger senza un'eccezione (REQ-369).
pub fn pause_reason(reason: &str) -> String {
    match reason {
        "pause" => "Debugger.Break()".into(),
        "breakpoint" => "punto di interruzione".into(),
        "entry" => "inizio del programma".into(),
        "step" => "passo".into(),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "debug_tests.rs"]
mod tests;
