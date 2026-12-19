//! Configurazioni di avvio e avvio delle app .NET (REQ-342 - REQ-364): configurazioni create dai progetti .NET
//! eseguibili e dai loro `launchSettings.json`, configurazioni dell'utente salvate nei dati di Fantino, programma da
//! avviare chiesto a MSBuild dopo la compilazione.
pub mod debug;
pub mod holders;
pub mod launch;
pub mod projects;
pub mod start;
pub mod store;

use projects::ExeProject;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Variabile d'ambiente; con `ask` il valore si chiede a ogni avvio e non si salva (REQ-351).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Var {
    pub name: String,
    pub value: String,
    pub ask: bool,
}

/// Configurazione di avvio (REQ-346).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub name: String,
    /// File del progetto .NET relativo alla cartella del progetto di Fantino, con `/`.
    pub project: String,
    /// Vuoto: il primo del progetto .NET.
    pub framework: String,
    pub args: String,
    /// Vuota: la cartella del progetto .NET.
    pub workdir: String,
    pub vars: Vec<Var>,
    pub browser: bool,
    pub url: String,
    /// Indirizzi del profilo (`applicationUrl`), base di un `url` relativo anche se `ASPNETCORE_URLS` è diverso (REQ-355).
    pub base: String,
}

/// Configurazione dell'elenco.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    #[serde(flatten)]
    pub config: Config,
    /// File da cui è letta una configurazione automatica (REQ-347), relativo alla cartella del progetto di Fantino.
    pub source: Option<String>,
    /// Perché non si può avviare (REQ-350, REQ-363, REQ-364).
    pub blocked: Option<String>,
    /// Perché non si può avviare con il debugger, oltre a `blocked` (REQ-364, REQ-370).
    pub debug_blocked: Option<String>,
}

/// Configurazioni di un progetto di Fantino.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Configs {
    /// «Dai progetti» e «Mie configurazioni», ciascuna in ordine alfabetico (REQ-345).
    pub auto: Vec<Entry>,
    pub mine: Vec<Entry>,
    /// Scelta dall'utente o, al primo uso, la prima dell'elenco (REQ-322).
    pub selected: Option<String>,
    /// Progetti .NET eseguibili, per il campo «Progetto» (REQ-346).
    pub projects: Vec<ExeProject>,
    /// `launchSettings.json` non validi (REQ-343).
    pub warnings: Vec<String>,
}

/// `launchSettings.json` accanto al file di progetto `file`.
pub fn settings_file(file: &str) -> String {
    match file.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/Properties/launchSettings.json"),
        None => "Properties/launchSettings.json".into(),
    }
}

/// Configurazioni automatiche di un progetto eseguibile (REQ-342 - REQ-344); con un `launchSettings.json` non valido,
/// il motivo.
pub fn automatic(root: &Path, p: &ExeProject) -> (Vec<(Config, String)>, Option<String>) {
    let plain = || vec![(Config { name: p.name.clone(), project: p.file.clone(), ..Config::default() }, p.file.clone())];
    let settings = settings_file(&p.file);
    let Ok(text) = std::fs::read_to_string(root.join(&settings)) else { return (plain(), None) };
    let profiles = match launch::parse(&text) {
        Ok(profiles) => profiles,
        Err(reason) => return (plain(), Some(format!("launchSettings.json di {} non è valido: {reason}", p.name))),
    };
    if profiles.is_empty() {
        return (plain(), None);
    }
    let configs = profiles.into_iter().map(|f| {
        let mut vars: Vec<Var> = f.env.into_iter().map(|(name, value)| Var { name, value, ask: false }).collect();
        if !f.application_url.is_empty() && !vars.iter().any(|v| same_name(&v.name, "ASPNETCORE_URLS")) {
            vars.push(Var { name: "ASPNETCORE_URLS".into(), value: f.application_url.clone(), ask: false });
        }
        let config = Config {
            name: format!("{}: {}", p.name, f.name),
            project: p.file.clone(),
            framework: String::new(),
            args: f.args,
            workdir: f.workdir,
            vars,
            browser: f.browser,
            url: f.launch_url,
            base: f.application_url,
        };
        (config, settings.clone())
    });
    (configs.collect(), None)
}

/// Nomi di variabili uguali: su Windows senza distinguere maiuscole e minuscole.
pub fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}

/// Perché la configurazione non si avvia su questo sistema.
fn blocked(config: &Config, projects: &[ExeProject]) -> Option<String> {
    let Some(p) = projects.iter().find(|p| p.file == config.project) else {
        let name = Path::new(&config.project).file_stem().map_or_else(|| config.project.clone(), |n| n.to_string_lossy().into_owned());
        return Some(format!("Il progetto {name} non è più nella soluzione"));
    };
    if cfg!(windows) { None } else { projects::linux_block(p, &config.framework).map(String::from) }
}

/// Perché la configurazione non si avvia con il debugger incluso (REQ-364, REQ-370).
fn debug_blocked(config: &Config, projects: &[ExeProject]) -> Option<String> {
    let p = projects.iter().find(|p| p.file == config.project)?;
    projects::debug_block(p, &config.framework).map(String::from)
}

fn entry(config: Config, source: Option<String>, projects: &[ExeProject]) -> Entry {
    Entry { blocked: blocked(&config, projects), debug_blocked: debug_blocked(&config, projects), config, source }
}

fn sorted(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.sort_by_cached_key(|e| (e.config.name.to_lowercase(), e.config.name.clone()));
    entries
}

/// Le configurazioni del progetto di Fantino nella cartella `root`, i cui file di progetto .NET sono `files`, con quelle
/// dell'utente `saved` (REQ-342 - REQ-350).
pub fn load(root: &Path, files: &[String], saved: &store::Saved) -> Configs {
    let projects: Vec<ExeProject> = files.iter().filter_map(|f| projects::read(root, f)).collect();
    let mut auto = Vec::new();
    let mut warnings = Vec::new();
    for p in &projects {
        let (configs, warning) = automatic(root, p);
        warnings.extend(warning);
        auto.extend(configs.into_iter().map(|(config, source)| entry(config, Some(source), &projects)));
    }
    let mine = saved.mine.iter().map(|c| entry(c.clone(), None, &projects)).collect();
    let (auto, mine) = (sorted(auto), sorted(mine));
    let exists = |name: &str| auto.iter().chain(&mine).any(|e: &Entry| e.config.name == name);
    let selected = saved.selected.clone().filter(|s| exists(s)).or_else(|| auto.iter().chain(&mine).next().map(|e| e.config.name.clone()));
    Configs { auto, mine, selected, projects, warnings }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
