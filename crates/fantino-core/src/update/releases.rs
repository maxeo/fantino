//! Elenco delle release di Fantino su GitHub e file che descrive l'aggiornamento di una release (REQ-421, REQ-424).
use super::{settings::Channel, version::Version};
use serde::{Deserialize, Serialize};

/// Nome del file che descrive l'aggiornamento, tra i file di ogni release.
pub const DESCRIPTOR: &str = "update.json";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Release {
    /// Versione completa, come nel tag senza `v`: `0.0.2-alpha.3`.
    pub version: String,
    /// Data di pubblicazione, come la scrive GitHub (`2026-12-19T10:00:00Z`).
    pub date: String,
    /// Note della release in Markdown.
    pub notes: String,
    /// Pagina della release su GitHub.
    pub page: String,
    pub assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

/// Legge la risposta di GitHub; le bozze e i tag che non sono versioni non contano.
pub fn parse(json: &str) -> Result<Vec<Release>, String> {
    let raw: Vec<RawRelease> = serde_json::from_str(json).map_err(|_| "risposta di GitHub non valida".to_string())?;
    Ok(raw
        .into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let version = r.tag_name.strip_prefix('v').unwrap_or(&r.tag_name).to_string();
            Version::parse(&version)?;
            Some(Release {
                version,
                date: r.published_at.unwrap_or_default(),
                notes: r.body.unwrap_or_default(),
                page: r.html_url,
                assets: r.assets.into_iter().map(|a| Asset { name: a.name, url: a.browser_download_url }).collect(),
            })
        })
        .collect())
}

/// La versione più recente da proporre: più nuova di quella installata, del canale scelto e non saltata. Nel canale
/// «Alpha» valgono anche le versioni stabili; nel canale «Stabile» solo quelle senza suffisso (REQ-420, REQ-421).
pub fn newest<'a>(list: &'a [Release], installed: &str, channel: Channel, skipped: &[String]) -> Option<&'a Release> {
    let installed = Version::parse(installed)?;
    list.iter()
        .filter_map(|r| Some((Version::parse(&r.version)?, r)))
        .filter(|(v, _)| *v > installed && (channel == Channel::Alpha || v.stable()))
        .filter(|(_, r)| !skipped.contains(&r.version))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r)| r)
}

/// Il programma di installazione di Windows di una release, con la sua firma.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Package {
    /// Nome del file tra quelli della release.
    pub file: String,
    /// Firma di minisign del file, come testo.
    pub signature: String,
}

/// Contenuto di `update.json`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Descriptor {
    pub version: String,
    pub windows: Package,
}

/// Legge `update.json` della release `release` e controlla che descriva quella versione.
pub fn descriptor(json: &str, release: &Release) -> Result<Descriptor, String> {
    let d: Descriptor = serde_json::from_str(json).map_err(|_| format!("{DESCRIPTOR} della release non valido"))?;
    if d.version != release.version {
        return Err(format!("{DESCRIPTOR} descrive la versione {} invece della {}", d.version, release.version));
    }
    if d.windows.file.contains(['/', '\\']) || d.windows.file.is_empty() {
        return Err(format!("{DESCRIPTOR} della release non valido"));
    }
    Ok(d)
}
