//! Progetti aperti di recente, dal più nuovo.
use crate::solution::is_solution;
use serde::Serialize;
use std::{cmp::Reverse, fs, path::{Path, PathBuf}};

const MAX: usize = 15;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recent {
    pub name: String,
    /// File della soluzione, o cartella se non ce n'è una.
    pub path: PathBuf,
    /// Cartella di lavoro.
    pub root: PathBuf,
}

impl Recent {
    pub fn new(path: PathBuf) -> Self {
        let sln = is_solution(&path) && !path.is_dir();
        let root = if sln { path.parent().unwrap_or(&path).to_path_buf() } else { path.clone() };
        let name = if sln { path.file_stem() } else { path.file_name() };
        Recent { name: name.map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()), root, path }
    }
}

/// Legge l'elenco salvato; la prima volta parte dai progetti recenti di Rider.
pub fn load(file: &Path, jetbrains: Option<&Path>) -> Vec<Recent> {
    let paths: Vec<PathBuf> = match fs::read_to_string(file) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_default(),
        Err(_) => jetbrains.map(from_rider).unwrap_or_default(),
    };
    paths.into_iter().map(Recent::new).take(MAX).collect()
}

/// Mette `path` in cima e salva.
pub fn touch(file: &Path, list: &mut Vec<Recent>, path: PathBuf) -> std::io::Result<()> {
    list.retain(|r| r.path != path);
    list.insert(0, Recent::new(path));
    list.truncate(MAX);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let paths: Vec<&PathBuf> = list.iter().map(|r| &r.path).collect();
    fs::write(file, serde_json::to_string_pretty(&paths)?)
}

fn from_rider(jetbrains: &Path) -> Vec<PathBuf> {
    let Ok(dirs) = fs::read_dir(jetbrains) else { return vec![] };
    dirs.flatten()
        .filter(|d| d.file_name().to_string_lossy().starts_with("Rider"))
        .map(|d| d.path().join("options/recentSolutions.xml"))
        .filter(|f| f.is_file())
        .max()
        .and_then(|f| fs::read_to_string(f).ok())
        .map(|t| parse_rider(&t, &std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()))
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.exists())
        .collect()
}

fn parse_rider(text: &str, home: &str) -> Vec<PathBuf> {
    let Ok(doc) = roxmltree::Document::parse(text) else { return vec![] };
    let mut found: Vec<(u64, PathBuf)> = doc
        .descendants()
        .filter(|n| n.has_tag_name("entry"))
        .filter_map(|n| {
            let path = n.attribute("key")?.replace("$USER_HOME$", home).replace('/', std::path::MAIN_SEPARATOR_STR);
            let time = n.descendants().find(|o| o.attribute("name") == Some("activationTimestamp"));
            Some((time.and_then(|o| o.attribute("value")?.parse().ok()).unwrap_or(0), path.into()))
        })
        .collect();
    found.sort_by_key(|(t, _)| Reverse(*t));
    found.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_from_rider_in_order_of_use() {
        let t = r#"<application><component><option name="additionalInfo"><map>
            <entry key="$USER_HOME$/A/A.sln"><value><X><option name="activationTimestamp" value="10"/></X></value></entry>
            <entry key="D:/B"><value><X><option name="activationTimestamp" value="20"/></X></value></entry>
            </map></option></component></application>"#;
        let expected = ["D:/B", "/u/A/A.sln"].map(|p| PathBuf::from(p.replace('/', std::path::MAIN_SEPARATOR_STR)));
        assert_eq!(parse_rider(t, "/u"), expected);
    }

    #[test]
    fn moves_to_top_without_duplicates() {
        let dir = std::env::temp_dir().join(format!("fantino-recenti-{}", std::process::id()));
        let file = dir.join("progetti.json");
        let mut l = load(&file, None);
        for p in ["/x/a", "/x/b/B.slnx", "/x/a"] {
            touch(&file, &mut l, p.into()).unwrap();
        }
        let l = load(&file, None);
        assert_eq!(l.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["a", "B"]);
        assert_eq!(l[1].root, PathBuf::from("/x/b"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
