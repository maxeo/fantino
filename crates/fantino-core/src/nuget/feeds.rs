//! Feed della configurazione NuGet del progetto (REQ-459): ordine e stato da `dotnet nuget list source --format short`,
//! nome e `nuget.config` che li definisce letti dai file. Credenziali e chiavi non si leggono (REQ-432).
use super::{messages::{hidden, redact}, refs::shown};
use roxmltree::Document;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Feed {
    /// Nome nella configurazione o, per un feed senza voce, l'origine com'è: serve a riconoscere il feed e alla finestra
    /// arriva senza credenziali (REQ-432).
    #[serde(serialize_with = "hidden")]
    pub name: String,
    /// Indirizzo o cartella, come lo usa NuGet. Alla finestra arriva senza credenziali nell'indirizzo (REQ-432).
    #[serde(serialize_with = "hidden")]
    pub source: String,
    pub enabled: bool,
    /// `nuget.config` che lo definisce, relativo alla cartella del progetto di Fantino se è dentro, e riga.
    pub config: Option<String>,
    pub line: u32,
    /// Cartella di un feed locale, assoluta se Fantino sa rispetto a cosa vale.
    #[serde(skip)]
    pub folder: Option<PathBuf>,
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

/// Cartella di un feed locale, senza `.` e `..`: una cartella relativa vale rispetto a `base`, la cartella del suo
/// `nuget.config`. Le barre inverse separano le cartelle solo su Windows: su Linux NuGet le tiene nel nome, e così
/// `..\feed` è una cartella che di solito non esiste, come la giudica NuGet. `None` per un indirizzo.
pub fn folder(value: &str, base: Option<&Path>) -> Option<PathBuf> {
    if value.contains("://") {
        return None;
    }
    let value = Path::new(value);
    let full = match base {
        Some(base) if value.is_relative() => base.join(value),
        _ => value.to_path_buf(),
    };
    let mut path = PathBuf::new();
    for c in full.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => match path.components().next_back() {
                Some(Component::Normal(_)) => { path.pop(); }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => path.push(".."),
            },
            c => path.push(c),
        }
    }
    Some(path)
}

/// Testo confrontabile: senza la barra finale, in minuscolo su Windows e negli indirizzi; su Windows le barre inverse
/// diventano barre normali, su Linux restano parte dei nomi, come per NuGet.
fn comparable(v: &str) -> String {
    let v = if cfg!(windows) { v.replace('\\', "/") } else { v.to_string() };
    let v = v.trim_end_matches('/').to_string();
    if cfg!(windows) || v.contains("://") { v.to_lowercase() } else { v }
}

/// Indirizzo o cartella in forma confrontabile; `bare` toglie le credenziali dall'indirizzo.
fn normal(value: &str, base: Option<&Path>, bare: bool) -> String {
    let address = || if bare { redact(value) } else { value.to_string() };
    comparable(&folder(value, base).map_or_else(address, |p| p.to_string_lossy().into_owned()))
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
        // Prima l'origine intera, credenziali e parametri compresi, in tutti i file; solo se non c'è, senza credenziali
        // e parametri: così tra due feed che differiscono solo nei parametri vince quello uguale.
        let (full, bare) = (normal(&source, None, false), normal(&source, None, true));
        let find = |same: &dyn Fn(&Entry, Option<&Path>) -> bool| read.iter().find_map(|c| c.entries.iter().find(|e| same(e, c.path.parent())).map(|e| (c, e)));
        let found = find(&|e, base| e.value == source || normal(&e.value, base, false) == full)
            .or_else(|| find(&|e, base| normal(&e.value, base, true) == bare || e.name == source));
        match found {
            Some((c, e)) => {
                let folder = folder(&source, c.path.parent());
                Feed { name: e.name.clone(), source, enabled, config: Some(shown(root, &c.path)), line: e.line, folder }
            }
            None => Feed { name: source.clone(), folder: folder(&source, None), source, enabled, config: None, line: 0 },
        }
    }).collect();
    Feeds { feeds, mapping: read.iter().any(|c| c.mapping) }
}

/// Il feed nominato nel testo originale di un messaggio di NuGet, che scrive l'indirizzo o la cartella. Vale la
/// corrispondenza più lunga, con l'origine intera, con l'origine senza credenziali e parametri o con la cartella
/// risolta: così tra due feed che differiscono solo nei parametri vince quello scritto nel messaggio.
pub fn named_in<'a>(feeds: &'a [Feed], text: &str) -> Option<&'a Feed> {
    let (full, bare) = (comparable(text), comparable(&redact(text)));
    let longest = |f: &Feed| {
        let keys = [
            (Some(comparable(&f.source)), &full),
            (Some(comparable(&redact(&f.source))), &bare),
            (f.folder.as_ref().map(|p| comparable(&p.to_string_lossy())), &full),
        ];
        keys.into_iter().filter_map(|(k, t)| Some((k?, t))).filter(|(k, t)| !k.is_empty() && t.contains(k.as_str())).map(|(k, _)| k.len()).max()
    };
    feeds.iter().filter(|f| f.enabled).filter_map(|f| Some((longest(f)?, f))).max_by_key(|(n, _)| *n).map(|(_, f)| f)
}

#[cfg(test)]
#[path = "feeds_tests.rs"]
mod tests;
