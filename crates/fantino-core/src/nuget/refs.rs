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

/// Definizione di una proprietà.
struct Definition {
    name: String,
    value: String,
    place: Place,
    /// La definizione, o il suo gruppo, ha una condizione: il valore non si sa senza valutarla.
    conditional: bool,
}

/// Versione della gestione centralizzata di un pacchetto; `None` se dipende da una condizione.
type Central = (String, Option<(String, Place)>);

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

/// Valore di un elemento figlio o di un attributo con quel nome, senza distinguere maiuscole e minuscole, il nodo che
/// lo contiene e se dipende da una condizione. MSBuild applica prima l'attributo e poi gli elementi figli in ordine:
/// vale l'ultimo elemento figlio, l'attributo solo se non ce ne sono; un elemento con una condizione dà un valore che
/// non si sa senza valutarla.
fn value<'a>(node: Node<'a, 'a>, name: &str) -> Option<(String, Node<'a, 'a>, bool)> {
    if let Some(child) = node.children().filter(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(name)).last() {
        return Some((child.text().unwrap_or_default().trim().to_string(), child, condition(child).is_some()));
    }
    let a = node.attributes().find(|a| a.name().eq_ignore_ascii_case(name))?;
    Some((a.value().trim().to_string(), node, false))
}

fn condition(node: Node) -> Option<String> {
    node.attribute("Condition").map(str::trim).filter(|c| !c.is_empty()).map(String::from)
}

/// Condizioni di un elemento e del suo gruppo.
fn conditions(node: Node) -> Vec<String> {
    [node.parent_element(), Some(node)].into_iter().flatten().filter_map(condition).collect()
}

/// Definizioni delle proprietà, con o senza condizioni.
fn definitions(source: &Source, out: &mut Vec<Definition>) {
    let Ok(doc) = Document::parse(&source.text) else { return };
    for group in doc.root_element().children().filter(|n| n.has_tag_name("PropertyGroup")) {
        for p in group.children().filter(Node::is_element) {
            let place = Place { file: source.shown.clone(), line: line(&doc, p) };
            let conditional = !conditions(p).is_empty();
            out.push(Definition { name: p.tag_name().name().to_string(), value: p.text().unwrap_or_default().trim().to_string(), place, conditional });
        }
    }
}

/// Nome della proprietà se il testo è solo `$(Nome)`.
fn property_name(text: &str) -> Option<&str> {
    let name = text.strip_prefix("$(")?.strip_suffix(')')?;
    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-').then_some(name).filter(|n| !n.is_empty())
}

