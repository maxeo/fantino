//! Parti del programma per `compila`, `avvia` e `output` degli agenti (REQ-399 - REQ-404): progetto aperto del comando,
//! programma aperto dalle cartelle di output e ultime righe dei pannelli. Compilazione e avvio passano dall'interfaccia,
//! come «Compila» e «Avvia».
use crate::{App, buildops::{self, Builds}, describe, runops::{self, Runs}};
use fantino_core::{
    agents::{args::MAX_OUTPUT_LINES, confine, place::{self, owner}},
    build::output::Output,
    recent::Recent,
    run::holders::{self, Holder},
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use tauri::State;

/// Ultime righe di un pannello e stato dell'app o della compilazione (REQ-403).
#[derive(Serialize)]
pub struct Tail {
    /// Per esempio `in_corso`, `terminata`, `fermata`, `eccezione`, `riuscita`, `non_riuscita`, `nessuna`.
    stato: &'static str,
    /// Stato in una frase.
    testo: String,
    righe: Vec<String>,
    /// Nel pannello ci sono righe prima di quelle date, o ne sono state tolte perché oltre il massimo.
    prima: bool,
    /// Dati in più dello stato, come `pid`, `codice` o `eccezione`.
    #[serde(flatten)]
    altro: Map<String, Value>,
}

impl Tail {
    pub(crate) fn new(stato: &'static str, testo: &str) -> Tail {
        Tail { stato, testo: testo.into(), righe: Vec::new(), prima: false, altro: Map::new() }
    }

    pub(crate) fn with(mut self, v: Value) -> Tail {
        if let Value::Object(m) = v {
            self.altro.extend(m);
        }
        self
    }

    /// Le ultime `n` righe di `output`.
    pub(crate) fn lines(&mut self, output: &Output, n: usize) {
        let lines = output.since(output.end().saturating_sub(n));
        self.prima = output.len() > n || lines.trimmed > 0;
        self.righe = lines.lines;
    }
}

/// Progetto aperto nelle schede (`open`) che contiene `path` (REQ-377): il più interno tra quelli aperti e recenti; se
/// è solo recente, il comando non vale. Con `files` anche l'elenco dei file e la soluzione, come per il progetto attivo.
#[tauri::command(async)]
pub fn agent_project(app: State<App>, path: PathBuf, open: Vec<PathBuf>, files: bool) -> Result<Value, String> {
    confine::plain(&path)?;
    let opened: Vec<Recent> = open.iter().map(|p| Recent::new(p.clone())).collect();
    let mut all = opened.clone();
    all.extend(app.recent.lock().unwrap().iter().cloned());
    let any = owner(&all, &path).map(|(p, _)| p.clone()).ok_or_else(|| place::outside(&path))?;
    let depth = |p: &Recent| p.root.components().count();
    let project = match owner(&opened, &path) {
        Some((p, _)) if depth(p) >= depth(&any) => p.clone(),
        _ => return Err(format!("{} non è aperto in Fantino", any.name)),
    };
    // La destinazione effettiva del percorso, dopo collegamenti e junction, deve stare nel progetto.
    confine::target(&project.root, &path)?;
    if files { serde_json::to_value(describe(project)).map_err(|e| e.to_string()) } else { Ok(json!({ "project": project })) }
}

/// Programma aperto da una cartella di output dei progetti .NET che `target` compila (REQ-400).
#[tauri::command(async)]
pub fn agent_holder(app: State<App>, root: PathBuf, target: PathBuf) -> Result<Option<Holder>, String> {
    let root = app.known(&root)?;
    confine::target(&root, &target)?;
    Ok(holders::holder(&holders::output_dirs(&target), &holders::processes()))
}

/// Ultime `lines` righe del pannello «Avvio» o, con `build`, «Compilazione» del progetto aperto con `project`, e stato
/// (REQ-403). Non cambia nulla.
#[tauri::command]
pub fn agent_output(builds: State<Builds>, runs: State<Runs>, project: PathBuf, build: bool, lines: u32) -> Tail {
    let n = lines.clamp(1, MAX_OUTPUT_LINES) as usize;
    if build { buildops::tail(&builds, Path::new(&project), n) } else { runops::tail(&runs, Path::new(&project), n) }
}
