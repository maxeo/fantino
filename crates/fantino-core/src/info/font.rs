//! Nome dei caratteri TrueType, OpenType e WOFF, dalla tabella `name`.
use super::{Row, Source, at, row, u16be, u32be};

const MAX_TABLE: usize = 4 * 1024 * 1024;

pub(super) fn rows(src: &mut dyn Source) -> Vec<Row> {
    name(src).map(|n| vec![row("Nome del carattere", n)]).unwrap_or_default()
}

fn name(src: &mut dyn Source) -> Option<String> {
    let head = at(src, 0, 44).ok()?;
    let table = match head.get(..4)? {
        b"wOFF" => woff_table(src, &head)?,
        tag => {
            // In una raccolta si guarda il primo carattere.
            let start = if tag == b"ttcf" { u32be(&head, 12)? as u64 } else { 0 };
            sfnt_table(src, start)?
        }
    };
    read_name(&table)
}

fn sfnt_table(src: &mut dyn Source, start: u64) -> Option<Vec<u8>> {
    let h = at(src, start, 12).ok()?;
    let count = u16be(&h, 4)? as usize;
    let dir = at(src, start + 12, count.min(512) * 16).ok()?;
    let rec = dir.chunks_exact(16).find(|r| &r[..4] == b"name")?;
    let (offset, len) = (u32be(rec, 8)? as u64, u32be(rec, 12)? as usize);
    (len <= MAX_TABLE).then(|| at(src, offset, len).ok()).flatten()
}

fn woff_table(src: &mut dyn Source, head: &[u8]) -> Option<Vec<u8>> {
    let count = u16be(head, 12)? as usize;
    let dir = at(src, 44, count.min(512) * 20).ok()?;
    let rec = dir.chunks_exact(20).find(|r| &r[..4] == b"name")?;
    let (offset, packed, len) = (u32be(rec, 4)? as u64, u32be(rec, 8)? as usize, u32be(rec, 12)? as usize);
    if len > MAX_TABLE || packed > MAX_TABLE {
        return None;
    }
    let data = at(src, offset, packed).ok()?;
    if packed == len {
        return Some(data);
    }
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, MAX_TABLE).ok()
}

/// Nome completo (4), o in mancanza la famiglia (1); prima in italiano, poi in inglese, poi in qualunque lingua.
fn read_name(t: &[u8]) -> Option<String> {
    let (count, strings) = (u16be(t, 2)? as usize, u16be(t, 4)? as usize);
    let records: Vec<&[u8]> = (0..count).filter_map(|i| t.get(6 + i * 12..18 + i * 12)).collect();
    let field = |r: &[u8], i: usize| u16be(r, i).unwrap_or(0);
    let text = |r: &[u8]| -> Option<String> {
        let (len, off) = (field(r, 8) as usize, field(r, 10) as usize);
        let b = t.get(strings + off..strings + off + len)?;
        let s = match field(r, 0) {
            // Macintosh: un byte per carattere.
            1 => b.iter().map(|&c| c as char).collect(),
            _ => String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        };
        Some(s.trim().to_string()).filter(|s| !s.is_empty())
    };
    for id in [4, 1] {
        let of_id: Vec<&[u8]> = records.iter().copied().filter(|r| field(r, 6) == id).collect();
        let ranked = [0x0410, 0x0409].iter().filter_map(|&lang| of_id.iter().find(|r| field(r, 0) == 3 && field(r, 4) == lang)).chain(of_id.iter());
        if let Some(s) = ranked.filter_map(|r| text(r)).next() {
            return Some(s);
        }
    }
    None
}
