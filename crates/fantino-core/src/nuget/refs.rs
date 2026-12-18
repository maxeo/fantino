//! Pacchetti diretti letti dai file, senza rete né processi (REQ-449): riferimenti nei file di progetto e nei
//! `Directory.Build.props` e `.targets`, versioni della gestione centralizzata, proprietà MSBuild (REQ-455), condizioni
//! (REQ-456) e `packages.config` (REQ-457). Le posizioni vengono dal parser XML, che le conserva.
use roxmltree::{Document, Node};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Punto di un file: percorso relativo alla cartella del progetto di Fantino, con `/`, o assoluto se è fuori; riga da 1.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub file: String,
    pub line: u32,
}

/// Un riferimento `PackageReference`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub id: String,
    /// Versione com'è scritta nel posto della versione, per esempio `$(AlfaVersion)`, `3.*` o `[12.0.1,13.0)`.
    pub written: Option<String>,
    /// Versione che vale: quella scritta o il valore della proprietà; `None` se Fantino non la trova (REQ-455).
    pub version: Option<String>,
    /// Proprietà MSBuild della versione, con il punto in cui è definita se Fantino lo trova (REQ-455).
    pub property: Option<String>,
    pub property_place: Option<Place>,
    /// Condizioni del riferimento e del suo `ItemGroup` (REQ-456).
    pub conditions: Vec<String>,
    /// Dove sta il riferimento e dove sta la versione (REQ-470).
    pub place: Place,
    pub version_place: Option<Place>,
}

/// Un pacchetto di `packages.config`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfigPackage {
    pub id: String,
    pub version: String,
}

/// Pacchetti di un progetto .NET.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPackages {
    pub name: String,
    /// File del progetto relativo alla cartella del progetto di Fantino, con `/`.
    pub file: String,
    pub references: Vec<Reference>,
    /// Pacchetti di `packages.config`, se il progetto ne ha uno (REQ-457).
    pub packages_config: Option<Vec<ConfigPackage>>,
}

/// File MSBuild letto: testo e percorso mostrato.
struct Source {
    text: String,
    shown: String,
}

/// Definizione senza condizioni di una proprietà.
struct Definition {
    name: String,
    value: String,
    place: Place,
}

/// Percorso mostrato: relativo a `root` con `/` se è dentro, altrimenti assoluto.
pub fn shown(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

/// Il file `name` più vicino, nella cartella `dir` o in quelle superiori, come lo cerca MSBuild.
pub fn nearest(dir: &Path, name: &str) -> Option<PathBuf> {
    dir.ancestors().map(|d| d.join(name)).find(|f| f.is_file())
}

fn load(root: &Path, path: &Path) -> Option<Source> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(Source { text: text.trim_start_matches('\u{feff}').to_string(), shown: shown(root, path) })
}

fn line(doc: &Document, node: Node) -> u32 {
    doc.text_pos_at(node.range().start).row
}

/// Valore di un attributo o di un elemento figlio con quel nome, senza distinguere maiuscole e minuscole, e il nodo
/// che lo contiene.
fn value<'a>(node: Node<'a, 'a>, name: &str) -> Option<(String, Node<'a, 'a>)> {
    if let Some(a) = node.attributes().find(|a| a.name().eq_ignore_ascii_case(name)) {
        return Some((a.value().trim().to_string(), node));
    }
    let child = node.children().find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(name))?;
    Some((child.text().unwrap_or_default().trim().to_string(), child))
}

fn condition(node: Node) -> Option<String> {
    node.attribute("Condition").map(str::trim).filter(|c| !c.is_empty()).map(String::from)
}

/// Condizioni di un elemento e del suo gruppo.
fn conditions(node: Node) -> Vec<String> {
    [node.parent_element(), Some(node)].into_iter().flatten().filter_map(condition).collect()
}

/// Definizioni delle proprietà senza condizioni, né sulla proprietà né sul gruppo.
fn definitions(source: &Source, out: &mut Vec<Definition>) {
    let Ok(doc) = Document::parse(&source.text) else { return };
    for group in doc.root_element().children().filter(|n| n.has_tag_name("PropertyGroup")) {
        for p in group.children().filter(Node::is_element) {
            if !conditions(p).is_empty() {
                continue;
            }
            let place = Place { file: source.shown.clone(), line: line(&doc, p) };
            out.push(Definition { name: p.tag_name().name().to_string(), value: p.text().unwrap_or_default().trim().to_string(), place });
        }
    }
}

/// Nome della proprietà se il testo è solo `$(Nome)`.
fn property_name(text: &str) -> Option<&str> {
    let name = text.strip_prefix("$(")?.strip_suffix(')')?;
    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-').then_some(name).filter(|n| !n.is_empty())
}

