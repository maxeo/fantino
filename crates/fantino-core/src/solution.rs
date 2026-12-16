//! Lettura di progetti e cartelle di soluzione da un file .sln o .slnx.
use serde::Serialize;
use std::{collections::HashMap, path::{Path, PathBuf}};

/// GUID del tipo "cartella di soluzione".
const FOLDER: &str = "{2150E333-8FDC-42A3-9474-1A3956D46DE8}";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    pub name: String,
    /// Cartella del progetto relativa alla root, con `/`.
    pub dir: String,
    /// Cartelle di soluzione che lo contengono, dalla più esterna.
    pub folders: Vec<String>,
    /// File del progetto relativo alla root, con `/`, per il menu del clic destro.
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Solution {
    pub name: String,
    pub projects: Vec<Project>,
}

pub fn parse_sln(text: &str) -> Vec<Project> {
    let mut items = vec![];
    let mut folders = HashMap::new();
    let mut parents = HashMap::new();
    let mut nested = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("Project(") {
            let q: Vec<&str> = line.split('"').collect();
            let (Some(kind), Some(name), Some(path), Some(id)) = (q.get(1), q.get(3), q.get(5), q.get(7)) else { continue };
            if kind.eq_ignore_ascii_case(FOLDER) {
                folders.insert(id.to_uppercase(), name.to_string());
            } else {
                items.push((name.to_string(), path.replace('\\', "/"), id.to_uppercase()));
            }
        } else if line.starts_with("GlobalSection") {
            nested = line.contains("NestedProjects");
        } else if nested && let Some((child, parent)) = line.split_once(" = ") {
            parents.insert(child.to_uppercase(), parent.to_uppercase());
        }
    }
    items
        .into_iter()
        .map(|(name, path, id)| {
            let mut chain = vec![];
            let mut at = parents.get(&id);
            while let Some(f) = at.and_then(|p| folders.get(p)) {
                chain.insert(0, f.clone());
                // Un file malformato potrebbe contenere un ciclo.
                at = if chain.len() > folders.len() { None } else { parents.get(at.unwrap()) };
            }
            let dir = path.rsplit_once('/').map_or("", |x| x.0).to_string();
            Project { name, dir, folders: chain, file: path }
        })
        .collect()
}

pub fn parse_slnx(text: &str) -> Vec<Project> {
    let Ok(doc) = roxmltree::Document::parse(text) else { return vec![] };
    doc.descendants()
        .filter(|n| n.has_tag_name("Project"))
        .filter_map(|n| {
            let path = n.attribute("Path")?.replace('\\', "/");
            let (dir, file) = path.rsplit_once('/').unwrap_or(("", &path));
            let folder = n.parent().and_then(|p| p.attribute("Name")).unwrap_or("");
            Some(Project {
                name: file.rsplit_once('.').map_or(file, |x| x.0).to_string(),
                dir: dir.to_string(),
                folders: folder.split('/').filter(|f| !f.is_empty()).map(String::from).collect(),
                file: path.clone(),
            })
        })
        .collect()
}

pub fn is_solution(path: &Path) -> bool {
    path.extension().is_some_and(|x| x.eq_ignore_ascii_case("sln") || x.eq_ignore_ascii_case("slnx"))
}

/// Prima soluzione della cartella in ordine alfabetico, senza distinguere maiuscole e minuscole (REQ-18).
pub fn find(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_solution(p) && p.is_file())
        .min_by_key(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            (name.to_lowercase(), name)
        })
}

/// Soluzione indicata da `path`: il file stesso o la prima nella cartella.
pub fn load(path: &Path) -> Option<Solution> {
    let path = if is_solution(path) && !path.is_dir() { path.to_path_buf() } else { find(path)? };
    let text = std::fs::read_to_string(&path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    let projects = if path.extension()?.eq_ignore_ascii_case("slnx") { parse_slnx(text) } else { parse_sln(text) };
    Some(Solution { name: path.file_stem()?.to_string_lossy().into_owned(), projects })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-18: con più soluzioni nella cartella si apre la prima in ordine alfabetico.
    #[test]
    fn sceglie_la_prima_soluzione_in_ordine_alfabetico() {
        let dir = std::env::temp_dir().join(format!("fantino-soluzioni-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a.sln")).unwrap();
        for f in ["Zeta.sln", "beta.slnx", "Alfa.txt", "Gamma.sln"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        assert_eq!(find(&dir), Some(dir.join("beta.slnx")));
        assert_eq!(crate::recent::Recent::new(dir.join("a.sln")).root, dir.join("a.sln"));
        assert_eq!(load(&dir).map(|s| s.name), Some("beta".into()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn legge_il_formato_slnx() {
        let t = r#"<Solution><Folder Name="/src/Moduli/"><Project Path="src/A.B/A.B.csproj" /></Folder><Project Path="C.csproj" /></Solution>"#;
        let p = parse_slnx(t);
        assert_eq!((p[0].name.as_str(), p[0].dir.as_str(), p[0].folders.len()), ("A.B", "src/A.B", 2));
        assert_eq!((p[1].name.as_str(), p[1].dir.as_str(), p[1].folders.len()), ("C", "", 0));
        // REQ-176: il percorso del file di progetto serve a «Copia percorso».
        assert_eq!((p[0].file.as_str(), p[1].file.as_str()), ("src/A.B/A.B.csproj", "C.csproj"));
    }

    #[test]
    fn legge_progetti_e_cartelle_di_soluzione() {
        let t = r#"
Project("{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}") = "App", "src\App\App.csproj", "{1}"
EndProject
Project("{2150E333-8FDC-42A3-9474-1A3956D46DE8}") = "tests", "tests", "{2}"
EndProject
Project("{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}") = "App.Tests", "tests\App.Tests\App.Tests.csproj", "{3}"
EndProject
Global
	GlobalSection(NestedProjects) = preSolution
		{3} = {2}
	EndGlobalSection
EndGlobal
"#;
        let atteso = |name: &str, dir: &str, folders: &[&str]| Project {
            name: name.into(),
            dir: dir.into(),
            folders: folders.iter().map(|f| f.to_string()).collect(),
            file: format!("{dir}/{name}.csproj"),
        };
        assert_eq!(parse_sln(t), [atteso("App", "src/App", &[]), atteso("App.Tests", "tests/App.Tests", &["tests"])]);
    }
}
