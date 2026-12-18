//! Archivi ZIP (anche ZIP64, `.nupkg` e `.vsix`): numero dei file e dimensione non compressa; per un pacchetto NuGet
//! nome, versione e autori dal suo `.nuspec`.
use super::{Row, Source, at, row, size_text, thousands, u16le, u32le, u64le};

/// Limiti a quanto si legge, contro archivi danneggiati.
const MAX_DIRECTORY: u64 = 64 * 1024 * 1024;
const MAX_NUSPEC: usize = 1024 * 1024;

struct Entry {
    name: String,
    method: u16,
    packed: u64,
    size: u64,
    offset: u64,
}

pub(super) fn rows(src: &mut dyn Source, len: u64, nupkg: bool) -> Vec<Row> {
    let Some(entries) = entries(src, len) else { return vec![] };
    let files: Vec<&Entry> = entries.iter().filter(|e| !e.name.ends_with('/')).collect();
    // Le dimensioni dichiarate possono essere qualsiasi: se la somma non sta in 64 bit non si scrive.
    let total = files.iter().try_fold(0u64, |a, e| a.checked_add(e.size));
    let count = format!("{} file", thousands(files.len() as u64));
    let mut rows = vec![row("Contenuto", total.map_or(count.clone(), |t| format!("{count}, {} non compressi", size_text(t))))];
    if nupkg {
        if let Some(spec) = files.iter().find(|e| e.name.ends_with(".nuspec") && !e.name.contains('/')).and_then(|e| content(src, e)) {
            rows.extend(nuspec(&spec));
        }
    }
    rows
}

fn entries(src: &mut dyn Source, len: u64) -> Option<Vec<Entry>> {
    // La fine della directory sta negli ultimi 22 byte più un commento di al massimo 64 KB.
    let start = len.saturating_sub(22 + 65535);
    let tail = at(src, start, (len - start) as usize).ok()?;
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let e = &tail[end..];
    let (mut count, mut size, mut offset) = (u16le(e, 10)? as u64, u32le(e, 12)? as u64, u32le(e, 16)? as u64);
    if count == 0xffff || size == 0xffff_ffff || offset == 0xffff_ffff {
        // ZIP64: il localizzatore sta subito prima e porta alla fine estesa.
        let locator = tail.get(end.checked_sub(20)?..end)?;
        if !locator.starts_with(b"PK\x06\x07") {
            return None;
        }
        let z = at(src, u64le(locator, 8)?, 56).ok()?;
        if !z.starts_with(b"PK\x06\x06") {
            return None;
        }
        (count, size, offset) = (u64le(&z, 32)?, u64le(&z, 40)?, u64le(&z, 48)?);
    }
    if size > MAX_DIRECTORY {
        return None;
    }
    let dir = at(src, offset, size as usize).ok()?;
    let mut out = vec![];
    let mut i = 0;
    while out.len() < count as usize && dir.get(i..i + 4) == Some(b"PK\x01\x02") {
        let h = &dir[i..];
        let (name_len, extra_len, comment_len) = (u16le(h, 28)? as usize, u16le(h, 30)? as usize, u16le(h, 32)? as usize);
        let name = String::from_utf8_lossy(h.get(46..46 + name_len)?).into_owned();
        let mut entry =
            Entry { name, method: u16le(h, 10)?, packed: u32le(h, 20)? as u64, size: u32le(h, 24)? as u64, offset: u32le(h, 42)? as u64 };
        wide(&mut entry, h.get(46 + name_len..46 + name_len + extra_len)?);
        out.push(entry);
        i += 46 + name_len + extra_len + comment_len;
    }
    Some(out)
}

/// Valori a 64 bit del campo extra ZIP64, presenti solo per quelli che non entrano in 32 bit.
fn wide(e: &mut Entry, mut extra: &[u8]) {
    while let (Some(id), Some(len)) = (u16le(extra, 0), u16le(extra, 2)) {
        let Some(data) = extra.get(4..4 + len as usize) else { return };
        if id == 1 {
            let mut values = data.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap()));
            for field in [&mut e.size, &mut e.packed, &mut e.offset] {
                if *field == 0xffff_ffff {
                    match values.next() {
                        Some(v) => *field = v,
                        None => return,
                    }
                }
            }
            return;
        }
        extra = &extra[4 + len as usize..];
    }
}

fn content(src: &mut dyn Source, e: &Entry) -> Option<Vec<u8>> {
    if e.size as usize > MAX_NUSPEC || e.packed as usize > MAX_NUSPEC {
        return None;
    }
    let local = at(src, e.offset, 30).ok()?;
    if !local.starts_with(b"PK\x03\x04") {
        return None;
    }
    let data = e.offset + 30 + u16le(&local, 26)? as u64 + u16le(&local, 28)? as u64;
    let packed = at(src, data, e.packed as usize).ok()?;
    match e.method {
        0 => Some(packed),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_NUSPEC).ok(),
        _ => None,
    }
}

fn nuspec(xml: &[u8]) -> Vec<Row> {
    let Ok(text) = std::str::from_utf8(xml.strip_prefix(b"\xef\xbb\xbf").unwrap_or(xml)) else { return vec![] };
    let Ok(doc) = roxmltree::Document::parse(text) else { return vec![] };
    let Some(meta) = doc.descendants().find(|n| n.tag_name().name() == "metadata") else { return vec![] };
    let get = |k: &str| meta.children().find(|n| n.tag_name().name() == k).and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty());
    [("Pacchetto", "id"), ("Versione", "version"), ("Autori", "authors")].into_iter().filter_map(|(l, k)| get(k).map(|v| row(l, v))).collect()
}
