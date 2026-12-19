//! Parametri dei comandi per gli agenti, uguali per la riga di comando e per MCP (REQ-372). Un parametro sconosciuto
//! rende il comando incompatibile: il Fantino aperto non lo esegue nemmeno in parte (REQ-375).
use super::wire::{Reply, Request, version};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Comandi di questo blocco, nell'ordine dell'aiuto.
pub const COMMANDS: [&str; 7] = ["apri", "evidenzia", "diff", "cerca", "stato", "leggi", "percorso"];
/// Un testo proposto o un file da leggere oltre questa dimensione si rifiuta (REQ-390).
pub const MAX_TEXT: usize = 10 * 1024 * 1024;
/// Tappe al massimo in un percorso (REQ-394).
pub const MAX_STOPS: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    pub file: String,
    #[serde(default)]
    pub riga: Option<u32>,
    #[serde(default)]
    pub colonna: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Highlight {
    pub file: String,
    pub riga: u32,
    #[serde(default)]
    pub fine: Option<u32>,
    #[serde(default)]
    pub nota: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diff {
    pub file: String,
    #[serde(default)]
    pub rif: Option<String>,
    /// Testo proposto dall'agente (REQ-390).
    #[serde(default)]
    pub testo: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Search {
    pub testo: String,
    pub regex: bool,
    pub maiuscole: bool,
    pub parola: bool,
    pub filtro: Option<String>,
    pub fuori_indice: bool,
    pub mostra: bool,
    /// Cartella che sceglie il progetto: quella da cui parte il comando, se non indicata (REQ-377).
    pub cartella: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub file: String,
    #[serde(default)]
    pub da: Option<u32>,
    #[serde(default)]
    pub a: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub file: String,
    pub riga: u32,
    #[serde(default)]
    pub fine: Option<u32>,
    #[serde(default)]
    pub nota: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tour {
    pub titolo: String,
    pub tappe: Vec<Stop>,
    /// Cartella rispetto a cui valgono i file relativi delle tappe.
    #[serde(default)]
    pub cartella: String,
}

/// Comandi che mostrano qualcosa: aprono Fantino se è chiuso (REQ-376) e aspettano l'utente se c'è una conferma (REQ-381).
pub fn shows(r: &Request) -> bool {
    match r.comando.as_str() {
        "apri" | "evidenzia" | "diff" | "percorso" => true,
        "cerca" => r.argomenti.get("mostra").and_then(|v| v.as_bool()).unwrap_or(false),
        _ => false,
    }
}

fn parse<T: DeserializeOwned>(r: &Request) -> Result<T, Reply> {
    let args = if r.argomenti.is_null() { serde_json::json!({}) } else { r.argomenti.clone() };
    serde_json::from_value(args).map_err(|e| {
        // Un parametro che questa versione non conosce viene da una versione più nuova (REQ-375).
        if e.to_string().contains("unknown field") { Reply::incompatible(version(), &r.versione) } else { Reply::unreachable(format!("Parametri non validi per {}: {e}", r.comando)) }
    })
}

fn lines(first: u32, last: Option<u32>, what: &str) -> Result<(), Reply> {
    if first == 0 {
        return Err(Reply::unreachable(format!("{what}: le righe partono da 1")));
    }
    match last {
        Some(l) if l < first => Err(Reply::unreachable(format!("{what}: la riga di fine viene prima della prima riga"))),
        _ => Ok(()),
    }
}

/// Controlla una richiesta arrivata dal canale prima di eseguirla: comando conosciuto e parametri validi.
pub fn check(r: &Request) -> Result<(), Reply> {
    match r.comando.as_str() {
        "apri" => {
            let a: Open = parse(r)?;
            if a.riga == Some(0) || a.colonna == Some(0) {
                return Err(Reply::unreachable("apri: righe e colonne partono da 1"));
            }
        }
        "evidenzia" => {
            let a: Highlight = parse(r)?;
            lines(a.riga, a.fine, "evidenzia")?;
        }
        "diff" => {
            let a: Diff = parse(r)?;
            if a.rif.is_some() && a.testo.is_some() {
                return Err(Reply::unreachable("diff: --rif e --proposta non vanno insieme"));
            }
            if a.testo.as_ref().is_some_and(|t| t.len() > MAX_TEXT) {
                return Err(Reply::failed("Il testo proposto supera 10 MB e non si mostra"));
            }
        }
        "cerca" => {
            let a: Search = parse(r)?;
            if a.testo.is_empty() {
                return Err(Reply::unreachable("cerca: manca il testo da cercare"));
            }
        }
        "stato" => {
            parse::<State>(r)?;
        }
        "leggi" => {
            let a: Read = parse(r)?;
            lines(a.da.unwrap_or(1), a.a, "leggi")?;
        }
        "percorso" => {
            parse::<Tour>(r)?;
        }
        _ => return Err(Reply::incompatible(version(), &r.versione)),
    }
    Ok(())
}
