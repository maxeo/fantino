//! Avvio del programma prodotto dalla compilazione (REQ-349, REQ-353 - REQ-357, REQ-362): il comando lo dice MSBuild
//! (`RunCommand` e `RunArguments`, come per `dotnet run`), con argomenti, cartella di lavoro e variabili della
//! configurazione.
use super::{Config, projects::ExeProject, same_name};
use crate::{build::{self, Tool}, process::{self, Cancel}};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Programma da avviare.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub dir: PathBuf,
    /// Variabili aggiunte a quelle con cui è partito Fantino (REQ-349).
    pub env: Vec<(String, String)>,
}

/// Argomenti scritti come in una riga di comando di Windows (REQ-349): separati da spazi o tabulazioni, tra virgolette doppie quelli con
/// spazi. Le barre inverse contano solo prima di una virgoletta: un numero pari ne lascia la metà e la virgoletta apre o
/// chiude, un numero dispari ne lascia la metà e una virgoletta; `""` dentro le virgolette è una virgoletta.
pub fn split_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current: Option<String> = None;
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let mut n = 1;
                while chars.next_if_eq(&'\\').is_some() {
                    n += 1;
                }
                let arg = current.get_or_insert_with(String::new);
                if chars.peek() == Some(&'"') {
                    arg.extend(std::iter::repeat_n('\\', n / 2));
                    if n % 2 == 1 {
                        chars.next();
                        arg.push('"');
                    }
                } else {
                    arg.extend(std::iter::repeat_n('\\', n));
                }
            }
            '"' if quoted && chars.next_if_eq(&'"').is_some() => current.get_or_insert_with(String::new).push('"'),
            '"' => {
                quoted = !quoted;
                current.get_or_insert_with(String::new);
            }
            // Come nella riga di comando di Windows separano solo lo spazio e la tabulazione.
            ' ' | '\t' if !quoted => args.extend(current.take()),
            c => current.get_or_insert_with(String::new).push(c),
        }
    }
    args.extend(current);
    args
}

/// Cartella di lavoro: assoluta, relativa alla cartella del progetto .NET, o quella cartella se vuota (REQ-349).
pub fn workdir(project_dir: &Path, workdir: &str) -> PathBuf {
    if workdir.trim().is_empty() { project_dir.to_path_buf() } else { project_dir.join(workdir.trim()) }
}

/// Variabili d'ambiente dell'avvio: quelle della configurazione, i valori chiesti in `values` (una casella vuota non
/// imposta la variabile) e su Windows la cartella dei dati di WebView2 (REQ-351, REQ-356).
pub fn environment(config: &Config, values: &HashMap<String, String>, webview: Option<&Path>) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = config.vars.iter().filter_map(|v| {
        let value = if v.ask { values.get(&v.name).filter(|s| !s.is_empty())?.clone() } else { v.value.clone() };
        Some((v.name.clone(), value))
    }).collect();
    if let Some(dir) = webview && !config.vars.iter().any(|v| same_name(&v.name, "WEBVIEW2_USER_DATA_FOLDER")) {
        env.push(("WEBVIEW2_USER_DATA_FOLDER".into(), dir.to_string_lossy().into_owned()));
    }
    env
}

/// Cartella di WebView2 del progetto .NET `file`, la stessa a ogni avvio (REQ-356).
pub fn webview_folder(data: &Path, root: &Path, file: &str) -> PathBuf {
    let path = root.join(file);
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    data.join("webview2").join(format!("{name}-{:08x}", super::store::hash(&path.to_string_lossy()) as u32))
}

/// Indirizzo scritto da un'app ASP.NET Core quando è pronta: «Now listening on: <indirizzo>» (REQ-355).
pub fn listening(line: &str) -> Option<&str> {
    let address = line.trim().strip_prefix("Now listening on:")?.trim();
    (!address.is_empty()).then_some(address)
}

/// Un indirizzo su cui l'app ascolta da tutte le parti si apre come `localhost`.
fn local(address: &str) -> String {
    let Some((scheme, rest)) = address.split_once("://") else { return address.to_string() };
    let (host, tail) = match rest.strip_prefix('[') {
        Some(v6) => v6.split_once(']').map_or((rest, ""), |(h, t)| (h, t)),
        None => rest.find([':', '/']).map_or((rest, ""), |i| (&rest[..i], &rest[i..])),
    };
    let host = if matches!(host, "*" | "+" | "0.0.0.0" | "::") { "localhost" } else { return address.to_string() };
    format!("{scheme}://{host}{tail}")
}

/// Indirizzo da aprire nel browser quando l'app scrive per la prima volta di essere pronta su `first` (REQ-355): quello
/// della configurazione, relativo al primo indirizzo del profilo (`applicationUrl`), o in mancanza a quello di
/// `ASPNETCORE_URLS`, o altrimenti `first`.
pub fn browser_url(config: &Config, first: &str) -> String {
    let urls = config.vars.iter().find(|v| same_name(&v.name, "ASPNETCORE_URLS") && !v.ask).map(|v| v.value.as_str()).unwrap_or_default();
    let first_of = |list: &'_ str| list.split(';').map(str::trim).find(|u| !u.is_empty()).map(str::to_string);
    let base = first_of(&config.base).or_else(|| first_of(urls)).unwrap_or_else(|| first.to_string());
    let url = config.url.trim();
    let absolute = |u: &str| u.starts_with("http://") || u.starts_with("https://");
    if absolute(url) {
        url.to_string()
    } else if url.is_empty() {
        local(first)
    } else {
        format!("{}/{}", local(&base).trim_end_matches('/'), url.trim_start_matches('/'))
    }
}