/// Ultima definizione della proprietà, seguendo le proprietà che valgono solo un'altra proprietà. Se l'ultima ha una
/// condizione il valore non si sa (REQ-455).
fn lookup<'a>(defs: &'a [Definition], name: &str) -> Option<&'a Definition> {
    let last = |n: &str| defs.iter().rfind(|d| d.name.eq_ignore_ascii_case(n)).filter(|d| !d.conditional);
    let mut at = last(name)?;
    for _ in 0..8 {
        match property_name(&at.value) {
            Some(next) => at = last(next)?,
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

/// Pacchetti di un attributo `Include`, `Update` o `Remove`, separati da `;`.
fn ids<'a>(n: Node<'a, 'a>, attribute: &str) -> Vec<&'a str> {
    n.attribute(attribute).map(|v| v.split(';').map(str::trim).filter(|i| !i.is_empty()).collect()).unwrap_or_default()
}

/// Versioni della gestione centralizzata del `Directory.Packages.props`, nell'ordine in cui MSBuild le valuta: `Update`
/// e `Remove` cambiano quelle già lette; un elemento con una condizione rende la versione sconosciuta.
fn central(source: &Source) -> Vec<Central> {
    let Ok(doc) = Document::parse(&source.text) else { return vec![] };
    let mut out: Vec<Central> = vec![];
    let mut set = |id: &str, v: Option<(String, Place)>, add: bool| match out.iter_mut().find(|(i, _)| i.eq_ignore_ascii_case(id)) {
        Some(e) => e.1 = v,
        None if add => out.push((id.to_string(), v)),
        None => {}
    };
    for n in doc.descendants().filter(|n| n.has_tag_name("PackageVersion")) {
        let found = value(n, "Version");
        let sure = conditions(n).is_empty() && !found.as_ref().is_some_and(|f| f.2);
        let version = || found.as_ref().map(|(v, at, _)| (v.clone(), Place { file: source.shown.clone(), line: line(&doc, *at) }));
        for id in ids(n, "Include") {
            set(id, version().filter(|_| sure), true);
        }
        for id in ids(n, "Update") {
            if found.is_some() && !sure {
                set(id, None, false);
            } else if let Some(v) = version() {
                set(id, Some(v), false);
            }
        }
        for id in ids(n, "Remove") {
            set(id, None, false);
        }
    }
    out
}

/// La versione del riferimento dipende da una condizione: Fantino non la mostra (REQ-455).
fn unsure(r: &mut Reference) {
    r.version = None;
    r.property_place = None;
}

/// Riferimenti di un file MSBuild, aggiunti a quelli dei file già letti nell'ordine in cui MSBuild li valuta: `Update`
/// cambia la versione dei riferimenti già aggiunti, `Remove` li toglie.
fn references(source: &Source, cpm: bool, versions: &[Central], defs: &[Definition], out: &mut Vec<Reference>) {
    let Ok(doc) = Document::parse(&source.text) else { return };
    let at = |node: Node| Place { file: source.shown.clone(), line: line(&doc, node) };
    for n in doc.descendants().filter(|n| n.has_tag_name("PackageReference")) {
        let conds = conditions(n);
        // Versione scritta sull'elemento: `VersionOverride`, o `Version` senza la gestione centralizzata.
        let own = value(n, "VersionOverride").or_else(|| value(n, "Version").filter(|_| !cpm));
        for id in ids(n, "Include") {
            let mut r = Reference {
                id: id.to_string(), written: None, version: None, property: None, property_place: None,
                conditions: conds.clone(), place: at(n), version_place: None,
            };
            if let Some((v, node, conditional)) = &own {
                resolve(&mut r, v.clone(), at(*node), defs);
                if *conditional {
                    unsure(&mut r);
                }
            } else if cpm && let Some((_, Some((v, p)))) = versions.iter().find(|(i, _)| i.eq_ignore_ascii_case(id)) {
                // Senza versione certa il riferimento resta senza versione (REQ-455).
                resolve(&mut r, v.clone(), p.clone(), defs);
            }
            out.push(r);
        }
        for id in ids(n, "Update") {
            for r in out.iter_mut().filter(|r| r.id.eq_ignore_ascii_case(id)) {
                match &own {
                    Some((_, _, conditional)) if *conditional || !conds.is_empty() => unsure(r),
                    Some((v, node, _)) => {
                        *r = Reference { written: None, version: None, property: None, property_place: None, ..r.clone() };
                        resolve(r, v.clone(), at(*node), defs);
                    }
                    None => {}
                }
            }
        }
        for id in ids(n, "Remove") {
            if conds.is_empty() {
                out.retain(|r| !r.id.eq_ignore_ascii_case(id));
            } else {
                // Il riferimento resta solo quando le condizioni del gruppo e dell'elemento non sono vere insieme.
                let all = if conds.len() == 1 { conds[0].clone() } else { conds.iter().map(|c| format!("({c})")).collect::<Vec<_>>().join(" and ") };
                for r in out.iter_mut().filter(|r| r.id.eq_ignore_ascii_case(id)) {
                    r.conditions.push(format!("!({all})"));
                }
            }
        }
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

/// Framework di destinazione scritti in `TargetFramework` e `TargetFrameworks` del progetto .NET `file` e del suo
/// `Directory.Build.props`, come sono scritti.
pub fn declared_frameworks(root: &Path, file: &str) -> Vec<String> {
    let path = root.join(file);
    let props = path.parent().and_then(|d| nearest(d, "Directory.Build.props"));
    let mut out: Vec<String> = vec![];
    for p in std::iter::once(path.clone()).chain(props) {
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let Ok(doc) = Document::parse(text.trim_start_matches('\u{feff}')) else { continue };
        let names = doc.descendants()
            .filter(|n| n.has_tag_name("TargetFramework") || n.has_tag_name("TargetFrameworks"))
            .flat_map(|n| n.text().unwrap_or_default().split(';').map(|f| f.trim().to_string()).collect::<Vec<_>>());
        for f in names {
            if !f.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(&f)) {
                out.push(f);
            }
        }
    }
    out
}

/// Il progetto .NET `file` ha un framework di piattaforma, come `net10.0-windows`, e riferimenti con condizioni su
/// `$(TargetFramework)`.
pub fn platform_conditions(root: &Path, file: &str) -> bool {
    let Some(text) = std::fs::read_to_string(root.join(file)).ok() else { return false };
    let Ok(doc) = Document::parse(text.trim_start_matches('\u{feff}')) else { return false };
    let platform = doc.descendants()
        .filter(|n| n.has_tag_name("TargetFramework") || n.has_tag_name("TargetFrameworks"))
        .any(|n| n.text().unwrap_or_default().split(';').any(|f| f.trim().starts_with("net") && f.contains('-')));
    platform && read(root, file).references.iter().any(|r| r.conditions.iter().any(|c| c.to_ascii_lowercase().contains("$(targetframework)")))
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
