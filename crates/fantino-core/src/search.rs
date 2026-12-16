//! Ricerca nel testo di tutta la repo, con il motore di ripgrep.
use crate::files::{relative, resolve, skipped};
use grep_matcher::Matcher;
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, SearcherBuilder, sinks::Lossy};
use ignore::{
    WalkBuilder, WalkState,
    overrides::{Override, OverrideBuilder},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

const MAX_TEXT: usize = 300;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub text: String,
    pub case_sensitive: bool,
    pub word: bool,
    pub regex: bool,
    /// Filtro sui file, per esempio `*.cs`. Vuoto = tutti.
    pub mask: String,
    pub limit: usize,
    /// Cartella in cui cercare, relativa alla root con `/`; vuota = tutta la root (REQ-143).
    pub scope: String,
    /// Comprende anche i file fuori indice (REQ-144).
    pub all: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub path: String,
    pub line: u64,
    /// Ultima riga del risultato, diversa da `line` se il testo cercato sta su più righe.
    pub end_line: u64,
    /// Prima riga del risultato, senza spazi ai lati.
    pub text: String,
}

/// Pattern da cercare e se può occupare più righe. Un a capo nel testo trova sia CRLF sia LF.
fn pattern(q: &Query) -> (String, bool) {
    let text = q.text.replace("\r\n", "\n");
    let multi_line = text.contains('\n') || (q.regex && text.contains("\\n"));
    let text = if q.regex { text } else { regex_syntax::escape(&text) };
    (text.replace('\n', "\\r?\\n"), multi_line)
}

/// Il filtro sui tipi di file si applica a mano, così non fa rientrare i file ignorati da Git.
fn mask(root: &Path, mask: &str) -> Result<Option<Override>, String> {
    if mask.trim().is_empty() {
        return Ok(None);
    }
    let mut o = OverrideBuilder::new(root);
    for m in mask.split([',', ';']).map(str::trim).filter(|m| !m.is_empty()) {
        o.add(m).map_err(|e| e.to_string())?;
    }
    o.build().map(Some).map_err(|e| e.to_string())
}

fn masked(mask: &Option<Override>, path: &Path) -> bool {
    mask.as_ref().is_some_and(|m| {
        let r = m.matched(path, false);
        !(r.is_whitelist() || (r.is_none() && m.num_whitelists() == 0))
    })
}

/// Vero se `rel` sta nell'ambito o, per una cartella, porta all'ambito.
fn within(rel: &str, scope: &str, dir: bool) -> bool {
    let inside = |outer: &str, inner: &str| inner.len() > outer.len() && inner.starts_with(outer) && inner.as_bytes()[outer.len()] == b'/';
    scope.is_empty() || rel.is_empty() || rel == scope || inside(scope, rel) || (dir && inside(rel, scope))
}

/// Si cammina sempre dalla root, così valgono le regole dell'indice e i collegamenti simbolici e le
/// junction non portano mai fuori: non si seguono.
fn walk(root: &Path, q: &Query) -> WalkBuilder {
    let scope = q.scope.trim_matches('/').to_string();
    let base = root.to_path_buf();
    let all = q.all;
    let mut b = WalkBuilder::new(root);
    b.follow_links(false);
    if all {
        b.standard_filters(false);
    }
    b.filter_entry(move |e| {
        let dir = e.file_type().is_some_and(|t| t.is_dir());
        (all || !dir || !skipped(e.file_name())) && within(&relative(&base, e.path()), &scope, dir)
    });
    b
}

/// Anche durante la lettura di un file grande si può interrompere la ricerca.
struct Input<'a>(std::fs::File, &'a dyn Fn() -> bool);

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.1() {
            return Err(io::Error::other("ricerca interrotta"));
        }
        self.0.read(buf)
    }
}

