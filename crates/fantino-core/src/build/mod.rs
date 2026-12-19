//! Compilazione dei progetti .NET (REQ-310 - REQ-340): con il .NET SDK installato, o con MSBuild di Visual Studio per i
//! progetti classici su Windows, come processo legato a Fantino e interrompibile con tutti i suoi figli.
pub mod diagnostic;
pub mod links;
pub mod output;

use crate::process::{self, Cancel};
use diagnostic::{Collector, Diagnostic, LOCKED, lockers};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::SystemTime,
};

/// File che si possono compilare: soluzioni e progetti .NET.
const TARGETS: [&str; 5] = ["sln", "slnx", "csproj", "fsproj", "vbproj"];
const PROJECTS: [&str; 3] = ["csproj", "fsproj", "vbproj"];

/// Perché la compilazione non è partita.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BuildError {
    /// REQ-312.
    NoSdk,
    /// REQ-313: `details` è il testo completo di `dotnet`.
    GlobalJson { version: String, details: String },
    Failed { message: String },
}

/// Programma di compilazione.
#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    Dotnet { exe: PathBuf, version: String },
    MsBuild { exe: PathBuf, version: String },
}

/// Cosa si compila e con quale programma.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub target: PathBuf,
    pub tool: Tool,
    /// Ci sono progetti classici, ma non MSBuild di Visual Studio: si usa `dotnet build` (REQ-314).
    pub classic: bool,
    /// Framework da compilare, quello dell'app da avviare (REQ-353); vuoto: tutti.
    pub framework: String,
}

impl Plan {
    /// Inizio della prima riga dell'output, per esempio «Officina.sln · .NET SDK 10.0.204» (REQ-335).
    pub fn describe(&self) -> String {
        let name = self.target.file_name().unwrap_or_default().to_string_lossy();
        match &self.tool {
            Tool::Dotnet { version, .. } => format!("{name} · .NET SDK {version}"),
            Tool::MsBuild { version, .. } => format!("{name} · MSBuild {version}"),
        }
    }
}

/// Esito di una compilazione finita.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Outcome {
    /// Dal codice di uscita, non dal testo (REQ-334).
    pub ok: bool,
    /// Interrotta con «Ferma» (REQ-339).
    pub stopped: bool,
    pub errors: usize,
    pub warnings: usize,
    /// Errori di file di output usati da un altro programma, con i programmi indicati (REQ-340).
    pub locked: bool,
    pub lockers: Vec<String>,
}

fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Controlla cosa si compila e trova il programma per farlo, a ogni compilazione (REQ-311, REQ-314). «Ferma» (`cancel`)
/// interrompe anche la richiesta della versione del .NET SDK: chi chiama lo riconosce da `cancel`.
pub fn prepare(root: &Path, target: &Path, cancel: &Cancel) -> Result<Plan, BuildError> {
    let fail = |message: &str| BuildError::Failed { message: message.into() };
    if !target.starts_with(root) || !TARGETS.contains(&extension(target).as_str()) {
        return Err(fail("Si compilano solo soluzioni e progetti .NET del progetto aperto"));
    }
    if !target.is_file() {
        return Err(BuildError::Failed { message: format!("{} non esiste più", target.display()) });
    }
    let classic = has_classic(target);
    if cfg!(windows) && classic && let Some(tool) = find_msbuild() {
        return Ok(Plan { target: target.into(), tool, classic: false, framework: String::new() });
    }
    let exe = find_dotnet().ok_or(BuildError::NoSdk)?;
    let version = sdk_version(&exe, target.parent().unwrap_or(root), cancel)?;
    Ok(Plan { target: target.into(), tool: Tool::Dotnet { exe, version }, classic, framework: String::new() })
}

/// Nome di un framework .NET, come `net10.0-windows`: solo lettere, cifre, punti e trattini.
pub fn valid_framework(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

/// `dotnet` nel PATH o nelle cartelle d'installazione predefinite (REQ-311).
pub fn find_dotnet() -> Option<PathBuf> {
    let name = if cfg!(windows) { "dotnet.exe" } else { "dotnet" };
    let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    path.into_iter().chain(install_dirs()).map(|d| d.join(name)).find(|p| p.is_file())
}

#[cfg(windows)]
fn install_dirs() -> Vec<PathBuf> {
    let var = |v: &str, sub: &str| std::env::var_os(v).map(|d| PathBuf::from(d).join(sub));
    [var("ProgramFiles", "dotnet"), var("ProgramW6432", "dotnet"), var("LOCALAPPDATA", r"Microsoft\dotnet"), var("USERPROFILE", ".dotnet")]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(not(windows))]
fn install_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = ["/usr/share/dotnet", "/usr/lib/dotnet", "/usr/lib64/dotnet", "/usr/local/share/dotnet", "/opt/dotnet", "/snap/dotnet-sdk/current"]
        .into_iter()
        .map(PathBuf::from)
        .collect();
    dirs.extend(std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".dotnet")));
    dirs
}

