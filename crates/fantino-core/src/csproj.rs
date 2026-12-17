//! File di progetto che elencano i propri file (formato precedente allo stile SDK): si aggiornano con i file creati,
//! rinominati, spostati ed eliminati, cambiando solo quelle righe (REQ-292). Quelli in stile SDK non cambiano; si
//! segnala solo se citano per nome un file che non c'è più (REQ-294).
use crate::{
    document::{self, Saved},
    entries::{Move, moved_path, name_of, parent_of},
};
use roxmltree::{Document, Node};
use serde::Serialize;
use std::{collections::BTreeSet, fs, ops::Range, path::Path};

/// File di progetto non aggiornato (REQ-293).
#[derive(Debug, PartialEq, Serialize)]
pub struct Warning {
    pub project: String,
    pub reason: String,
    pub file: String,
}

/// Riga di un file di progetto che cita un percorso che non esiste più.
#[derive(Debug, PartialEq, Serialize)]
pub struct Cite {
    pub project: String,
    /// File di progetto relativo alla root.
    pub file: String,
    pub path: String,
    pub line: usize,
}

type Report = (Vec<Warning>, Vec<Cite>);

/// Elemento tolto da dov'era, con il nuovo posto se resta nello stesso progetto.
struct Gone {
    path: String,
    to: Option<String>,
}

const NAMES: [&str; 4] = ["Include", "Update", "Remove", "Exclude"];

