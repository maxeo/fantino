//! Messaggi dei comandi per gli agenti sul canale locale (REQ-373 - REQ-375): intestazione, lunghezza e JSON.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read, Write};

/// Intestazione di una richiesta di un agente; quella della finestra unica è `startup::MAGIC`.
pub const MAGIC: &[u8] = b"FANTINO A\n";
/// Una richiesta può portare un testo proposto di 10 MB, che in JSON può crescere; una risposta di `leggi` porta al
/// massimo 8 MB di testo (`read::MAX_LINES_TEXT`).
pub const MAX_FRAME: usize = 24 * 1024 * 1024;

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

/// Una risposta troppo grande per il canale diventa un errore che lo dice.
pub fn encode_reply(r: &Reply) -> Vec<u8> {
    let body = serde_json::to_vec(r).unwrap_or_default();
    if body.len() <= MAX_FRAME {
        return frame(&body);
    }
    let error = Reply::failed("La risposta supera 24 MB: chiedi meno dati, per esempio un intervallo di righe più piccolo");
    frame(&serde_json::to_vec(&error).unwrap_or_default())
}

fn frame(body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_le_bytes().to_vec();
    out.extend(body);
    out
}

/// Legge un blocco con la sua lunghezza; oltre `MAX_FRAME` byte si rifiuta senza leggerlo. La memoria cresce con i
/// dati che arrivano davvero, non con la lunghezza dichiarata.
pub fn read_frame(mut r: impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "messaggio troppo grande"));
    }
    let mut body = Vec::with_capacity(len.min(64 * 1024));
    r.take(len as u64).read_to_end(&mut body)?;
    if body.len() < len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(body)
}

/// Legge un blocco e lo butta, senza tenerlo in memoria.
pub fn skip_frame(mut r: impl Read) -> io::Result<()> {
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as u64;
    if len > MAX_FRAME as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "messaggio troppo grande"));
    }
    if io::copy(&mut r.take(len), &mut io::sink())? < len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

/// Perché una risposta non è arrivata.
#[derive(Debug, PartialEq)]
pub enum Missing {
    /// Chi ascolta ha chiuso senza scrivere nulla: un Fantino che non conosce i comandi degli agenti.
    Closed,
    /// La risposta non è arrivata in tempo.
    Late,
    /// Sono arrivati dati che non sono una risposta.
    Malformed,
}

/// Legge la risposta e dice perché manca, se manca.
pub fn read_reply(mut r: impl Read) -> Result<Reply, Missing> {
    let late = |e: &io::Error| matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted);
    let mut first = [0; 1];
    match r.read(&mut first) {
        Ok(0) => return Err(Missing::Closed),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Err(Missing::Closed),
        Err(e) if late(&e) => return Err(Missing::Late),
        Err(_) => return Err(Missing::Malformed),
    }
    match read_frame((&first[..]).chain(r)) {
        Ok(body) => decode_reply(&body).ok_or(Missing::Malformed),
        Err(e) if late(&e) => Err(Missing::Late),
        Err(_) => Err(Missing::Malformed),
    }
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
