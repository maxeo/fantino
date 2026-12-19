//! Messaggi dei comandi per gli agenti sul canale locale (REQ-373 - REQ-375): intestazione, lunghezza e JSON.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read, Write};

/// Intestazione di una richiesta di un agente; quella della finestra unica è `startup::MAGIC`.
pub const MAGIC: &[u8] = b"FANTINO A\n";
/// Una richiesta può portare un testo proposto di 10 MB, che in JSON può crescere.
pub const MAX_FRAME: usize = 64 * 1024 * 1024;

/// Versione di Fantino che manda o riceve i comandi.
pub fn version() -> &'static str {
    option_env!("FANTINO_VERSION").filter(|v| !v.is_empty()).unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// Versione di chi manda il comando, per il messaggio di REQ-375.
    pub versione: String,
    pub comando: String,
    #[serde(default)]
    pub argomenti: Value,
}

impl Request {
    pub fn new(comando: &str, argomenti: Value) -> Self {
        Request { versione: version().into(), comando: comando.into(), argomenti }
    }
}

/// Risposta: `testo` leggibile, `dati` con gli stessi contenuti per `--json` e MCP.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    pub testo: String,
    /// Indicazione da mostrare a parte, per esempio «testo non salvato» (REQ-393).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avviso: Option<String>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub dati: Value,
    /// Il comando non è arrivato a Fantino o non è stato capito: codice di uscita 2 (REQ-382).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub irraggiungibile: bool,
}

impl Reply {
    pub fn done(testo: impl Into<String>, dati: Value) -> Self {
        Reply { ok: true, testo: testo.into(), dati, ..Reply::default() }
    }

    pub fn failed(testo: impl Into<String>) -> Self {
        Reply { testo: testo.into(), ..Reply::default() }
    }

    /// Fantino non raggiungibile o comando non valido.
    pub fn unreachable(testo: impl Into<String>) -> Self {
        Reply { irraggiungibile: true, ..Reply::failed(testo) }
    }

    /// REQ-375: il Fantino aperto non capisce il comando.
    pub fn incompatible(open: &str, mine: &str) -> Self {
        Reply::unreachable(format!("Il Fantino aperto (versione {open}) non è compatibile con questo comando (versione {mine}): chiudilo e riaprilo"))
    }

    /// Codice di uscita della riga di comando (REQ-382).
    pub fn code(&self) -> i32 {
        if self.irraggiungibile { 2 } else if self.ok { 0 } else { 1 }
    }
}

/// Richiesta completa: intestazione, lunghezza in 4 byte little endian, JSON.
pub fn encode_request(r: &Request) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(frame(&serde_json::to_vec(r).unwrap_or_default()));
    out
}

pub fn encode_reply(r: &Reply) -> Vec<u8> {
    frame(&serde_json::to_vec(r).unwrap_or_default())
}

fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_le_bytes().to_vec();
    out.extend(body);
    out
}

/// Legge un blocco con la sua lunghezza; oltre `MAX_FRAME` byte si rifiuta senza leggerlo.
pub fn read_frame(mut r: impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "messaggio troppo grande"));
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    Ok(body)
}

pub fn write_reply(mut w: impl Write, r: &Reply) -> io::Result<()> {
    w.write_all(&encode_reply(r))?;
    w.flush()
}

pub fn decode_request(body: &[u8]) -> Option<Request> {
    serde_json::from_slice(body).ok()
}

pub fn decode_reply(body: &[u8]) -> Option<Reply> {
    serde_json::from_slice(body).ok()
}