/// File di progetto della cartella più vicina sopra `rel`.
fn owner(root: &Path, rel: &str) -> Option<String> {
    let mut dir = parent_of(rel);
    loop {
        let names = fs::read_dir(root.join(dir)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
        let found = names.filter(|n| [".csproj", ".vbproj"].iter().any(|x| n.to_lowercase().ends_with(x))).min();
        if let Some(f) = found {
            return Some(if dir.is_empty() { f } else { format!("{dir}/{f}") });
        }
        if dir.is_empty() {
            return None;
        }
        dir = parent_of(dir);
    }
}

pub fn added(root: &Path, rel: &str, locked: &[String]) -> Report {
    let mut out = Report::default();
    if let Some(p) = owner(root, rel) {
        update(root, &p, &[], &[rel.to_string()], locked, &mut out);
    }
    out
}

pub fn removed(root: &Path, paths: &[String], locked: &[String]) -> Report {
    let gone: Vec<Gone> = paths.iter().map(|p| Gone { path: p.clone(), to: None }).collect();
    let mut out = Report::default();
    for p in paths.iter().filter_map(|p| owner(root, p)).collect::<BTreeSet<_>>() {
        update(root, &p, &gone, &[], locked, &mut out);
    }
    out
}

pub fn moved(root: &Path, moves: &[Move], locked: &[String]) -> Report {
    let mut out = Report::default();
    let owners: Vec<_> = moves.iter().map(|m| (owner(root, &m.from), owner(root, &m.to))).collect();
    for p in owners.iter().flat_map(|(a, b)| [a, b]).flatten().collect::<BTreeSet<_>>() {
        let mut gone = vec![];
        let mut new = vec![];
        for (m, (a, b)) in moves.iter().zip(&owners) {
            if a.as_ref() == Some(p) {
                gone.push(Gone { path: m.from.clone(), to: (b == a).then(|| m.to.clone()) });
            } else if b.as_ref() == Some(p) {
                new.extend(files_of(root, &m.to));
            }
        }
        update(root, p, &gone, &new, locked, &mut out);
    }
    out
}

/// File da aggiungere a un altro progetto: quelli della cartella, tranne i prodotti della compilazione e i progetti
/// annidati, che hanno il loro file.
fn files_of(root: &Path, rel: &str) -> Vec<String> {
    if !root.join(rel).is_dir() {
        return vec![rel.into()];
    }
    let mut out: Vec<String> = crate::files::walker(&root.join(rel)).build().flatten().filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .map(|e| crate::files::relative(root, e.path())).collect();
    let nested: Vec<String> = out.iter().filter(|f| f.to_lowercase().ends_with("proj")).map(|f| format!("{}/", parent_of(f))).collect();
    out.retain(|f| !nested.iter().any(|n| f.starts_with(n.as_str())));
    out.sort();
    out
}

fn update(root: &Path, project: &str, gone: &[Gone], new: &[String], locked: &[String], out: &mut Report) {
    if crate::entries::checked(root, project).is_err() {
        return warn(out, project, "percorso non sicuro", gone, new);
    }
    let Ok(doc) = document::read(root, project, false) else { return warn(out, project, "il contenuto non si può leggere", gone, new) };
    let text = doc.text.replace("\r\n", "\n");
    let Ok(xml) = Document::parse(&text) else { return warn(out, project, "il contenuto non si può leggere", gone, new) };
    if sdk(&xml) {
        out.1.extend(cites(&xml, project, gone));
        return;
    }
    if xml.root_element().tag_name().name() != "Project" {
        return warn(out, project, "formato non riconosciuto", gone, new);
    }
    let edits = edits(root, &xml, &text, project, gone, new);
    if edits.is_empty() {
        return;
    }
    if locked.iter().any(|l| l.eq_ignore_ascii_case(project)) {
        return warn(out, project, "ha testo non salvato nella sua scheda", gone, new);
    }
    if doc.readonly {
        return warn(out, project, "è in sola lettura", gone, new);
    }
    let updated = apply(&text, edits);
    if Document::parse(&updated).is_err() {
        return warn(out, project, "XML non valido dopo la modifica", gone, new);
    }
    let reason = match document::save(root, project, &updated, Some(&doc.version), &doc.format) {
        Ok(Saved::Saved { .. }) => return,
        Ok(Saved::Changed { .. }) => "è cambiato su disco".into(),
        Ok(Saved::Deleted) => "non esiste più".into(),
        Err(e) => e,
    };
    warn(out, project, &reason, gone, new);
}

fn warn(out: &mut Report, project: &str, reason: &str, gone: &[Gone], new: &[String]) {
    let file = new.first().or_else(|| gone.iter().find_map(|g| g.to.as_ref())).or_else(|| gone.first().map(|g| &g.path));
    out.0.push(Warning { project: name_of(project).into(), reason: reason.into(), file: file.map(|f| name_of(f).to_string()).unwrap_or_default() });
}

fn sdk(xml: &Document) -> bool {
    let root = xml.root_element();
    root.has_attribute("Sdk") || root.children().any(|n| n.tag_name().name() == "Sdk" || (n.tag_name().name() == "Import" && n.has_attribute("Sdk")))
}

/// Percorso scritto nel progetto come percorso dalla root, con `/` e senza le sequenze `%XX` di MSBuild.
fn plain(dir: &str, value: &str) -> String {
    let v = value.trim().replace('\\', "/");
    let mut bytes = vec![];
    let mut rest = v.as_bytes();
    while let Some((c, next)) = rest.split_first() {
        let code = (*c == b'%').then(|| next.get(..2)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        bytes.push(code.unwrap_or(*c));
        rest = if code.is_some() { &next[2..] } else { next };
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    let v = String::from_utf8_lossy(&bytes).into_owned();
    for p in v.split('/') {
        match p {
            "" | "." => {}
            ".." if parts.is_empty() || parts.last() == Some(&"..") => parts.push(".."),
            ".." => _ = parts.pop(),
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Il contrario di `plain`, pronto per l'XML.
fn written(dir: &str, rel: &str) -> String {
    let rel = if dir.is_empty() { rel } else { rel.strip_prefix(dir).map_or(rel, |r| r.trim_start_matches('/')) };
    rel.chars().fold(String::new(), |mut out, c| {
        match c {
            '/' => out.push('\\'),
            '%' => out.push_str("%25"),
            '$' => out.push_str("%24"),
            '@' => out.push_str("%40"),
            '\'' => out.push_str("%27"),
            ';' => out.push_str("%3B"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            c => out.push(c),
        }
        out
    })
}

/// Cosa succede a un percorso: `None` non lo riguarda, `Some(None)` non è più del progetto, `Some(Some(_))` è il nuovo.
fn fate(path: &str, gone: &[Gone]) -> Option<Option<String>> {
    gone.iter().find_map(|g| {
        // I file di progetto possono scrivere maiuscole diverse dal disco.
        let start = path.get(..g.path.len()).filter(|s| s.to_lowercase() == g.path.to_lowercase())?;
        let m = Move { from: start.into(), to: g.to.clone().unwrap_or_default() };
        moved_path(path, &m).map(|p| g.to.as_ref().map(|_| p))
    })
}

fn items<'a, 'i>(xml: &'a Document<'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    xml.descendants().filter(|n| n.is_element() && n.parent().is_some_and(|p| p.tag_name().name() == "ItemGroup"))
}

fn cites(xml: &Document, project: &str, gone: &[Gone]) -> Vec<Cite> {
    let dir = parent_of(project);
    let mut out: Vec<Cite> = vec![];
    for n in items(xml) {
        let at = NAMES.iter().find_map(|a| n.attribute(*a)).map(|v| plain(dir, v)).unwrap_or_default();
        let mut found: Vec<(String, usize)> = NAMES.iter().filter_map(|a| n.attribute_node(*a))
            .flat_map(|a| a.value().split(';').map(|v| (plain(dir, v), a.range().start)).collect::<Vec<_>>()).collect();
        found.extend(n.attribute_node("DependentUpon").map(|a| (plain(parent_of(&at), a.value()), a.range().start)));
        found.extend(n.children().find(|c| c.tag_name().name() == "DependentUpon").map(|d| (plain(parent_of(&at), d.text().unwrap_or("")), d.range().start)));
        for (path, pos) in found {
            if fate(&path, gone).is_some() && !out.iter().any(|c| c.path == path) {
                out.push(Cite { project: name_of(project).into(), file: project.into(), path, line: xml.text_pos_at(pos).row as usize });
            }
        }
    }
    out
}

type Edit = (Range<usize>, String);

fn apply(text: &str, mut edits: Vec<Edit>) -> String {
    edits.sort_by_key(|e| (e.0.start, e.0.end));
    let mut out = String::with_capacity(text.len() + 200);
    let mut at = 0;
    for (r, s) in edits.into_iter() {
        if r.start < at {
            continue;
        }
        out.push_str(&text[at..r.start]);
        out.push_str(&s);
        at = r.end;
    }
    out.push_str(&text[at..]);
    out
}

/// L'elemento con l'a capo e il rientro che lo precedono, se è da solo sulle sue righe.
fn whole(text: &str, n: Node) -> Range<usize> {
    let r = n.range();
    let start = text[..r.start].trim_end_matches([' ', '\t']).len();
    if text[..start].ends_with('\n') && text[r.end..].trim_start_matches([' ', '\t']).starts_with('\n') { start - 1..r.end } else { r }
}

fn indent(text: &str, at: usize) -> &str {
    let s = &text[text[..at].rfind('\n').map_or(0, |i| i + 1)..at];
    if s.trim().is_empty() { s } else { "" }
}

/// Tipo di elemento di un file: da compilare, risorsa o solo parte del progetto.
fn kind(project: &str, rel: &str) -> &'static str {
    let code = if project.to_lowercase().ends_with(".vbproj") { ".vb" } else { ".cs" };
    let l = rel.to_lowercase();
    if l.ends_with(code) { "Compile" } else if l.ends_with(".resx") { "EmbeddedResource" } else { "None" }
}

/// File principale di un `.Designer.cs`, di un `.resx` o di un `.aspx.cs`, se è nella stessa cartella.
fn main_of(root: &Path, rel: &str) -> Option<String> {
    let name = name_of(rel);
    let l = name.to_lowercase();
    let cut = |end: &str| l.ends_with(end).then(|| name[..name.len() - end.len()].to_string());
    let wanted: Vec<String> = if let Some(b) = cut(".designer.cs").or_else(|| cut(".designer.vb")) {
        vec![format!("{b}.cs"), format!("{b}.vb"), format!("{b}.resx"), format!("{b}.settings"), b]
    } else if let Some(b) = cut(".resx") {
        // `Scheda.it.resx` e `Scheda.it-IT.resx` sono traduzioni di `Scheda.resx`.
        let neutral = b.rsplit_once('.').filter(|(_, c)| c.len() == 2 || c.as_bytes().get(2) == Some(&b'-')).map_or(b.clone(), |p| p.0.to_string());
        vec![format!("{neutral}.cs"), format!("{neutral}.vb")]
    } else {
        cut(".cs").or_else(|| cut(".vb")).filter(|b| b.contains('.')).into_iter().collect()
    };
    let here: Vec<String> = fs::read_dir(root.join(parent_of(rel))).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    wanted.iter().find_map(|w| here.iter().find(|h| h.eq_ignore_ascii_case(w) && *h != name)).cloned()
}

fn edits(root: &Path, xml: &Document, text: &str, project: &str, gone: &[Gone], new: &[String]) -> Vec<Edit> {
    let dir = parent_of(project);
    let mut out: Vec<Edit> = vec![];
    let mut add = new.to_vec();
    for n in items(xml) {
        let old = n.attribute("Include").map(|v| plain(dir, v)).unwrap_or_default();
        let mut path = old.clone();
        let mut here: Vec<Edit> = vec![];
        let mut drop = false;
        for a in NAMES.iter().filter_map(|a| n.attribute_node(*a)) {
            let mut changed = false;
            let values: Vec<String> = a.value().split(';').filter_map(|v| {
                let was = plain(dir, v);
                let Some(to) = fate(&was, gone) else { return Some(v.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;").replace('\'', "&apos;")) };
                changed = true;
                let to = to?;
                // Un file che cambia tipo, per esempio da testo a codice, cambia anche elemento.
                if a.name() == "Include" && kind(project, &to) != kind(project, &was) && n.tag_name().name() == kind(project, &was) {
                    add.push(to);
                    return None;
                }
                if a.name() == "Include" {
                    path = to.clone();
                }
                Some(written(dir, &to) + if v.ends_with(['\\', '/']) { "\\" } else { "" })
            }).collect();
            if changed && values.is_empty() && a.name() == "Exclude" {
                here.push((a.range(), String::new()));
                continue;
            }
            drop |= changed && values.is_empty();
            if changed {
                here.push((a.range_value(), values.join(";")));
            }
        }
        if drop {
            out.push((whole(text, n), String::new()));
            continue;
        }
        out.extend(here);
        // Il file principale è scritto rispetto alla cartella dell'elemento: il legame vale solo se restano insieme.
        let Some(d) = n.children().find(|c| c.tag_name().name() == "DependentUpon") else { continue };
        let main = plain(parent_of(&old), d.text().unwrap_or(""));
        let fate = fate(&main, gone);
        if fate.is_none() && path == old {
            continue;
        }
        match fate.unwrap_or(Some(main.clone())).filter(|m| parent_of(m) == parent_of(&path)) {
            Some(m) if name_of(&m) != name_of(&main) => out.extend(d.first_child().map(|t| (t.range(), written("", name_of(&m))))),
            Some(_) => {}
            None => out.push((whole(text, d), String::new())),
        }
    }
    let listed: Vec<String> = items(xml).filter_map(|n| n.attribute("Include")).flat_map(|v| v.split(';')).map(|v| plain(dir, v).to_lowercase()).collect();
    add.sort();
    add.dedup();
    add.retain(|f| !listed.iter().any(|l| glob(l, &f.to_lowercase())));
    insert(root, xml, text, project, &add, &mut out);
    out
}

/// `*` vale dentro una cartella, `**` a qualsiasi livello.
fn glob(pattern: &str, path: &str) -> bool {
    fn parts(p: &[&str], f: &[&str]) -> bool {
        match (p.first(), f.first()) {
            (None, None) => true,
            (Some(&"**"), _) => parts(&p[1..], f) || (!f.is_empty() && parts(p, &f[1..])),
            (Some(a), Some(b)) => name(a, b) && parts(&p[1..], &f[1..]),
            _ => false,
        }
    }
    fn name(p: &str, f: &str) -> bool {
        match p.split_once('*') {
            None => p == f,
            Some((a, rest)) => f.strip_prefix(a).is_some_and(|f| f.char_indices().map(|(i, _)| i).chain([f.len()]).any(|i| name(rest, &f[i..]))),
        }
    }
    parts(&pattern.split('/').collect::<Vec<_>>(), &path.split('/').collect::<Vec<_>>())
}

/// Aggiunge gli elementi accanto a quelli dello stesso tipo, in ordine e con lo stesso rientro.
fn insert(root: &Path, xml: &Document, text: &str, project: &str, add: &[String], out: &mut Vec<Edit>) {
    let dir = parent_of(project);
    for tag in ["Compile", "EmbeddedResource", "None"] {
        let files: Vec<&String> = add.iter().filter(|f| kind(project, f) == tag).collect();
        if files.is_empty() {
            continue;
        }
        let element = |f: &str, ind: &str, step: &str| {
            let include = written(dir, f);
            match main_of(root, f) {
                Some(m) => format!("<{tag} Include=\"{include}\">\n{ind}{step}<DependentUpon>{}</DependentUpon>\n{ind}</{tag}>", written("", &m)),
                None => format!("<{tag} Include=\"{include}\" />"),
            }
        };
        // Il gruppo con più elementi di quel tipo, tra quelli senza condizioni.
        let same: Vec<Node> = items(xml).filter(|n| n.tag_name().name() == tag && n.has_attribute("Include") && n.parent().is_some_and(|p| !p.has_attribute("Condition"))).collect();
        let size = |n: &Node| same.iter().filter(|m| m.parent() == n.parent()).count();
        if let Some(first) = same.iter().rev().max_by_key(|n| size(n)) {
            let group = first.parent().unwrap();
            let here: Vec<&Node> = same.iter().filter(|n| n.parent() == Some(group)).collect();
            let ind = indent(text, here[0].range().start);
            let step = ind.strip_prefix(indent(text, group.range().start)).filter(|s| !s.is_empty()).unwrap_or("  ");
            for f in files {
                let before = here.iter().rfind(|n| plain(dir, n.attribute("Include").unwrap_or("")).to_lowercase() < f.to_lowercase());
                match before {
                    // Dopo l'elemento, anche se quello viene tolto o cambiato nello stesso aggiornamento.
                    Some(n) => out.push((n.range().end..n.range().end, format!("\n{ind}{}", element(f, ind, step)))),
                    None => {
                        let at = whole(text, *here[0]).start;
                        out.push((at..at, format!("\n{ind}{}", element(f, ind, step))));
                    }
                }
            }
            continue;
        }
        let children = || xml.root_element().children().filter(|n| n.is_element());
        let Some(last) = children().filter(|n| n.tag_name().name() == "ItemGroup").last().or_else(|| children().last()) else { continue };
        let ind = indent(text, last.range().start);
        let step = if ind.is_empty() { "  " } else { ind };
        let inner = format!("{ind}{step}");
        let list: String = files.iter().map(|f| format!("\n{inner}{}", element(f, &inner, step))).collect();
        let at = last.range().end;
        out.push((at..at, format!("\n{ind}<ItemGroup>{list}\n{ind}</ItemGroup>")));
    }
}

#[cfg(test)]
#[path = "csproj_tests.rs"]
mod tests;
