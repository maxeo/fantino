//! Dove sta la repository e in che stato è: branch, commit da inviare e da ricevere (REQ-233), versioni preparate
//! da altri programmi (REQ-215), operazioni lasciate a metà da altri programmi (REQ-198).
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// Cartella di lavoro della repository e cartella `.git` reale.
pub struct Place {
    pub top: PathBuf,
    pub git_dir: PathBuf,
}

/// Cerca `.git` sopra `root`; nei worktree `.git` è un file che indica la cartella reale.
pub fn locate(root: &Path) -> Option<Place> {
    for top in root.ancestors() {
        let dot = top.join(".git");
        if dot.is_dir() {
            return Some(Place { top: top.to_path_buf(), git_dir: dot });
        }
        if dot.is_file() {
            let text = std::fs::read_to_string(&dot).ok()?;
            let dir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
            return Some(Place { top: top.to_path_buf(), git_dir: top.join(dir) });
        }
    }
    None
}

impl Place {
    /// Nei worktree i riferimenti dei branch e gli hook sono condivisi.
    pub fn common_dir(&self) -> PathBuf {
        std::fs::read_to_string(self.git_dir.join("commondir"))
            .map(|s| self.git_dir.join(s.trim_end())).unwrap_or_else(|_| self.git_dir.clone())
    }

    /// Percorso di `root` dentro la repository, con `/` e la barra finale; vuoto alla radice.
    pub fn prefix(&self, root: &Path) -> String {
        let rel = crate::files::relative(&self.top, root);
        if rel.is_empty() { rel } else { format!("{rel}/") }
    }
}

/// Operazione iniziata da un altro programma e non finita, con il nome usato nei messaggi.
pub fn operation(git_dir: &Path) -> Option<&'static str> {
    const MARKS: [(&str, &str); 6] = [
        ("MERGE_HEAD", "merge"),
        ("rebase-merge", "rebase"),
        ("rebase-apply", "rebase"),
        ("CHERRY_PICK_HEAD", "cherry-pick"),
        ("REVERT_HEAD", "revert"),
        ("BISECT_LOG", "bisect"),
    ];
    MARKS.iter().find(|(f, _)| git_dir.join(f).exists()).map(|(_, n)| *n)
}

/// Testo della barra e dei suggerimenti di REQ-198.
pub fn operation_text(name: &str) -> String {
    format!("Nel repository è in corso un {name} iniziato da un altro programma: completalo o annullalo con quel programma")
}

/// Branch e commit da inviare e da ricevere, da `git status --porcelain=v2 --branch -z`.
#[derive(Debug, Default, PartialEq)]
pub struct Head {
    /// Vuoto con HEAD staccato.
    pub branch: String,
    pub detached: bool,
    /// Codice breve del commit corrente (REQ-250); vuoto se non c'è ancora un commit.
    pub commit: String,
    /// Branch remoto collegato, per esempio `origin/main`; assente anche se non esiste più.
    pub upstream: Option<String>,
    /// Il branch remoto collegato è configurato ma non esiste più, per esempio eliminato sul remoto.
    pub gone: bool,
    pub ahead: u32,
    pub behind: u32,
    /// File con una versione preparata diversa sia dall'ultimo commit sia dal disco, percorsi dalla radice.
    pub prepared: HashSet<String>,
    /// File in conflitto, percorsi dalla radice: `git diff HEAD` li mostra come modificati.
    pub conflicts: HashSet<String>,
}

pub fn parse_status(bytes: &[u8]) -> Head {
    let mut h = Head::default();
    let mut upstream = None;
    let mut fields = bytes.split(|b| *b == 0).map(String::from_utf8_lossy);
    while let Some(f) = fields.next() {
        if let Some(b) = f.strip_prefix("# branch.head ") {
            h.detached = b == "(detached)";
            h.branch = if h.detached { String::new() } else { b.to_string() };
        } else if let Some(c) = f.strip_prefix("# branch.oid ").filter(|c| *c != "(initial)") {
            h.commit = c.chars().take(7).collect();
        } else if let Some(u) = f.strip_prefix("# branch.upstream ") {
            upstream = Some(u.to_string());
        } else if let Some(ab) = f.strip_prefix("# branch.ab ") {
            // Compare solo se il branch remoto collegato esiste ancora.
            let mut n = ab.split(' ').map(|x| x.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            (h.ahead, h.behind) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
            h.upstream = upstream.clone();
        } else if f.starts_with("1 ") || f.starts_with("2 ") {
            // `1 XY sub mH mI mW hH hI path`; con `2` c'è anche il punteggio e il vecchio nome nel campo dopo.
            let rename = f.starts_with('2');
            let mut parts = f.splitn(if rename { 10 } else { 9 }, ' ');
            let xy = parts.nth(1).unwrap_or("..").as_bytes();
            // Rinominato senza altri cambiamenti: il contenuto preparato è quello dell'ultimo commit (REQ-281).
            let moved = parts.nth(4).zip(parts.next()).is_some_and(|(head, index)| rename && head == index);
            let path = parts.last().unwrap_or("").to_string();
            if rename {
                fields.next();
            }
            if xy.len() == 2 && xy[0] != b'.' && xy[1] != b'.' && !moved {
                h.prepared.insert(path);
            }
        } else if f.starts_with("u ") {
            // `u XY sub m1 m2 m3 mW h1 h2 h3 path`
            h.conflicts.insert(f.splitn(11, ' ').last().unwrap_or("").to_string());
        }
    }
    h.gone = upstream.is_some() && h.upstream.is_none();
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legge_branch_numeri_e_versioni_preparate() {
        let out = b"# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -3\0\
1 MM N... 100644 100644 100644 a b src/pronto e diverso.cs\0\
1 M. N... 100644 100644 100644 a b src/solo stage.cs\0\
1 .M N... 100644 100644 100644 a b src/solo disco.cs\0\
2 RM N... 100644 100644 100644 a b R100 nuovo.cs\0vecchio.cs\0\
2 RM N... 100644 100644 100644 a a R100 solo rinominato.cs\0prima.cs\0\
1 AD N... 000000 100644 000000 0 b tolto.cs\0\
u UU N... 100644 100644 100644 100644 a b c in conflitto.cs\0";
        let h = parse_status(out);
        assert_eq!((h.branch.as_str(), h.detached, h.upstream.as_deref(), h.ahead, h.behind), ("main", false, Some("origin/main"), 2, 3));
        let mut p: Vec<_> = h.prepared.into_iter().collect();
        p.sort();
        assert_eq!(p, ["nuovo.cs", "src/pronto e diverso.cs", "tolto.cs"]);
        assert!(h.conflicts.contains("in conflitto.cs") && h.conflicts.len() == 1);
        // Branch remoto collegato che non esiste più: niente numeri.
        let h = parse_status(b"# branch.oid abc\0# branch.head lavoro\0# branch.upstream origin/lavoro\0");
        assert_eq!((h.upstream, h.ahead, h.gone), (None, 0, true));
        let h = parse_status(b"# branch.oid abc\0# branch.head (detached)\0");
        assert!(h.detached && h.branch.is_empty());
    }
}