/// Comando senza finestre, ingresso e colori, con le variabili che tengono l'output nella forma di sempre. Lo usano
/// anche le operazioni NuGet.
pub(crate) fn command(exe: &Path, dir: &Path) -> Command {
    let mut c = Command::new(exe);
    c.current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Il logger a terminale di MSBuild riscrive le righe; il benvenuto del primo avvio non serve.
    c.env("MSBUILDTERMINALLOGGER", "off").env("DOTNET_NOLOGO", "1").env("DOTNET_CLI_TELEMETRY_OPTOUT", "1");
    c
}

/// Ciò da cui dipende la versione scelta in una cartella: `dotnet`, le cartelle degli SDK installati e il `global.json`
/// più vicino, con le loro date di modifica.
type SdkKey = (PathBuf, Vec<(PathBuf, Option<SystemTime>)>);
static SDKS: Mutex<Option<HashMap<SdkKey, String>>> = Mutex::new(None);

/// Conta il `dotnet` vero, anche dietro un collegamento come `/usr/bin/dotnet`: la cartella `sdk` è accanto a lui.
/// Senza quella cartella (lanciatori come snap, scoop o asdf) non c'è chiave e la versione si chiede ogni volta.
fn sdk_key(exe: &Path, dir: &Path) -> Option<SdkKey> {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let real = std::fs::canonicalize(exe).ok()?;
    // Con un lanciatore la cartella degli SDK può essere altrove e cambiare senza che cambi il lanciatore.
    let sdk = real.parent()?.join("sdk");
    if !sdk.is_dir() {
        return None;
    }
    let mut parts = vec![real, sdk];
    parts.extend(dir.ancestors().map(|d| d.join("global.json")).find(|f| f.is_file()));
    Some((dir.to_path_buf(), parts.into_iter().map(|p| { let m = modified(&p); (p, m) }).collect()))
}

/// Versione del .NET SDK scelta in `dir`, rispettando il `global.json` (REQ-311, REQ-313). Si chiede a `dotnet` solo
/// se da allora è cambiato qualcosa da cui dipende: risparmia circa 200 ms a ogni compilazione (REQ-416).
/// «Ferma» o «Annulla» (`cancel`) interrompono il comando: chi chiama lo riconosce da `cancel`.
pub(crate) fn sdk_version(exe: &Path, dir: &Path, cancel: &Cancel) -> Result<String, BuildError> {
    let Some(key) = sdk_key(exe, dir) else { return ask_version(exe, dir, cancel) };
    if let Some(v) = SDKS.lock().unwrap().as_ref().and_then(|m| m.get(&key)) {
        return Ok(v.clone());
    }
    let version = ask_version(exe, dir, cancel)?;
    SDKS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, version.clone());
    Ok(version)
}

/// Chiede la versione a `dotnet`, legato a Fantino come gli altri comandi (REQ-320).
fn ask_version(exe: &Path, dir: &Path, cancel: &Cancel) -> Result<String, BuildError> {
    let mut c = command(exe, dir);
    c.arg("--version");
    let (mut stdout, mut details) = (String::new(), String::new());
    let status = process::stream(c, cancel, |_| {}, |line, err| {
        if !err {
            stdout.push_str(line);
            stdout.push('\n');
        }
        details.push_str(line);
        details.push('\n');
    }).map_err(|_| BuildError::NoSdk)?;
    if cancel.cancelled() {
        return Err(BuildError::Failed { message: "Interrotto".into() });
    }
    let version = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or_default();
    if status.success() && version.starts_with(|c: char| c.is_ascii_digit()) {
        return Ok(version.to_string());
    }
    let details = details.trim_end().to_string();
    match requested(&details).or_else(|| global_json(dir)) {
        Some(version) => Err(BuildError::GlobalJson { version, details }),
        None => Err(BuildError::NoSdk),
    }
}

/// Versione chiesta, come la scrive `dotnet` quando non la trova.
pub fn requested(text: &str) -> Option<String> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("Requested SDK version:"))?;
    Some(line.trim().to_string()).filter(|v| !v.is_empty())
}

/// Versione del .NET SDK chiesta dal `global.json` più vicino sopra `dir`.
pub fn global_json(dir: &Path) -> Option<String> {
    let file = dir.ancestors().map(|d| d.join("global.json")).find(|f| f.is_file())?;
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    json.get("sdk")?.get("version")?.as_str().map(String::from)
}

