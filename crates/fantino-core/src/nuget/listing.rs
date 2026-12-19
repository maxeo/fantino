//! Risultati di `dotnet list package --format json`: versioni risolte e pacchetti transitivi (REQ-448, REQ-453), poi
//! versioni nuove, vulnerabilità e deprecazioni dei comandi con `--outdated`, `--vulnerable` e `--deprecated`
//! (REQ-450 - REQ-452), uniti in un solo elenco per progetto .NET e framework di destinazione.
use super::messages::redact_link;
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, path::Path};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Vulnerability {
    /// `Low`, `Moderate`, `High` o `Critical`.
    pub severity: String,
    #[serde(rename(deserialize = "advisoryurl"))]
    pub url: String,
    /// Identità dell'avviso, dall'indirizzo originale: due avvisi i cui indirizzi differiscono solo per un parametro
    /// segreto, tolto da `url`, restano distinti.
    #[serde(skip_deserializing, default)]
    pub id: String,
}

/// Identità di un indirizzo che non ne mostra il contenuto.
fn identity(url: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    format!("{:016x}", h.finish())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Deprecation {
    pub reasons: Vec<String>,
    pub alternative: Option<String>,
}

/// Un pacchetto di un framework di destinazione.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub id: String,
    pub requested: Option<String>,
    pub resolved: Option<String>,
    /// Versione più recente nei feed, se è più recente di quella risolta (REQ-450).
    pub latest: Option<String>,
    /// Con «Pre-release» spenta e una versione risolta pre-release, il .NET SDK propone la versione più recente anche
    /// se è una pre-release, e non dice quale sia la stabile più recente: qui resta quella pre-release (REQ-447).
    pub prerelease_only: Option<String>,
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
    let latest = version(p.latest_version).filter(|l| resolved.as_ref().is_none_or(|r| compare(l, r) == Ordering::Greater));
    let deprecation = (!p.deprecation_reasons.is_empty() || p.alternative_package.is_some())
        .then(|| Deprecation { reasons: p.deprecation_reasons, alternative: p.alternative_package.map(|a| a.id) });
    // L'indirizzo dell'avviso si apre nel browser: restano solo i parametri che non sembrano segreti (REQ-432).
    let vulnerabilities = p.vulnerabilities.into_iter().map(|v| Vulnerability { id: identity(&v.url), url: redact_link(&v.url), ..v }).collect();
    Some(Listed { id: p.id, requested: p.requested_version, resolved, latest, prerelease_only: None, vulnerabilities, deprecation })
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
    // Se non riesce nessun progetto restano gli errori di tutti, ciascuno con il suo progetto.
    if let Some(p) = raw.problems.iter().filter(|p| p.level.eq_ignore_ascii_case("error")).find(|p| p.project.is_none()) {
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

/// Nome del framework `name` come è scritto nel progetto, tra quelli di `declared`. Alcuni .NET SDK (il 10.0.115 su
/// Linux) aggiungono al nome la versione della piattaforma: `net10.0-browser1.0` per `net10.0-browser`. Se il progetto
/// scrive lo stesso framework e la stessa piattaforma senza versione vale il nome del progetto; una versione scritta nel
/// progetto conta (REQ-456).
pub fn as_written(name: &str, declared: &[String]) -> String {
    let split = |f: &str| f.split_once('-').map(|(t, p)| (t.to_string(), p.to_string()));
    let Some((tfm, platform)) = split(name) else { return name.to_string() };
    let bare = platform.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    if bare.len() == platform.len() || bare.is_empty() || !platform[bare.len()..].starts_with(|c: char| c.is_ascii_digit()) {
        return name.to_string();
    }
    declared.iter()
        .find(|d| split(d).is_some_and(|(t, p)| same(&t, &tfm) && same(&p, bare)))
        .cloned()
        .unwrap_or_else(|| name.to_string())
}

/// Nomi dei framework come sono scritti nei progetti: `declared` dà quelli del file di un progetto.
pub fn written_frameworks(listing: &mut Listing, declared: impl Fn(&str) -> Vec<String>) {
    for p in &mut listing.projects {
        if !p.frameworks.iter().any(|f| f.name.contains('-')) {
            continue;
        }
        let names = declared(&p.file);
        for f in &mut p.frameworks {
            f.name = as_written(&f.name, &names);
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Parti di una versione NuGet: numeri, etichette della pre-release; i metadati dopo `+` non contano.
fn parts(v: &str) -> (Vec<u64>, Vec<&str>) {
    let v = v.split_once('+').map_or(v, |(v, _)| v);
    let (main, pre) = v.split_once('-').map_or((v, None), |(m, p)| (m, Some(p)));
    let mut numbers: Vec<u64> = main.split('.').map(|n| n.trim().parse().unwrap_or(0)).collect();
    while numbers.len() > 1 && numbers.last() == Some(&0) {
        numbers.pop();
    }
    (numbers, pre.map(|p| p.split('.').collect()).unwrap_or_default())
}

/// La versione è una pre-release: ha un `-` prima degli eventuali metadati dopo `+`.
pub fn is_prerelease(v: &str) -> bool {
    v.split_once('+').map_or(v, |(v, _)| v).contains('-')
}

/// Confronto di due versioni NuGet come SemVer 2.0: i numeri (fino a quattro, gli zeri finali non contano), poi una
/// stabile viene dopo le sue pre-release; le etichette numeriche si confrontano come numeri e vengono prima delle altre,
/// le altre senza distinguere maiuscole e minuscole; i metadati dopo `+` non contano.
pub fn compare(a: &str, b: &str) -> Ordering {
    let ((x, xp), (y, yp)) = (parts(a), parts(b));
    let n = x.len().max(y.len());
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    if let Some(o) = (0..n).map(|i| at(&x, i).cmp(&at(&y, i))).find(|o| o.is_ne()) {
        return o;
    }
    match (xp.is_empty(), yp.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    for (p, q) in xp.iter().zip(&yp) {
        let o = match (p.parse::<u64>(), q.parse::<u64>()) {
            (Ok(p), Ok(q)) => p.cmp(&q),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            _ => p.to_ascii_lowercase().cmp(&q.to_ascii_lowercase()),
        };
        if o.is_ne() {
            return o;
        }
    }
    xp.len().cmp(&yp.len())
}

/// Con «Pre-release» spenta una versione più recente pre-release non è un aggiornamento: il .NET SDK la propone lo
/// stesso, con `--outdated` senza `--include-prerelease`, se la versione risolta è una pre-release, e in quel caso non
/// dice quale sia la stabile più recente. La versione passa in `prerelease_only`, perché il dettaglio lo dica (REQ-447).
pub fn stable_only(listing: &mut Listing) {
    for f in listing.projects.iter_mut().flat_map(|p| p.frameworks.iter_mut()) {
        for p in f.top.iter_mut().chain(f.transitive.iter_mut()) {
            if p.latest.as_deref().is_some_and(is_prerelease) {
                p.prerelease_only = p.latest.take();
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
                        Kind::Outdated => (at.latest, at.prerelease_only) = (p.latest, p.prerelease_only),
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
