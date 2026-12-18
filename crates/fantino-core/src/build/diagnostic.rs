//! Errori e avvisi letti dall'output della compilazione, nel formato canonico di MSBuild (REQ-336):
//! `origine : [sottocategoria] error|warning CODICE: messaggio [progetto]`. Le parole `error` e `warning` e i codici
//! restano in inglese anche con il .NET SDK in un'altra lingua (scelta 27).
use serde::Serialize;
use std::{
    collections::HashSet,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// Errore; altrimenti avviso.
    pub error: bool,
    /// Per esempio `CS0103`; vuoto se MSBuild non lo scrive.
    pub code: String,
    pub message: String,
    /// Percorso completo del file, se l'errore ne indica uno.
    pub file: Option<String>,
    /// Il file relativo alla cartella del progetto di Fantino, con `/`, se è dentro.
    pub path: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    /// Nome del progetto .NET che lo segnala.
    pub project: Option<String>,
    /// Strumento che lo segnala quando non c'è un file, per esempio `CSC` o `MSBUILD`.
    pub tool: Option<String>,
}

/// Errori e avvisi di una compilazione, ciascuno una volta sola e nell'ordine in cui la compilazione li scrive.
#[derive(Default)]
pub struct Collector {
    /// Cartella del progetto di Fantino come l'ha aperta l'utente e, se diversa, com'è sul disco: su Windows un nome
    /// breve come `PROGRA~1` diventa quello lungo, che MSBuild scrive.
    roots: Vec<PathBuf>,
    seen: HashSet<(bool, String, String, Option<String>, Option<u32>, Option<u32>, Option<String>)>,
    pub errors: usize,
    pub warnings: usize,
}

impl Collector {
    /// `root`: cartella del progetto di Fantino, per i percorsi relativi.
    pub fn new(root: &Path) -> Collector {
        Collector { roots: roots(root), ..Collector::default() }
    }

    /// L'errore o l'avviso della riga, se è nuovo.
    pub fn add(&mut self, line: &str) -> Option<Diagnostic> {
        let mut d = parse(line)?;
        d.path = d.file.as_deref().and_then(|f| self.roots.iter().find_map(|r| relative(r, Path::new(f))));
        // Lo stesso errore nello stesso punto conta una volta, anche se lo scrivono più progetti o più framework; senza
        // file conta il progetto che lo segnala.
        let owner = if d.file.is_some() { None } else { d.project.clone() };
        let key = (d.error, d.code.clone(), d.message.clone(), d.file.clone(), d.line, d.column, owner);
        if !self.seen.insert(key) {
            return None;
        }
        if d.error { self.errors += 1 } else { self.warnings += 1 }
        Some(d)
    }
}

