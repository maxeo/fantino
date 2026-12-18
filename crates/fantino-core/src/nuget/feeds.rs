//! Feed della configurazione NuGet del progetto (REQ-459): ordine e stato da `dotnet nuget list source --format short`,
//! nome e `nuget.config` che li definisce letti dai file. Credenziali e chiavi non si leggono (REQ-432).
use super::refs::shown;
use roxmltree::Document;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Feed {
    pub name: String,
    /// Indirizzo o cartella, come lo usa NuGet.
    pub source: String,
    pub enabled: bool,
    /// `nuget.config` che lo definisce, relativo alla cartella del progetto di Fantino se è dentro, e riga.
    pub config: Option<String>,
    pub line: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Feeds {
    pub feeds: Vec<Feed>,
    /// La mappatura delle origini è attiva.
    pub mapping: bool,
}

/// Una voce `add` di `packageSources`.
struct Entry {
    name: String,
    value: String,
    line: u32,
}

/// Un `nuget.config` letto.
struct Config {
    path: PathBuf,
    entries: Vec<Entry>,
    mapping: bool,
}

const NAMES: [&str; 3] = ["nuget.config", "NuGet.config", "NuGet.Config"];

/// I `nuget.config` che NuGet usa per la cartella `dir`, dal più vicino: cartella e superiori, utente, computer.
pub fn configs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = dir.ancestors().filter_map(config_in).collect();
    let listed = |d: PathBuf| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("config"))).collect()).unwrap_or_default();
        v.sort();
        v
    };
    for user in user_dirs() {
        out.extend(config_in(&user));
        out.extend(listed(user.join("config")));
    }
    for machine in machine_dirs() {
        out.extend(listed(machine));
    }
    out
}

/// Il `nuget.config` della cartella, con il nome com'è scritto su disco: su Windows vale ogni combinazione di maiuscole.
fn config_in(dir: &Path) -> Option<PathBuf> {
    let ours = |n: &str| NAMES.contains(&n) || (cfg!(windows) && n.eq_ignore_ascii_case("nuget.config"));
    let mut names: Vec<String> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| ours(n)).collect();
    names.sort_by_key(|n| NAMES.iter().position(|x| x == n).unwrap_or(NAMES.len()));
    names.into_iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

#[cfg(windows)]
fn user_dirs() -> Vec<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("NuGet")).into_iter().collect()
}

#[cfg(not(windows))]
fn user_dirs() -> Vec<PathBuf> {
    std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".nuget").join("NuGet")).into_iter().collect()
}

#[cfg(windows)]
fn machine_dirs() -> Vec<PathBuf> {
    std::env::var_os("ProgramFiles(x86)").map(|d| PathBuf::from(d).join("NuGet").join("Config")).into_iter().collect()
}

#[cfg(not(windows))]
fn machine_dirs() -> Vec<PathBuf> {
    vec![std::env::var_os("NUGET_COMMON_APPLICATION_DATA").map_or_else(|| PathBuf::from("/etc/opt"), PathBuf::from).join("NuGet").join("Config")]
}

fn read(path: &Path) -> Option<Config> {
    let text = std::fs::read_to_string(path).ok()?;
    let doc = Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    let root = doc.root_element();
    let section = |name: &str| root.children().find(|n| n.has_tag_name(name));
    let entries = section("packageSources").map(|s| s.children().filter(|n| n.has_tag_name("add")).filter_map(|n| Some(Entry {
        name: n.attribute("key")?.to_string(),
        value: n.attribute("value")?.to_string(),
        line: doc.text_pos_at(n.range().start).row,
    })).collect()).unwrap_or_default();
    let mapping = section("packageSourceMapping").is_some_and(|s| s.children().any(|n| n.has_tag_name("packageSource")));
    Some(Config { path: path.to_path_buf(), entries, mapping })
}

/// Indirizzo o cartella in forma confrontabile: una cartella relativa vale rispetto al suo `nuget.config`, e `..` si
/// toglie come fa NuGet.
fn normal(value: &str, base: Option<&Path>) -> String {
    let v = match base {
        Some(base) if !value.contains("://") && !Path::new(value).is_absolute() => {
            let mut path = PathBuf::new();
            for c in base.join(value).components() {
                match c {
                    std::path::Component::ParentDir => { path.pop(); }
                    std::path::Component::CurDir => {}
                    c => path.push(c),
                }
            }
            path.to_string_lossy().into_owned()
        }
        _ => value.to_string(),
    };
    let v = v.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) || v.contains("://") { v.to_lowercase() } else { v }
}

/// Righe di `dotnet nuget list source --format short`: `E` o `D` e l'origine.
pub fn parse_short(text: &str) -> Vec<(bool, String)> {
    text.lines()
        .filter_map(|l| {
            let (flag, source) = l.trim().split_once(char::is_whitespace)?;
            let enabled = match flag { "E" => true, "D" => false, _ => return None };
            Some((enabled, source.trim().to_string()))
        })
        .collect()
}

/// Feed nell'ordine di NuGet, con il nome e il `nuget.config` più vicino che li definisce.
pub fn describe(root: &Path, configs: &[PathBuf], listed: Vec<(bool, String)>) -> Feeds {
    let read: Vec<Config> = configs.iter().filter_map(|p| read(p)).collect();
    let feeds = listed.into_iter().map(|(enabled, source)| {
        let key = normal(&source, None);
        let found = read.iter().find_map(|c| {
            let base = c.path.parent();
            c.entries.iter().find(|e| normal(&e.value, base) == key || e.name == source).map(|e| (c, e))
        });
        match found {
            Some((c, e)) => Feed { name: e.name.clone(), source, enabled, config: Some(shown(root, &c.path)), line: e.line },
            None => Feed { name: source.clone(), source, enabled, config: None, line: 0 },
        }
    }).collect();
    Feeds { feeds, mapping: read.iter().any(|c| c.mapping) }
}

/// Il feed nominato nel testo di un messaggio di NuGet, che scrive l'indirizzo o la cartella.
pub fn named_in<'a>(feeds: &'a [Feed], text: &str) -> Option<&'a Feed> {
    let text = normal(text, None);
    feeds.iter().filter(|f| f.enabled).max_by_key(|f| {
        let key = normal(&f.source, None);
        if text.contains(&key) { key.len() } else { 0 }
    }).filter(|f| text.contains(&normal(&f.source, None)))
}

#[cfg(test)]
#[path = "feeds_tests.rs"]
mod tests;