/// Ultima definizione della proprietà, seguendo le proprietà che valgono solo un'altra proprietà.
fn lookup<'a>(defs: &'a [Definition], name: &str) -> Option<&'a Definition> {
    let mut at = defs.iter().rfind(|d| d.name.eq_ignore_ascii_case(name))?;
    for _ in 0..8 {
        match property_name(&at.value) {
            Some(next) => at = defs.iter().rfind(|d| d.name.eq_ignore_ascii_case(next))?,
            None => return Some(at),
        }
    }
    None
}

/// Versione `written` scritta in `place`: il suo valore e l'eventuale proprietà.
fn resolve(reference: &mut Reference, written: String, place: Place, defs: &[Definition]) {
    reference.version_place = Some(place);
    if let Some(name) = property_name(&written) {
        reference.property = Some(name.to_string());
        if let Some(d) = lookup(defs, name) {
            reference.version = Some(d.value.clone()).filter(|v| !v.is_empty() && !v.contains("$("));
            reference.property_place = Some(d.place.clone());
        }
    } else if !written.contains("$(") && !written.is_empty() {
        reference.version = Some(written.clone());
    }
    reference.written = Some(written);
}

/// Versioni della gestione centralizzata: `PackageVersion` senza condizioni del `Directory.Packages.props`.
fn central(source: &Source) -> Vec<(String, String, Place)> {
    let Ok(doc) = Document::parse(&source.text) else { return vec![] };
    doc.descendants()
        .filter(|n| n.has_tag_name("PackageVersion") && conditions(*n).is_empty())
        .filter_map(|n| {
            let id = n.attribute("Include")?.trim().to_string();
            let (version, at) = value(n, "Version")?;
            Some((id, version, Place { file: source.shown.clone(), line: line(&doc, at) }))
        })
        .collect()
}

/// Riferimenti di un file MSBuild.
fn references(source: &Source, cpm: bool, versions: &[(String, String, Place)], defs: &[Definition], out: &mut Vec<Reference>) {
    let Ok(doc) = Document::parse(&source.text) else { return };
    for n in doc.descendants().filter(|n| n.has_tag_name("PackageReference")) {
        // `Update` cambia un riferimento che esiste già: non ne aggiunge uno.
        let Some(id) = n.attribute("Include").map(str::trim).filter(|i| !i.is_empty()) else { continue };
        let place = Place { file: source.shown.clone(), line: line(&doc, n) };
        let mut r = Reference {
            id: id.to_string(), written: None, version: None, property: None, property_place: None,
            conditions: conditions(n), place: place.clone(), version_place: None,
        };
        let at = |node: Node| Place { file: source.shown.clone(), line: line(&doc, node) };
        if let Some((v, node)) = value(n, "VersionOverride") {
            resolve(&mut r, v, at(node), defs);
        } else if cpm {
            if let Some((_, v, p)) = versions.iter().find(|(i, ..)| i.eq_ignore_ascii_case(id)) {
                resolve(&mut r, v.clone(), p.clone(), defs);
            }
        } else if let Some((v, node)) = value(n, "Version") {
            resolve(&mut r, v, at(node), defs);
        }
        out.push(r);
    }
}

fn packages_config(path: &Path) -> Option<Vec<ConfigPackage>> {
    let text = std::fs::read_to_string(path).ok()?;
    let doc = Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    Some(doc.descendants()
        .filter(|n| n.has_tag_name("package"))
        .filter_map(|n| Some(ConfigPackage { id: n.attribute("id")?.to_string(), version: n.attribute("version").unwrap_or_default().to_string() }))
        .collect())
}

/// Pacchetti del progetto .NET `file`, relativo a `root`.
pub fn read(root: &Path, file: &str) -> ProjectPackages {
    let path = root.join(file);
    let dir = path.parent().unwrap_or(root);
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let project = load(root, &path);
    let build_props = nearest(dir, "Directory.Build.props").and_then(|p| load(root, &p));
    let build_targets = nearest(dir, "Directory.Build.targets").and_then(|p| load(root, &p));
    let packages_props = nearest(dir, "Directory.Packages.props").and_then(|p| load(root, &p));
    // Ordine in cui MSBuild valuta le proprietà: vince l'ultima definizione.
    let mut defs = vec![];
    for s in [&build_props, &packages_props, &project, &build_targets].into_iter().flatten() {
        definitions(s, &mut defs);
    }
    let cpm = lookup(&defs, "ManagePackageVersionsCentrally").is_some_and(|d| d.value.eq_ignore_ascii_case("true"));
    let versions = packages_props.as_ref().filter(|_| cpm).map(central).unwrap_or_default();
    let mut refs = vec![];
    for s in [&build_props, &project, &build_targets].into_iter().flatten() {
        references(s, cpm, &versions, &defs, &mut refs);
    }
    ProjectPackages { name, file: file.to_string(), references: refs, packages_config: packages_config(&dir.join("packages.config")) }
}

#[cfg(test)]
#[path = "refs_tests.rs"]
mod tests;
