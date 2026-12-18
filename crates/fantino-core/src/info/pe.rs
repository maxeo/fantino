//! Programmi e librerie di Windows (formato PE): versione, prodotto, azienda, descrizione, architettura, framework .NET
//! e icona principale.
use super::{Row, Source, at, row, u16le, u32le};

const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;
const RT_VERSION: u32 = 16;
/// Limiti a quanto si legge, contro file danneggiati.
const MAX_RESOURCE: usize = 16 * 1024 * 1024;
const MAX_METADATA: usize = 32 * 1024 * 1024;

struct Section {
    rva: u32,
    size: u32,
    offset: u32,
}

pub(super) struct Pe {
    machine: u16,
    sections: Vec<Section>,
    /// Indirizzo e dimensione di ogni directory dei dati.
    dirs: Vec<(u32, u32)>,
}

pub(super) fn read(src: &mut dyn Source) -> Option<Pe> {
    let head = at(src, 0, 64).ok()?;
    if head.get(..2)? != b"MZ" {
        return None;
    }
    let pe = u32le(&head, 0x3c)? as u64;
    let h = at(src, pe, 24 + 240).ok()?;
    if h.get(..4)? != b"PE\0\0" {
        return None;
    }
    let (machine, count, opt_size) = (u16le(&h, 4)?, u16le(&h, 6)? as usize, u16le(&h, 20)? as u64);
    let opt = at(src, pe + 24, opt_size as usize).ok()?;
    let (count_at, dirs_at) = match u16le(&opt, 0)? {
        0x10b => (92, 96),
        0x20b => (108, 112),
        _ => return None,
    };
    let n = (u32le(&opt, count_at)? as usize).min(16);
    let dirs = (0..n).map_while(|i| Some((u32le(&opt, dirs_at + i * 8)?, u32le(&opt, dirs_at + i * 8 + 4)?))).collect();
    let table = at(src, pe + 24 + opt_size, count.min(96) * 40).ok()?;
    let sections = table
        .chunks_exact(40)
        .filter_map(|s| {
            let virtual_size = u32le(s, 8)?;
            Some(Section { rva: u32le(s, 12)?, size: virtual_size.max(u32le(s, 16)?), offset: u32le(s, 20)? })
        })
        .collect();
    Some(Pe { machine, sections, dirs })
}

impl Pe {
    fn offset(&self, rva: u32) -> Option<u64> {
        let s = self.sections.iter().find(|s| rva >= s.rva && rva - s.rva < s.size)?;
        Some(s.offset as u64 + (rva - s.rva) as u64)
    }

    fn dir(&self, i: usize) -> Option<(u32, u32)> {
        self.dirs.get(i).copied().filter(|d| d.0 != 0 && d.1 != 0)
    }

    /// Voci di una directory delle risorse: identificativo (assente per i nomi) e posizione del contenuto.
    fn entries(&self, src: &mut dyn Source, base: u64, at_dir: u32) -> Vec<(Option<u32>, u32)> {
        let Ok(h) = at(src, base + at_dir as u64, 16) else { return vec![] };
        let n = (u16le(&h, 12).unwrap_or(0) as usize + u16le(&h, 14).unwrap_or(0) as usize).min(4096);
        let Ok(e) = at(src, base + at_dir as u64 + 16, n * 8) else { return vec![] };
        e.chunks_exact(8)
            .filter_map(|e| {
                let name = u32le(e, 0)?;
                Some(((name & 0x8000_0000 == 0).then_some(name), u32le(e, 4)?))
            })
            .collect()
    }

    /// Contenuti delle risorse del tipo `kind`, con il loro identificativo, nella prima lingua di ognuna.
    fn resources(&self, src: &mut dyn Source, kind: u32) -> Vec<(Option<u32>, Vec<u8>)> {
        let Some((rva, _)) = self.dir(2) else { return vec![] };
        let Some(base) = self.offset(rva) else { return vec![] };
        let sub = |v: u32| (v & 0x8000_0000 != 0).then_some(v & 0x7fff_ffff);
        let Some(of_kind) = self.entries(src, base, 0).into_iter().find(|e| e.0 == Some(kind)).and_then(|e| sub(e.1)) else {
            return vec![];
        };
        let mut out = vec![];
        for (id, next) in self.entries(src, base, of_kind).into_iter().take(512) {
            let Some(langs) = sub(next) else { continue };
            let Some(&(_, leaf)) = self.entries(src, base, langs).first() else { continue };
            if sub(leaf).is_some() {
                continue;
            }
            let Ok(d) = at(src, base + leaf as u64, 16) else { continue };
            let (Some(data_rva), Some(size)) = (u32le(&d, 0), u32le(&d, 4)) else { continue };
            if let Some(off) = self.offset(data_rva).filter(|_| (size as usize) <= MAX_RESOURCE) {
                if let Ok(bytes) = at(src, off, size as usize) {
                    out.push((id, bytes));
                }
            }
        }
        out
    }
}

/// Icona principale: un PNG o un file `.ico` con l'immagine più grande del primo gruppo.
pub(super) fn icon(src: &mut dyn Source, pe: &Pe) -> Option<(Vec<u8>, &'static str)> {
    let groups = pe.resources(src, RT_GROUP_ICON);
    let group = &groups.first()?.1;
    let count = u16le(group, 4)? as usize;
    let best = (0..count)
        .filter_map(|i| group.get(6 + i * 14..6 + i * 14 + 14))
        .max_by_key(|e| {
            let side = if e[0] == 0 { 256 } else { e[0] as u32 };
            (side, u16le(e, 6).unwrap_or(0))
        })?;
    let id = u16le(best, 12)? as u32;
    let data = pe.resources(src, RT_ICON).into_iter().find(|r| r.0 == Some(id))?.1;
    if data.starts_with(b"\x89PNG") {
        return Some((data, "image/png"));
    }
    let mut ico = vec![0, 0, 1, 0, 1, 0];
    ico.extend_from_slice(&best[..8]);
    ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(&data);
    Some((ico, "image/x-icon"))
}

