//! Risultati di `dotnet list package --format json`: versioni risolte e pacchetti transitivi (REQ-448, REQ-453), poi
//! versioni nuove, vulnerabilità e deprecazioni dei comandi con `--outdated`, `--vulnerable` e `--deprecated`
//! (REQ-450 - REQ-452), uniti in un solo elenco per progetto .NET e framework di destinazione.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vulnerability {
    /// `Low`, `Moderate`, `High` o `Critical`.
    pub severity: String,
    #[serde(rename(deserialize = "advisoryurl"))]
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Deprecation {
    pub reasons: Vec<String>,
    pub alternative: Option<String>,
}

/// Un pacchetto di un framework di destinazione.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Listed {
    pub id: String,
    pub requested: Option<String>,
    pub resolved: Option<String>,
    /// Versione più recente nei feed, se è diversa da quella risolta (REQ-450).
    pub latest: Option<String>,
    pub vulnerabilities: Vec<Vulnerability>,
    pub deprecation: Option<Deprecation>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Framework {
    pub name: String,
    pub top: Vec<Listed>,
    pub transitive: Vec<Listed>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ListedProject {
    /// File del progetto come in `refs`: relativo alla cartella del progetto di Fantino, con `/`.
    pub file: String,
    pub frameworks: Vec<Framework>,
}

/// Errore di un solo progetto .NET: gli altri sono elencati lo stesso.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectProblem {
    /// File del progetto come in `refs`.
    pub file: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Listing {
    pub projects: Vec<ListedProject>,
    pub problems: Vec<ProjectProblem>,
}

/// Cosa aggiunge un comando all'elenco di base.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Outdated,
    Vulnerable,
    Deprecated,
}

#[derive(Deserialize)]
struct RawReport {
    #[serde(default)]
    problems: Vec<RawProblem>,
    #[serde(default)]
    projects: Vec<RawProject>,
}

#[derive(Deserialize)]
struct RawProblem {
    /// Il problema di un solo progetto, per esempio uno con packages.config, non ferma gli altri.
    project: Option<String>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    level: String,
}

#[derive(Deserialize)]
struct RawProject {
    path: String,
    #[serde(default)]
    frameworks: Vec<RawFramework>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFramework {
    framework: String,
    #[serde(default)]
    top_level_packages: Vec<RawPackage>,
    #[serde(default)]
    transitive_packages: Vec<RawPackage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPackage {
    id: String,
    requested_version: Option<String>,
    resolved_version: Option<String>,
    latest_version: Option<String>,
    #[serde(default)]
    vulnerabilities: Vec<Vulnerability>,
    #[serde(default)]
    deprecation_reasons: Vec<String>,
    alternative_package: Option<RawAlternative>,
    /// Riferimenti impliciti dell'SDK, fuori da questa fase.
    auto_referenced: Option<String>,
}

#[derive(Deserialize)]
struct RawAlternative {
    id: String,
}

/// Una versione comincia con una cifra: per un pacchetto che non è nei feed `latestVersion` contiene invece un testo
/// nella lingua dell'SDK.
fn version(v: Option<String>) -> Option<String> {
    v.filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
}

fn listed(p: RawPackage) -> Option<Listed> {
    if p.auto_referenced.as_deref().is_some_and(|a| a.eq_ignore_ascii_case("true")) {
        return None;
    }
    let resolved = version(p.resolved_version);
    let latest = version(p.latest_version).filter(|l| Some(l) != resolved.as_ref());
    let deprecation = (!p.deprecation_reasons.is_empty() || p.alternative_package.is_some())
        .then(|| Deprecation { reasons: p.deprecation_reasons, alternative: p.alternative_package.map(|a| a.id) });
    Some(Listed { id: p.id, requested: p.requested_version, resolved, latest, vulnerabilities: p.vulnerabilities, deprecation })
}

/// File del progetto come in `refs`: `dotnet` lo scrive assoluto, con `/`.
fn relative(root: &Path, path: &str) -> String {
    let path = Path::new(path);
    match path.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => {
            // Su Windows maiuscole e minuscole della cartella possono essere diverse.
            let (p, r) = (path.to_string_lossy().replace('\\', "/"), root.to_string_lossy().replace('\\', "/"));
            let r = r.trim_end_matches('/');
            if cfg!(windows) && p.len() > r.len() && p[..r.len()].eq_ignore_ascii_case(r) && p.as_bytes()[r.len()] == b'/' {
                p[r.len() + 1..].to_string()
            } else {
                p
            }
        }
    }
}

/// Legge il JSON di un comando; un problema di livello `error` che non riguarda un solo progetto, o senza progetti
/// elencati, è il motivo dell'errore. Gli errori dei singoli progetti restano nell'elenco.
pub fn parse(text: &str, root: &Path) -> Result<Listing, String> {
    let start = text.find('{').ok_or_else(|| text.trim().to_string())?;
    let raw: RawReport = serde_json::from_str(&text[start..]).map_err(|_| text.trim().to_string())?;
    let mut errors = raw.problems.iter().filter(|p| p.level.eq_ignore_ascii_case("error"));
    if let Some(p) = errors.clone().find(|p| p.project.is_none()).or_else(|| errors.next().filter(|_| raw.projects.is_empty())) {
        return Err(p.text.clone());
    }
    let problems = raw.problems.iter()
        .filter(|p| p.level.eq_ignore_ascii_case("error"))
        .filter_map(|p| Some(ProjectProblem { file: relative(root, p.project.as_deref()?), text: p.text.trim().to_string() }))
        .collect();
    let projects = raw.projects.into_iter().map(|p| ListedProject {
        file: relative(root, &p.path),
        frameworks: p.frameworks.into_iter().map(|f| Framework {
            name: f.framework,
            top: f.top_level_packages.into_iter().filter_map(listed).collect(),
            transitive: f.transitive_packages.into_iter().filter_map(listed).collect(),
        }).collect(),
    }).collect();
    Ok(Listing { projects, problems })
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Toglie le versioni più recenti che sono pre-release: con `--outdated` senza `--include-prerelease` il .NET SDK le
/// propone lo stesso se la versione risolta è una pre-release (REQ-447).
pub fn stable_only(listing: &mut Listing) {
    for f in listing.projects.iter_mut().flat_map(|p| p.frameworks.iter_mut()) {
        for p in f.top.iter_mut().chain(f.transitive.iter_mut()) {
            if p.latest.as_ref().is_some_and(|l| l.contains('-')) {
                p.latest = None;
            }
        }
    }
}

/// Aggiunge a `base` ciò che dice il comando `kind`, per gli stessi progetti, framework e pacchetti, e gli errori dei
/// singoli progetti.
pub fn merge(base: &mut Listing, extra: Listing, kind: Kind) {
    for p in extra.problems {
        if !base.problems.contains(&p) {
            base.problems.push(p);
        }
    }
    for project in extra.projects {
        let Some(target) = base.projects.iter_mut().find(|p| same(&p.file, &project.file)) else { continue };
        for framework in project.frameworks {
            let Some(into) = target.frameworks.iter_mut().find(|f| same(&f.name, &framework.name)) else { continue };
            for (list, from) in [(&mut into.top, framework.top), (&mut into.transitive, framework.transitive)] {
                for p in from {
                    let Some(at) = list.iter_mut().find(|l| same(&l.id, &p.id)) else { continue };
                    match kind {
                        Kind::Outdated => at.latest = p.latest,
                        Kind::Vulnerable => at.vulnerabilities = p.vulnerabilities,
                        Kind::Deprecated => at.deprecation = p.deprecation,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "listing_tests.rs"]
mod tests;
