//! Lettura di un file per gli agenti (REQ-393) e controllo che si possa aprire come testo (REQ-387). Il file si apre
//! con `confine::open`, solo se sta nel progetto, e si decodifica come nell'editor.
use super::confine;
use crate::document::LARGE;
use crate::text::{Decoded, decode};
use serde::Serialize;
use std::{io::Read, path::Path};

/// Testo restituito al massimo da una lettura: oltre si chiede un intervallo più piccolo, e la risposta resta sotto il
/// limite dei messaggi sul canale.
pub const MAX_LINES_TEXT: usize = 8 * 1024 * 1024;
/// Un file oltre 10 MB si legge a intervalli, ma deve stare in memoria per decodificarlo: oltre questa dimensione no.
pub const MAX_FILE: u64 = 100 * 1024 * 1024;

/// Righe lette: `da` e `a` sono la prima e l'ultima restituite, `righe` il totale del file.
#[derive(Debug, PartialEq, Serialize)]
pub struct Lines {
    pub testo: String,
    pub da: u32,
    pub a: u32,
    pub righe: u32,
}

fn binary(path: &Path) -> String {
    format!("{} non si può aprire come testo: file binario", path.display())
}

fn unreadable(path: &Path, e: &std::io::Error) -> String {
    format!("{} non si può aprire come testo: {}", path.display(), crate::document::message(e))
}

/// Il file sta nel progetto, è un file normale e si può mostrare come testo; altrimenti il motivo, come nella scheda di
/// REQ-103 e REQ-107. Bastano le prime righe per riconoscere un file binario, come fa l'editor.
pub fn check_text(root: &Path, path: &Path) -> Result<(), String> {
    let (file, _) = confine::open(root, path)?;
    let mut head = Vec::new();
    file.take(8192).read_to_end(&mut head).map_err(|e| unreadable(path, &e))?;
    if matches!(decode(&head), Decoded::Text { .. }) { Ok(()) } else { Err(binary(path)) }
}

/// Righe da `da` ad `a` di un testo già in memoria, per esempio quello di una scheda.
pub fn slice(text: &str, da: Option<u32>, a: Option<u32>) -> Result<Lines, String> {
    let all: Vec<&str> = text.split('\n').collect();
    // Un testo che finisce con un a capo non ha un'ultima riga vuota in più.
    let total = if all.len() > 1 && all.last() == Some(&"") { all.len() - 1 } else { all.len() } as u32;
    let from = da.unwrap_or(1).max(1);
    if from > total.max(1) {
        return Err(format!("Il file ha {total} righe"));
    }
    let to = a.unwrap_or(total).min(total).max(from);
    let mut testo = String::new();
    if total > 0 {
        for (i, l) in all[from as usize - 1..to as usize].iter().enumerate() {
            if i > 0 {
                testo.push('\n');
            }
            testo.push_str(l.strip_suffix('\r').unwrap_or(l));
            if testo.len() > MAX_LINES_TEXT {
                return Err("Il testo chiesto supera 8 MB: indica un intervallo più piccolo con --da e --a".into());
            }
        }
    }
    Ok(Lines { testo, da: from, a: to, righe: total })
}

/// Contenuto su disco, decodificato come nell'editor: un file oltre 10 MB si legge solo indicando le righe (REQ-393).
pub fn from_disk(root: &Path, path: &Path, da: Option<u32>, a: Option<u32>) -> Result<Lines, String> {
    let (file, meta) = confine::open(root, path)?;
    if meta.len() > LARGE && (da.is_none() || a.is_none()) {
        return Err(format!("{} è più grande di 10 MB: indica le righe da leggere con --da e --a", path.display()));
    }
    if meta.len() > MAX_FILE {
        return Err(format!("{} è più grande di 100 MB e non si legge", path.display()));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).map_err(|e| unreadable(path, &e))?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(format!("{} è più grande di 100 MB e non si legge", path.display()));
    }
    let Decoded::Text { text, .. } = decode(&bytes) else { return Err(binary(path)) };
    drop(bytes);
    slice(&text, da, a)
}

/// Testo su disco di un file del progetto, per il lato sinistro di una proposta (REQ-390); `None` se non esiste.
pub fn whole(root: &Path, path: &Path) -> Result<Option<String>, String> {
    if confine::target(root, path).is_ok() && !path.exists() {
        return Ok(None);
    }
    let (file, meta) = confine::open(root, path)?;
    if meta.len() > LARGE {
        return Err(format!("{} è più grande di 10 MB: la proposta non si mostra", path.display()));
    }
    let mut bytes = Vec::new();
    file.take(LARGE + 1).read_to_end(&mut bytes).map_err(|e| unreadable(path, &e))?;
    match decode(&bytes) {
        Decoded::Text { text, .. } => Ok(Some(text)),
        Decoded::Binary => Err(binary(path)),
    }
}
