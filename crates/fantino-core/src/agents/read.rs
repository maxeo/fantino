//! Lettura di un file per gli agenti (REQ-393) e controllo che si possa aprire come testo (REQ-387).
use crate::document::{LARGE, message};
use crate::text::{Decoded, decode};
use serde::Serialize;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
};

/// Righe lette: `da` e `a` sono la prima e l'ultima restituite, `righe` il totale del file.
#[derive(Debug, PartialEq, Serialize)]
pub struct Lines {
    pub testo: String,
    pub da: u32,
    pub a: u32,
    pub righe: u32,
}

/// Le prime righe bastano per riconoscere un file binario, come fa l'editor (REQ-103).
fn binary(path: &Path) -> Result<bool, String> {
    let mut head = Vec::new();
    let file = File::open(path).map_err(|e| unreadable(path, &e))?;
    file.take(8192).read_to_end(&mut head).map_err(|e| unreadable(path, &e))?;
    Ok(!matches!(decode(&head), Decoded::Text { .. }))
}

fn unreadable(path: &Path, e: &std::io::Error) -> String {
    format!("{} non si può aprire come testo: {}", path.display(), message(e))
}

/// Il file esiste e si può mostrare come testo; altrimenti il motivo, come nella scheda di REQ-103 e REQ-107.
pub fn check_text(path: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("File non trovato: {}", path.display()),
        _ => unreadable(path, &e),
    })?;
    if meta.is_dir() {
        return Err(format!("{} è una cartella, non un file", path.display()));
    }
    if binary(path)? {
        return Err(format!("{} non si può aprire come testo: file binario", path.display()));
    }
    Ok(())
}

/// Righe da `da` ad `a` di un testo già in memoria, per esempio quello di una scheda.
pub fn slice(text: &str, da: Option<u32>, a: Option<u32>) -> Result<Lines, String> {
    let all: Vec<&str> = text.split('\n').collect();
    // Un testo che finisce con un a capo non ha un'ultima riga vuota in più.
    let total = if all.len() > 1 && all.last() == Some(&"") { all.len() - 1 } else { all.len() } as u32;
    pick(total, da, a, |from, to| all[from as usize - 1..to as usize].iter().map(|l| l.strip_suffix('\r').unwrap_or(l)).collect::<Vec<_>>().join("\n"))
}

fn pick(total: u32, da: Option<u32>, a: Option<u32>, take: impl FnOnce(u32, u32) -> String) -> Result<Lines, String> {
    let from = da.unwrap_or(1).max(1);
    if from > total.max(1) {
        return Err(format!("Il file ha {total} righe"));
    }
    let to = a.unwrap_or(total).min(total).max(from);
    Ok(Lines { testo: if total == 0 { String::new() } else { take(from, to) }, da: from, a: to, righe: total })
}

/// Contenuto su disco: un file oltre 10 MB si legge solo indicando le righe, una alla volta (REQ-393).
pub fn from_disk(path: &Path, da: Option<u32>, a: Option<u32>) -> Result<Lines, String> {
    check_text(path)?;
    let size = std::fs::metadata(path).map_err(|e| unreadable(path, &e))?.len();
    if size <= LARGE {
        let bytes = std::fs::read(path).map_err(|e| unreadable(path, &e))?;
        let Decoded::Text { text, .. } = decode(&bytes) else { return Err(format!("{} non si può aprire come testo: file binario", path.display())) };
        return slice(&text, da, a);
    }
    if da.is_none() || a.is_none() {
        return Err(format!("{} è più grande di 10 MB: indica le righe da leggere con --da e --a", path.display()));
    }
    let (from, to) = (da.unwrap_or(1).max(1), a.unwrap_or(1));
    let mut out = Vec::new();
    let mut total = 0u32;
    for line in BufReader::new(File::open(path).map_err(|e| unreadable(path, &e))?).split(b'\n') {
        let line = line.map_err(|e| unreadable(path, &e))?;
        total += 1;
        if (from..=to).contains(&total) {
            let text = String::from_utf8_lossy(&line).into_owned();
            out.push(text.strip_suffix('\r').map(str::to_string).unwrap_or(text));
        }
    }
    pick(total, Some(from), Some(to), |_, _| out.join("\n"))
}
