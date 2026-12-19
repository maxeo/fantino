//! Percorso a tappe (REQ-394): controllo delle tappe prima di mostrare qualcosa.
use super::args::{MAX_STOPS, Tour};
use super::place::{inside, owner};
use crate::recent::Recent;
use crate::startup::absolute;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, PartialEq, Serialize)]
pub struct Planned {
    pub titolo: String,
    pub progetto: Recent,
    pub tappe: Vec<Step>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Step {
    /// Percorso nel progetto, con `/`.
    pub file: String,
    pub riga: u32,
    pub fine: u32,
    pub nota: String,
}

/// Tappe tutte valide e dello stesso progetto, o il numero della prima tappa sbagliata con il motivo.
pub fn plan(projects: &[Recent], t: &Tour) -> Result<Planned, String> {
    if t.titolo.trim().is_empty() {
        return Err("Manca il titolo del percorso".into());
    }
    if t.tappe.is_empty() || t.tappe.len() > MAX_STOPS {
        return Err(format!("Il percorso deve avere da 1 a {MAX_STOPS} tappe: ne ha {}", t.tappe.len()));
    }
    let base = Path::new(&t.cartella);
    super::confine::plain(base).map_err(|e| format!("Cartella del percorso non valida: {e}"))?;
    let mut project: Option<&Recent> = None;
    let mut tappe = Vec::new();
    for (i, s) in t.tappe.iter().enumerate() {
        let bad = |why: String| format!("Tappa {}: {why}", i + 1);
        if s.file.trim().is_empty() {
            return Err(bad("manca il file".into()));
        }
        if s.riga == 0 {
            return Err(bad("le righe partono da 1".into()));
        }
        if s.fine.is_some_and(|f| f < s.riga) {
            return Err(bad("la riga di fine viene prima della prima riga".into()));
        }
        let path = absolute(base, Path::new(&s.file));
        if !path.is_absolute() {
            return Err(bad(format!("percorso non valido: {}", s.file)));
        }
        let file = match project {
            None => {
                let (p, rel) = owner(projects, &path).ok_or_else(|| bad(format!("{} non appartiene a nessun progetto di Fantino", path.display())))?;
                project = Some(p);
                rel
            }
            Some(p) => inside(&p.root, &path).ok_or_else(|| bad(format!("{} non è nel progetto {} delle altre tappe", path.display(), p.name)))?,
        };
        if file.is_empty() {
            return Err(bad("indica un file, non la cartella del progetto".into()));
        }
        // Anche un collegamento o una junction non devono portare fuori dal progetto.
        super::confine::target(&project.expect("progetto scelto").root, &path).map_err(bad)?;
        tappe.push(Step { file, riga: s.riga, fine: s.fine.unwrap_or(s.riga), nota: s.nota.clone() });
    }
    Ok(Planned { titolo: t.titolo.clone(), progetto: project.cloned().expect("almeno una tappa"), tappe })
}
