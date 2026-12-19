//! Progetti .NET eseguibili, riconosciuti leggendo il file di progetto senza valutare MSBuild (scelta 18): `OutputType`
//! `Exe` o `WinExe`, oppure l'SDK `Microsoft.NET.Sdk.Web`; esclusi i progetti di test.
use serde::Serialize;
use std::path::Path;

/// Progetto .NET che produce un programma da avviare.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExeProject {
    /// Nome del file di progetto senza estensione.
    pub name: String,
    /// File di progetto relativo alla cartella del progetto di Fantino, con `/`.
    pub file: String,
    /// Framework di destinazione, nell'ordine del file.
    pub frameworks: Vec<String>,
    /// Usa Windows Forms o WPF (REQ-363).
    pub windows: bool,
    /// Progetto classico per .NET Framework, con `TargetFrameworkVersion` (REQ-364).
    pub classic: bool,
    /// `PlatformTarget` è `x86`: il debugger incluso non lo avvia (REQ-370).
    pub x86: bool,
}

/// Il progetto in `file`, relativo a `root`, se è eseguibile e si legge.
pub fn read(root: &Path, file: &str) -> Option<ExeProject> {
    let text = std::fs::read_to_string(root.join(file)).ok()?;
    parse(file, &text)
}

/// Prima occorrenza di ogni proprietà, senza guardare le condizioni.
fn property<'a>(doc: &'a roxmltree::Document, name: &str) -> Option<&'a str> {
    doc.descendants()
        .find(|n| n.has_tag_name(name) && n.parent().is_some_and(|p| p.has_tag_name("PropertyGroup")))
        .and_then(|n| n.text())
        .map(str::trim)
}

fn is_true(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

/// Legge il testo di un file di progetto.
pub fn parse(file: &str, text: &str) -> Option<ExeProject> {
    let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("Project") {
        return None;
    }
    let web_sdk = |s: &str| s.split(';').any(|s| s.trim().split('/').next().is_some_and(|n| n.eq_ignore_ascii_case("Microsoft.NET.Sdk.Web")));
    let web = root.attribute("Sdk").is_some_and(web_sdk)
        || doc.descendants().any(|n| (n.has_tag_name("Sdk") && n.attribute("Name").is_some_and(web_sdk)) || (n.has_tag_name("Import") && n.attribute("Sdk").is_some_and(web_sdk)));
    let exe = property(&doc, "OutputType").is_some_and(|t| t.eq_ignore_ascii_case("Exe") || t.eq_ignore_ascii_case("WinExe"));
    let test = is_true(property(&doc, "IsTestProject"))
        || doc.descendants().any(|n| n.has_tag_name("PackageReference") && n.attribute("Include").is_some_and(|i| i.eq_ignore_ascii_case("Microsoft.NET.Test.Sdk")));
    if !(exe || web) || test {
        return None;
    }
    let frameworks = property(&doc, "TargetFrameworks").or(property(&doc, "TargetFramework")).unwrap_or_default();
    let classic = property(&doc, "TargetFrameworkVersion").is_some_and(|v| v.trim_start_matches(['v', 'V']).starts_with('4'));
    let name = Path::new(file).file_stem()?.to_string_lossy().into_owned();
    Some(ExeProject {
        name,
        file: file.to_string(),
        frameworks: frameworks.split(';').map(str::trim).filter(|f| !f.is_empty()).map(String::from).collect(),
        windows: is_true(property(&doc, "UseWindowsForms")) || is_true(property(&doc, "UseWPF")),
        classic,
        x86: property(&doc, "PlatformTarget").is_some_and(|t| t.eq_ignore_ascii_case("x86")),
    })
}

/// Framework di destinazione di .NET Framework, come `net48` (REQ-364).
pub fn is_net_framework(framework: &str) -> bool {
    framework.strip_prefix("net").is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()))
}

/// Perché il progetto non si avvia con il debugger incluso, con il framework `framework` o il primo se vuoto (REQ-364,
/// REQ-370); i motivi di `linux_block` valgono prima.
pub fn debug_block(p: &ExeProject, framework: &str) -> Option<&'static str> {
    let framework = if framework.is_empty() { p.frameworks.first().map_or("", String::as_str) } else { framework };
    if p.classic || is_net_framework(framework) {
        Some("Il debugger incluso non supporta .NET Framework: usa Avvia")
    } else if p.x86 {
        Some("Il debugger incluso funziona solo con app a 64 bit")
    } else {
        None
    }
}

/// Perché su Linux il progetto non si avvia con il framework `framework`, o il primo se vuoto (REQ-363, REQ-364).
pub fn linux_block(p: &ExeProject, framework: &str) -> Option<&'static str> {
    let framework = if framework.is_empty() { p.frameworks.first().map_or("", String::as_str) } else { framework };
    if p.classic || is_net_framework(framework) {
        Some("Le app .NET Framework si avviano solo su Windows")
    } else if p.windows || framework.to_ascii_lowercase().contains("-windows") {
        Some("Questa app funziona solo su Windows")
    } else {
        None
    }
}
