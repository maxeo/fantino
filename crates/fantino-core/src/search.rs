//! Ricerca nel testo di tutta la repo, con il motore di ripgrep.
use crate::files::{relative, walker};
use grep_matcher::Matcher;
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, SearcherBuilder, sinks::Lossy};
use ignore::{WalkState, overrides::OverrideBuilder};
use serde::{Deserialize, Serialize};
use std::{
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

/// Chiama `on_hits` per ogni file con risultati, da più thread. Si ferma al limite
/// o quando `cancelled` diventa vero.
pub fn run(
    root: &Path,
    q: &Query,
    cancelled: impl Fn() -> bool + Sync,
    on_hits: impl Fn(Vec<Hit>) + Sync,
) -> Result<usize, String> {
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
    let mut walk = walker(root);
    if !q.mask.trim().is_empty() {
        let mut o = OverrideBuilder::new(root);
        for m in q.mask.split([',', ';']).map(str::trim).filter(|m| !m.is_empty()) {
            o.add(m).map_err(|e| e.to_string())?;
        }
        walk.overrides(o.build().map_err(|e| e.to_string())?);
    }
    let count = AtomicUsize::new(0);
    walk.build_parallel().run(|| {
        let mut searcher = SearcherBuilder::new()
            .line_number(true)
            .multi_line(multi_line)
            .binary_detection(BinaryDetection::quit(0))
            .build();
        let (matcher, count, cancelled, on_hits) = (&matcher, &count, &cancelled, &on_hits);
        Box::new(move |entry| {
            if cancelled() || count.load(Ordering::Relaxed) >= q.limit {
                return WalkState::Quit;
            }
            let Ok(entry) = entry else { return WalkState::Continue };
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                return WalkState::Continue;
            }
            let path = relative(root, entry.path());
            let mut hits = vec![];
            let _ = searcher.search_path(matcher, entry.path(), Lossy(|line, text| {
                if count.fetch_add(1, Ordering::Relaxed) >= q.limit {
                    return Ok(false);
                }
                let end_line = line + text.lines().count().saturating_sub(1) as u64;
                let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
                let text = first.chars().take(MAX_TEXT).collect();
                hits.push(Hit { path: path.clone(), line, end_line, text });
                Ok(true)
            }));
            if !hits.is_empty() {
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
}