/// La cartella del progetto di Fantino come l'ha aperta l'utente e, se diversa, com'è sul disco.
pub fn roots(root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![root.to_path_buf()];
    if let Ok(real) = std::fs::canonicalize(root) {
        let real = PathBuf::from(real.to_string_lossy().trim_start_matches(r"\\?\"));
        if real != root {
            roots.push(real);
        }
    }
    roots
}

/// Legge una riga dell'output; `None` se non è un errore né un avviso.
pub fn parse(line: &str) -> Option<Diagnostic> {
    let line = line.trim_end();
    // Con più nodi MSBuild può scrivere davanti il numero del nodo, per esempio `3>`.
    let line = match line.trim_start().split_once('>') {
        Some((n, rest)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => rest,
        _ => line,
    };
    // Una parola `error` può stare anche nel percorso: vale la prima che dà una riga completa.
    let (error, origin, code, text) = categories(line).into_iter().find_map(|(at, error, after)| {
        let (code, text) = after.split_once(':')?;
        let code = code.trim();
        (!code.contains(char::is_whitespace)).then_some(())?;
        Some((error, origin(&line[..at])?, code, text))
    })?;
    let (message, project) = project_suffix(text.trim());
    let mut d = Diagnostic {
        error,
        code: code.to_string(),
        message: message.to_string(),
        file: None,
        path: None,
        line: None,
        column: None,
        project: project.as_deref().map(project_name),
        tool: None,
    };
    if !origin.is_empty() {
        let (name, place) = location(origin);
        if place.is_some() || looks_like_file(name) {
            d.file = Some(absolute(name, project.as_deref()));
            (d.line, d.column) = place.unwrap_or_default();
        } else {
            d.tool = Some(name.to_string());
        }
    }
    Some(d)
}

/// Posizioni delle parole `error` e `warning` che possono aprire la categoria, in ordine, con il testo che segue.
fn categories(line: &str) -> Vec<(usize, bool, &str)> {
    let lower = line.to_ascii_lowercase();
    let mut found = vec![];
    for (word, error) in [("error", true), ("warning", false)] {
        let mut from = 0;
        while let Some(i) = lower[from..].find(word).map(|i| i + from) {
            from = i + word.len();
            let start = i == 0 || line[..i].ends_with(|c: char| c.is_whitespace() || c == ':');
            let after = &line[from..];
            // Dopo la parola: spazi e codice, oppure subito i due punti.
            if start && after.starts_with(|c: char| c.is_whitespace() || c == ':') && after.contains(':') {
                found.push((i, error, after));
            }
        }
    }
    found.sort_by_key(|c| c.0);
    found
}

/// Origine prima della categoria: vuota, oppure seguita dai due punti e da una sottocategoria facoltativa.
fn origin(before: &str) -> Option<&str> {
    let trimmed = before.trim();
    if trimmed.is_empty() {
        return Some("");
    }
    // I due punti che separano l'origine dalla sottocategoria sono gli ultimi, salvo quelli della lettera del disco.
    let colon = trimmed.rfind(':')?;
    if colon == 1 && trimmed.as_bytes()[0].is_ascii_alphabetic() && trimmed[2..].starts_with(['\\', '/']) {
        return None;
    }
    let sub = &trimmed[colon + 1..];
    // La sottocategoria è una parola o due, per esempio `fatal`; un testo lungo non è una riga di MSBuild.
    if sub.split_whitespace().count() > 2 {
        return None;
    }
    Some(trimmed[..colon].trim())
}

/// File e posizione: `file(riga)`, `file(riga,colonna)`, `file(riga-riga)`, `file(riga,colonna,riga,colonna)`.
fn location(origin: &str) -> (&str, Option<(Option<u32>, Option<u32>)>) {
    let Some(inner) = origin.strip_suffix(')') else { return (origin, None) };
    let Some(open) = inner.rfind('(') else { return (origin, None) };
    let place = &inner[open + 1..];
    if place.is_empty() || !place.bytes().all(|b| b.is_ascii_digit() || b == b',' || b == b'-') {
        return (origin, None);
    }
    let mut parts = place.split([',', '-']).map(|n| n.parse::<u32>().ok());
    let line = parts.next().flatten();
    let column = if place.contains(',') { parts.next().flatten() } else { None };
    (inner[..open].trim_end(), Some((line, column)))
}

/// Un'origine senza posizione è un file se ha un percorso o un'estensione, altrimenti è uno strumento come `CSC`.
fn looks_like_file(name: &str) -> bool {
    name.contains(['\\', '/']) || name.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Toglie dalla fine ` [progetto]`; il progetto può portare il framework, come in `App.csproj::TargetFramework=net8.0`.
fn project_suffix(text: &str) -> (&str, Option<String>) {
    if let Some(inner) = text.strip_suffix(']')
        && let Some(open) = inner.rfind(" [")
    {
        let project = &inner[open + 2..];
        let file = project.split("::").next().unwrap_or(project);
        if file.contains(['\\', '/']) || file.contains('.') {
            return (inner[..open].trim_end(), Some(file.to_string()));
        }
    }
    (text, None)
}

/// Nome del progetto .NET dal percorso del file di progetto.
fn project_name(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_string()
}

/// Un percorso relativo vale rispetto alla cartella del progetto .NET che lo segnala; `..` e `.` si risolvono.
fn absolute(file: &str, project: Option<&str>) -> String {
    let p = Path::new(file);
    if p.is_absolute() || file.starts_with(['\\', '/']) {
        return normalize(p).to_string_lossy().into_owned();
    }
    match project.map(Path::new).and_then(Path::parent) {
        Some(dir) if dir.is_absolute() => normalize(&dir.join(p)).to_string_lossy().into_owned(),
        _ => file.to_string(),
    }
}

/// Toglie `.` e risolve `..` senza guardare il disco: `App\..\Shared\A.cs` diventa `Shared\A.cs`.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Percorso relativo a `root` con `/`, se `file` sta dentro; su Windows senza distinguere maiuscole e minuscole.
pub fn relative(root: &Path, file: &Path) -> Option<String> {
    let file = normalize(&if file.is_absolute() { file.to_path_buf() } else { root.join(file) });
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        let s = s.trim_end_matches('/').to_string();
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let (r, f) = (norm(root), norm(&file));
    let rest = f.strip_prefix(&r)?.strip_prefix('/')?;
    // Lo stesso tratto del percorso originale, con maiuscole e minuscole com'erano.
    let original = file.to_string_lossy().replace('\\', "/");
    let start = original.len() - rest.len();
    let rel = original.get(start..)?;
    (!rel.is_empty() && !rel.split('/').any(|p| p == "..")).then(|| rel.to_string())
}

/// Codici dei file di output usati da un altro programma (REQ-340).
pub const LOCKED: [&str; 3] = ["MSB3021", "MSB3027", "CS2012"];

/// Programmi che MSBuild indica come quelli che usano il file, per esempio `"Officina.Web (4120)"`, come
/// «Officina.Web (PID 4120)».
pub fn lockers(message: &str) -> Vec<String> {
    let mut found = vec![];
    for (i, part) in message.split('"').enumerate() {
        if i % 2 == 0 {
            continue;
        }
        for item in part.split(", ") {
            let Some((name, pid)) = item.trim().strip_suffix(')').and_then(|s| s.rsplit_once(" (")) else { continue };
            if !name.is_empty() && !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) {
                let shown = format!("{name} (PID {pid})");
                if !found.contains(&shown) {
                    found.push(shown);
                }
            }
        }
    }
    found
}