/// Un progetto .NET nel formato precedente allo stile SDK: senza `Sdk` nel `<Project>` né elementi che lo importano.
pub fn is_classic(text: &str) -> bool {
    let Ok(doc) = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')) else { return false };
    let root = doc.root_element();
    if !root.has_tag_name("Project") || root.attribute("Sdk").is_some() {
        return false;
    }
    !root.descendants().any(|n| n.has_tag_name("Sdk") || (n.has_tag_name("Import") && n.attribute("Sdk").is_some()))
}

/// La soluzione o il progetto contengono almeno un progetto classico.
fn has_classic(target: &Path) -> bool {
    let projects = if PROJECTS.contains(&extension(target).as_str()) {
        vec![target.to_path_buf()]
    } else {
        let dir = target.parent().unwrap_or(target);
        crate::solution::load(target).map(|s| s.projects.iter().map(|p| dir.join(&p.file)).collect()).unwrap_or_default()
    };
    projects.iter().filter(|p| PROJECTS.contains(&extension(p).as_str())).any(|p| std::fs::read_to_string(p).is_ok_and(|t| is_classic(&t)))
}

/// MSBuild della versione più recente di Visual Studio o di Build Tools, trovato con `vswhere.exe` (REQ-314).
#[cfg(windows)]
fn find_msbuild() -> Option<Tool> {
    let vswhere = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let mut c = command(&vswhere, vswhere.parent()?);
    c.args(["-latest", "-products", "*", "-requires", "Microsoft.Component.MSBuild", "-find", r"MSBuild\**\Bin\MSBuild.exe"]);
    let out = process::run(c, None, None, |_| {}).ok()?;
    let exe = PathBuf::from(String::from_utf8_lossy(&out.stdout).lines().next()?.trim());
    if !out.ok || !exe.is_file() {
        return None;
    }
    let mut c = command(&exe, exe.parent()?);
    c.args(["-version", "-nologo"]);
    let out = process::run(c, None, None, |_| {}).ok()?;
    let version = String::from_utf8_lossy(&out.stdout).lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or_default().to_string();
    Some(Tool::MsBuild { exe, version })
}

#[cfg(not(windows))]
fn find_msbuild() -> Option<Tool> {
    None
}

/// Compila nella configurazione Debug (REQ-333). `line` riceve ogni riga dell'output, con l'errore o l'avviso che
/// contiene se è nuovo; `root` serve ai percorsi relativi al progetto di Fantino.
pub fn run(plan: &Plan, root: &Path, cancel: &Cancel, mut line: impl FnMut(&str, Option<Diagnostic>)) -> Result<Outcome, BuildError> {
    let dir = plan.target.parent().unwrap_or(root);
    let mut c = match &plan.tool {
        Tool::Dotnet { exe, .. } => {
            let mut c = command(exe, dir);
            c.arg("build").arg(&plan.target).args(["-c", "Debug"]);
            c
        }
        Tool::MsBuild { exe, .. } => {
            let mut c = command(exe, dir);
            c.arg(&plan.target).args(["-restore", "-p:RestorePackagesConfig=true", "-p:Configuration=Debug", "-nologo", "-v:minimal", "-m"]);
            c
        }
    };
    if !plan.framework.is_empty() {
        match plan.tool {
            Tool::Dotnet { .. } => c.args(["-f", &plan.framework]),
            Tool::MsBuild { .. } => c.arg(format!("-p:TargetFramework={}", plan.framework)),
        };
    }
    let mut collector = Collector::new(root);
    let mut outcome = Outcome::default();
    let status = process::stream(c, cancel, |_| {}, |text, _| {
        let d = collector.add(text);
        if let Some(d) = d.as_ref().filter(|d| d.error && LOCKED.contains(&d.code.as_str())) {
            outcome.locked = true;
            for l in lockers(&d.message) {
                if !outcome.lockers.contains(&l) {
                    outcome.lockers.push(l);
                }
            }
        }
        line(text, d);
    });
    outcome.stopped = cancel.cancelled();
    match status {
        Ok(status) => outcome.ok = status.success() && !outcome.stopped,
        Err(_) if outcome.stopped => {}
        // I motivi scritti da Fantino, come «Impossibile controllare i processi della compilazione», restano com'erano.
        Err(e) if e.kind() == std::io::ErrorKind::Other => return Err(BuildError::Failed { message: e.to_string() }),
        Err(e) => return Err(BuildError::Failed { message: format!("La compilazione non è partita: {}", crate::document::message(&e)) }),
    }
    outcome.errors = collector.errors;
    outcome.warnings = collector.warnings;
    Ok(outcome)
}

#[cfg(test)]
#[path = "build_tests.rs"]
mod tests;