/// Su Windows un codice d'uscita dell'host di .NET dice che l'app non è partita, per esempio perché manca il runtime
/// richiesto (REQ-362).
pub fn host_failure(code: i32) -> bool {
    cfg!(windows) && (code as u32) & 0xFFFF_FF00 == 0x8000_8000
}

/// Proprietà di MSBuild dal JSON di `-getProperty`.
pub fn properties(output: &str) -> Option<HashMap<String, String>> {
    let json: serde_json::Value = serde_json::from_str(&output[output.find('{')?..]).ok()?;
    let props = json.get("Properties")?.as_object()?;
    Some(props.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect())
}

/// Framework con cui si compila e si avvia: quello della configurazione o, se è vuoto, il primo del progetto .NET.
/// «Avvia» lo sceglie una volta sola, dopo il salvataggio dei file, e lo passa alla compilazione e all'avvio (REQ-353).
pub fn framework(chosen: &str, project: Option<&ExeProject>) -> String {
    if chosen.is_empty() { project.and_then(|p| p.frameworks.first().cloned()).unwrap_or_default() } else { chosen.to_string() }
}

/// Chiede a MSBuild come si avvia il progetto .NET compilato in Debug e prepara il programma (REQ-353, REQ-364). Con
/// `debug` il programma è l'host `dotnet` con la DLL prodotta, come lo vuole il debugger (REQ-365): sotto `netcoredbg`
/// l'eseguibile di avvio dell'app non parte.
pub fn resolve(root: &Path, data: &Path, config: &Config, project: &ExeProject, values: &HashMap<String, String>, cancel: &Cancel, debug: bool) -> Result<Program, String> {
    let file = root.join(&project.file);
    let plan = build::prepare(root, &file, cancel).map_err(|e| match e {
        build::BuildError::NoSdk => ".NET SDK non trovato".to_string(),
        build::BuildError::GlobalJson { version, .. } => format!("manca il .NET SDK {version} chiesto da global.json"),
        build::BuildError::Failed { message } => message,
    })?;
    let dir = file.parent().unwrap_or(root);
    let mut c = match &plan.tool {
        Tool::Dotnet { exe, .. } => {
            let mut c = build::command(exe, dir);
            c.arg("msbuild");
            c
        }
        Tool::MsBuild { exe, .. } => build::command(exe, dir),
    };
    c.arg(&file).args(["-nologo", "-getProperty:RunCommand", "-getProperty:RunArguments", "-getProperty:TargetPath", "-p:Configuration=Debug"]);
    let framework = framework(&config.framework, Some(project));
    if !framework.is_empty() {
        c.arg(format!("-p:TargetFramework={framework}"));
    }
    let out = process::run(c, None, Some(cancel), |_| {}).map_err(|e| crate::document::message(&e))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let props = properties(&text).filter(|_| out.ok).ok_or_else(|| {
        let detail = out.text();
        let last = detail.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("MSBuild non ha risposto");
        format!("impossibile leggere come si avvia {}: {last}", project.name)
    })?;
    let get = |k: &str| props.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let target = get("TargetPath");
    let host = match &plan.tool {
        Tool::Dotnet { exe, .. } => Some(exe.clone()),
        Tool::MsBuild { .. } => None,
    };
    let (program, mut args) = match get("RunCommand") {
        _ if debug => {
            let dll = target.clone().filter(|t| t.to_ascii_lowercase().ends_with(".dll"));
            let (Some(host), Some(dll)) = (host, dll) else { return Err("il debugger incluso non supporta questo progetto".into()) };
            if !Path::new(&dll).is_file() {
                return Err(format!("file del programma non trovato: {dll}"));
            }
            (host, vec![dll])
        }
        Some(command) => (PathBuf::from(command), split_args(&get("RunArguments").unwrap_or_default())),
        // Per i progetti classici si esegue direttamente il programma prodotto.
        None => (PathBuf::from(target.clone().ok_or("MSBuild non indica il programma da avviare")?), Vec::new()),
    };
    if program.is_absolute() && !program.is_file() {
        return Err(format!("file del programma non trovato: {}", program.display()));
    }
    args.extend(split_args(&config.args));
    let webview = cfg!(windows).then(|| webview_folder(data, root, &project.file));
    Ok(Program { program, args, dir: workdir(dir, &config.workdir), env: environment(config, values, webview.as_deref()) })
}

/// Comando dell'app: senza ingresso dalla console e con l'output da leggere (REQ-357).
pub fn command(p: &Program) -> Command {
    let mut c = Command::new(&p.program);
    c.args(&p.args).current_dir(&p.dir).envs(p.env.iter().map(|(k, v)| (k, v)));
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}