/// Chiama `on_hits` per ogni file con risultati, da più thread. Si ferma al limite
/// o quando `cancelled` diventa vero.
pub fn run(
    root: &Path,
    q: &Query,
    cancelled: impl Fn() -> bool + Sync,
    on_hits: impl Fn(Vec<Hit>) + Sync,
) -> Result<usize, String> {
    resolve(root, &q.scope).map_err(|e| e.to_string())?;
    let (pattern, multi_line) = pattern(q);
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(!q.case_sensitive)
        .word(q.word)
        .multi_line(true)
        .line_terminator((!multi_line).then_some(b'\n'))
        .build(&pattern)
        .map_err(|e| e.to_string())?;
    if matcher.is_match(b"").unwrap_or(false) {
        return Err("la ricerca corrisponde a qualsiasi riga".into());
    }
    let mask = mask(root, &q.mask)?;
    let count = AtomicUsize::new(0);
    walk(root, q).build_parallel().run(|| {
        let mut bytes = Vec::new();
        let mut searcher = SearcherBuilder::new()
            .line_number(true)
            .multi_line(multi_line)
            .binary_detection(BinaryDetection::quit(0))
            .build();
        let (matcher, count, cancelled, on_hits, mask) = (&matcher, &count, &cancelled, &on_hits, &mask);
        Box::new(move |entry| {
            if cancelled() || count.load(Ordering::Relaxed) >= q.limit {
                return WalkState::Quit;
            }
            let Ok(entry) = entry else { return WalkState::Continue };
            // Un collegamento non è un file: non lo si segue.
            if !entry.file_type().is_some_and(|t| t.is_file()) || masked(mask, entry.path()) {
                return WalkState::Continue;
            }
            let path = relative(root, entry.path());
            let mut hits = vec![];
            let Ok(file) = std::fs::File::open(entry.path()) else { return WalkState::Continue };
            let stop = || cancelled() || count.load(Ordering::Relaxed) >= q.limit;
            let mut input = Input(file, &stop);
            let sink = Lossy(|line, text: &str| {
                if cancelled() || count.fetch_add(1, Ordering::Relaxed) >= q.limit {
                    return Ok(false);
                }
                let end_line = line + text.lines().count().saturating_sub(1) as u64;
                let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                let text = first.chars().take(MAX_TEXT).collect();
                hits.push(Hit { path: path.clone(), line, end_line, text });
                Ok(true)
            });
            // Per i file normali valgono le stesse codifiche e lo stesso controllo dei binari dell'editor.
            // I file grandi restano in lettura progressiva, senza una copia intera per ciascun thread.
            const MAX: u64 = crate::document::LARGE;
            if input.0.metadata().is_ok_and(|m| m.len() <= MAX) {
                bytes.clear();
                if (&mut input).take(MAX + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX {
                    return WalkState::Continue;
                }
                if !bytes.contains(&0) && std::str::from_utf8(&bytes).is_ok() {
                    let _ = searcher.search_slice(matcher, &bytes, sink);
                } else if let Some(text) = crate::files::decoded(&bytes) {
                    let _ = searcher.search_slice(matcher, text.as_bytes(), sink);
                }
            } else {
                let _ = searcher.search_reader(matcher, input, sink);
            }
            if !hits.is_empty() && !cancelled() {
                on_hits(hits);
            }
            WalkState::Continue
        })
    });
    Ok(count.load(Ordering::Relaxed).min(q.limit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn trova_un_blocco_su_piu_righe_con_crlf_e_lf() {
        let dir = std::env::temp_dir().join(format!("fantino-blocco-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("crlf.cs"), "switch (x)\r\n{\r\n  a = \"*\";\r\n  break;\r\n}\r\n").unwrap();
        std::fs::write(dir.join("lf.cs"), "{\n  a = \"*\";\n  break;\n}\n").unwrap();
        std::fs::write(dir.join("altro.cs"), "  a = \"*\";\n  return;\n").unwrap();
        let v = Mutex::new(vec![]);
        let q = Query { text: "a = \"*\";\n  break;\n}".into(), limit: 100, ..Default::default() };
        run(&dir, &q, || false, |h| v.lock().unwrap().extend(h)).unwrap();
        let mut v = v.into_inner().unwrap();
        v.sort_by(|a, b| a.path.cmp(&b.path));
        let trovati: Vec<_> = v.iter().map(|h| (h.path.as_str(), h.line, h.end_line, h.text.as_str())).collect();
        assert_eq!(trovati, [("crlf.cs", 3, 5, "a = \"*\";"), ("lf.cs", 2, 4, "a = \"*\";")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn filtra_per_tipo_e_rispetta_il_limite() {
        let dir = std::env::temp_dir().join(format!("fantino-search-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.cs"), "class Uno {}\nclass Due {}\n").unwrap();
        std::fs::write(dir.join("b.txt"), "class Tre\n").unwrap();
        let cerca = |q: Query| {
            let v = Mutex::new(vec![]);
            run(&dir, &q, || false, |h| v.lock().unwrap().extend(h)).unwrap();
            v.into_inner().unwrap()
        };
        let base = Query { text: "CLASS".into(), limit: 100, ..Default::default() };
        assert_eq!(cerca(base.clone()).len(), 3);
        assert_eq!(cerca(Query { mask: "*.cs".into(), ..base.clone() }).len(), 2);
        assert_eq!(cerca(Query { limit: 1, ..base.clone() }).len(), 1);
        assert_eq!(cerca(Query { case_sensitive: true, ..base }).len(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn project(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fantino-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, text: &str) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn found(dir: &Path, q: Query) -> Vec<String> {
        let v = Mutex::new(vec![]);
        run(dir, &Query { limit: 100, ..q }, || false, |h| v.lock().unwrap().extend(h.into_iter().map(|h| h.path))).unwrap();
        let mut v = v.into_inner().unwrap();
        v.sort();
        v
    }

    #[test]
    fn cerca_in_windows_1252_e_utf16_ed_esclude_binari_con_zero_tardivo() {
        let dir = project("codifiche-ricerca");
        std::fs::write(dir.join("uno.txt"), b"citt\xe0").unwrap();
        let wide: Vec<_> = "\u{feff}città".encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(dir.join("due.txt"), wide).unwrap();
        write(&dir, "tre.bin", &format!("città\n{}\0", "x".repeat(200_000)));
        assert_eq!(found(&dir, Query { text: "città".into(), ..Default::default() }), ["due.txt", "uno.txt"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// REQ-144: senza la casella restano fuori nascosti, ignorati da Git, bin, obj e i binari; con la casella entrano.
    #[test]
    fn esclude_o_comprende_i_file_fuori_indice() {
        let dir = project("fuori-indice");
        std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap();
        write(&dir, ".gitignore", "Generato.cs\nlog/\n");
        for f in ["src/App.cs", "src/Generato.cs", "bin/Debug/App.xml", "obj/App.g.cs", ".github/ci.yml", "log/oggi.txt", "node_modules/x/a.js"] {
            write(&dir, f, "cerca qui\n");
        }
        std::fs::write(dir.join("src/dati.bin"), b"cerca qui\0\x01").unwrap();
        let q = Query { text: "cerca".into(), ..Default::default() };
        assert_eq!(found(&dir, q.clone()), ["src/App.cs"]);
        // Il filtro sui tipi non fa rientrare un file ignorato da Git.
        assert_eq!(found(&dir, Query { mask: "*.cs".into(), ..q.clone() }), ["src/App.cs"]);
        let all = found(&dir, Query { all: true, ..q.clone() });
        for f in ["src/App.cs", "src/Generato.cs", "bin/Debug/App.xml", "obj/App.g.cs", ".github/ci.yml", "log/oggi.txt", "node_modules/x/a.js"] {
            assert!(all.contains(&f.to_string()), "{f} manca in {all:?}");
        }
        // REQ-152: i binari restano fuori anche così.
        assert!(!all.iter().any(|f| f.ends_with(".bin")));
        assert_eq!(found(&dir, Query { all: true, mask: "*.cs".into(), ..q }), ["obj/App.g.cs", "src/App.cs", "src/Generato.cs"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// REQ-143: ambito Progetto o Cartella, sempre dentro la root.
    #[test]
    fn cerca_solo_nella_cartella_scelta() {
        let dir = project("ambito");
        for f in ["App/Pagine/Ordini.razor", "App/App.cs", "App.Test/Prova.cs", "Leggimi.md"] {
            write(&dir, f, "ordine\n");
        }
        let q = Query { text: "ordine".into(), ..Default::default() };
        assert_eq!(found(&dir, q.clone()).len(), 4);
        assert_eq!(found(&dir, Query { scope: "App".into(), ..q.clone() }), ["App/App.cs", "App/Pagine/Ordini.razor"]);
        assert_eq!(found(&dir, Query { scope: "App/Pagine".into(), ..q.clone() }), ["App/Pagine/Ordini.razor"]);
        assert_eq!(found(&dir, Query { scope: "App/Pagine".into(), all: true, ..q.clone() }), ["App/Pagine/Ordini.razor"]);
        assert!(run(&dir, &Query { scope: "../altro".into(), limit: 10, ..q }, || false, |_| {}).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// La ricerca non esce dalla cartella del progetto attraverso collegamenti simbolici o junction.
    #[test]
    fn non_segue_i_collegamenti_fuori_dal_progetto() {
        let base = project("collegamenti");
        let (dir, outside) = (base.join("progetto"), base.join("fuori"));
        write(&dir, "A.cs", "segreto no\n");
        write(&outside, "B.cs", "segreto si\n");
        let link = dir.join("collegamento");
        #[cfg(windows)]
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&outside).output().unwrap().status.success();
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&outside, &link).is_ok();
        assert!(made && link.join("B.cs").exists());
        let q = Query { text: "segreto".into(), ..Default::default() };
        assert_eq!(found(&dir, q.clone()), ["A.cs"]);
        assert_eq!(found(&dir, Query { all: true, ..q.clone() }), ["A.cs"]);
        assert!(found(&dir, Query { all: true, scope: "collegamento".into(), ..q }).is_empty());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