pub(super) fn rows(src: &mut dyn Source, pe: &Pe) -> Vec<Row> {
    let mut rows = vec![];
    if let Some((_, data)) = pe.resources(src, RT_VERSION).into_iter().next() {
        rows.extend(version_rows(&data));
    }
    let clr = pe.dir(14).and_then(|(rva, _)| Some(at(src, pe.offset(rva)?, 72).ok()?));
    let flags = clr.as_deref().and_then(|c| u32le(c, 16));
    let arch = match (pe.machine, flags) {
        // Solo codice intermedio e senza obbligo dei 32 bit: gira con l'architettura del sistema.
        (0x14c, Some(f)) if f & 1 != 0 && f & 2 == 0 => {
            if f & 0x20000 != 0 { "Any CPU (preferisce 32 bit)" } else { "Any CPU" }
        }
        (0x14c, _) => "x86",
        (0x8664, _) => "x64",
        (0xaa64, _) => "ARM64",
        (0x1c4, _) => "ARM",
        _ => "",
    };
    if !arch.is_empty() {
        rows.push(row("Architettura", arch));
    }
    if let Some(c) = clr {
        let metadata = (|| {
            let (rva, size) = (u32le(&c, 8)?, u32le(&c, 12)? as usize);
            at(src, pe.offset(rva)?, size.min(MAX_METADATA)).ok()
        })();
        rows.push(row("Framework", metadata.as_deref().and_then(framework_of).unwrap_or_else(|| ".NET".into())));
    }
    rows
}

/// Framework di destinazione dall'attributo `TargetFramework`, scritto nei metadati come testo.
pub(super) fn framework_of(meta: &[u8]) -> Option<String> {
    const NAMES: [(&[u8], &str); 3] = [(b".NETCoreApp,Version=v", ""), (b".NETFramework,Version=v", " Framework"), (b".NETStandard,Version=v", " Standard")];
    for (key, name) in NAMES {
        let Some(i) = meta.windows(key.len()).position(|w| w == key) else { continue };
        let v: String = meta[i + key.len()..].iter().take_while(|b| b.is_ascii_digit() || **b == b'.').map(|&b| b as char).collect();
        let major: u32 = v.split('.').next()?.parse().ok()?;
        // Fino alla 3 si chiamava .NET Core; dalla 5 solo .NET.
        let name = if name.is_empty() && major < 5 { " Core" } else { name };
        return Some(format!(".NET{name} {v}"));
    }
    None
}

/// Blocco di VS_VERSIONINFO: chiave, valore e figli.
struct Block<'a> {
    key: String,
    value: &'a [u8],
    text: bool,
    children: &'a [u8],
}

fn block(b: &[u8]) -> Option<(Block<'_>, usize)> {
    let (len, value_len, kind) = (u16le(b, 0)? as usize, u16le(b, 2)? as usize, u16le(b, 4)?);
    let b = &b[..len.min(b.len())];
    let mut i = 6;
    let mut key = vec![];
    while let Some(c) = u16le(b, i) {
        i += 2;
        if c == 0 {
            break;
        }
        key.push(c);
    }
    i = (i + 3) & !3;
    let value_bytes = if kind == 1 { value_len * 2 } else { value_len };
    let value = b.get(i..(i + value_bytes).min(b.len()))?;
    let children = b.get(((i + value_bytes + 3) & !3).min(b.len())..)?;
    Some((Block { key: String::from_utf16_lossy(&key), value, text: kind == 1, children }, (len + 3) & !3))
}

fn blocks(mut b: &[u8]) -> Vec<Block<'_>> {
    let mut out = vec![];
    while let Some((blk, next)) = block(b) {
        out.push(blk);
        if next == 0 || next >= b.len() {
            break;
        }
        b = &b[next..];
    }
    out
}

fn text(v: &[u8]) -> String {
    let units: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&units).trim().to_string()
}

fn version_rows(data: &[u8]) -> Vec<Row> {
    let Some((root, _)) = block(data) else { return vec![] };
    let mut rows = vec![];
    let fixed = root.value;
    if u32le(fixed, 0) == Some(0xfeef_04bd) {
        if let (Some(ms), Some(ls)) = (u32le(fixed, 8), u32le(fixed, 12)) {
            rows.push(row("Versione", format!("{}.{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16, ls & 0xffff)));
        }
    }
    let strings = blocks(root.children).into_iter().find(|b| b.key == "StringFileInfo");
    let table = strings.and_then(|s| blocks(s.children).into_iter().next());
    let values: Vec<(String, String)> =
        table.map(|t| blocks(t.children).into_iter().filter(|b| b.text).map(|b| (b.key, text(b.value))).collect()).unwrap_or_default();
    let get = |k: &str| values.iter().find(|(key, v)| key == k && !v.is_empty()).map(|(_, v)| v.clone());
    let pairs = [("Prodotto", "ProductName"), ("Versione del prodotto", "ProductVersion"), ("Azienda", "CompanyName"), ("Descrizione", "FileDescription")];
    for (label, key) in pairs {
        if let Some(v) = get(key) {
            // La versione del prodotto si scrive solo se dice qualcosa di diverso.
            if label == "Versione del prodotto" && rows.first().is_some_and(|r: &Row| r.value == v) {
                continue;
            }
            rows.push(row(label, v));
        }
    }
    rows
}
