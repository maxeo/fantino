//! `cerca` per gli agenti: la ricerca nei file (REQ-140 - REQ-153) con le opzioni dei parametri (REQ-391).
use super::args::Search;
use crate::search::{self, Hit, Query};
use serde::Serialize;
use std::{path::Path, sync::Mutex};

/// Risultati al massimo; oltre si dice «2000+».
pub const LIMIT: usize = 2000;

#[derive(Debug, PartialEq, Serialize)]
pub struct Item {
    pub file: String,
    pub riga: u64,
    pub colonna: u64,
    pub testo: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Found {
    pub risultati: Vec<Item>,
    /// Vero se i risultati sono più di `LIMIT`.
    pub oltre: bool,
}

pub fn query(a: &Search) -> Query {
    Query {
        text: a.testo.clone(),
        case_sensitive: a.maiuscole,
        word: a.parola,
        regex: a.regex,
        mask: a.filtro.clone().unwrap_or_default(),
        limit: LIMIT + 1,
        scope: String::new(),
        all: a.fuori_indice,
    }
}

/// Cerca in tutto il progetto, in ordine di file e di riga.
pub fn find(root: &Path, a: &Search) -> Result<Found, String> {
    let hits: Mutex<Vec<Hit>> = Mutex::default();
    search::run(root, &query(a), || false, |h| hits.lock().unwrap().extend(h))?;
    let mut hits = hits.into_inner().unwrap();
    hits.sort_by(|a, b| (a.path.as_str(), a.line, a.column).cmp(&(b.path.as_str(), b.line, b.column)));
    let oltre = hits.len() > LIMIT;
    hits.truncate(LIMIT);
    let risultati = hits.into_iter().map(|h| Item { file: h.path, riga: h.line, colonna: h.column, testo: h.text }).collect();
    Ok(Found { risultati, oltre })
}

/// Testo leggibile della risposta: una riga per risultato, `file:riga:colonna: testo`.
pub fn text(f: &Found) -> String {
    let count = if f.oltre { format!("{LIMIT}+") } else { f.risultati.len().to_string() };
    let mut out = match f.risultati.len() {
        0 => "Nessun risultato".to_string(),
        1 => "1 risultato".to_string(),
        _ => format!("{count} risultati"),
    };
    for i in &f.risultati {
        out.push_str(&format!("\n{}:{}:{}: {}", i.file, i.riga, i.colonna, i.testo));
    }
    out
}
