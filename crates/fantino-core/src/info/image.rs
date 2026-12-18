//! Dimensioni in pixel delle immagini, dalla sola intestazione; per un `.ico` tutte quelle contenute.
use super::{Row, Source, at, row, u16be, u16le, u32be, u32le};

pub(super) fn mime(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        _ => "image/x-icon",
    }
}

pub(super) fn rows(src: &mut dyn Source, ext: &str) -> Vec<Row> {
    let Ok(head) = at(src, 0, 64) else { return vec![] };
    if ext == "ico" {
        let sizes = icon_sizes(src, &head);
        return if sizes.is_empty() { vec![] } else { vec![row("Dimensioni", sizes.join(", "))] };
    }
    let size = png(&head).or_else(|| gif(&head)).or_else(|| bmp(&head)).or_else(|| webp(&head)).or_else(|| jpeg(src, &head));
    size.map(|(w, h)| vec![row("Dimensioni", format!("{w} × {h} pixel"))]).unwrap_or_default()
}

fn png(b: &[u8]) -> Option<(u32, u32)> {
    (b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16)? == b"IHDR").then_some((u32be(b, 16)?, u32be(b, 20)?))
}

fn gif(b: &[u8]) -> Option<(u32, u32)> {
    b.starts_with(b"GIF8").then_some((u16le(b, 6)? as u32, u16le(b, 8)? as u32))
}

fn bmp(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(b"BM") {
        return None;
    }
    if u32le(b, 14)? == 12 {
        return Some((u16le(b, 18)? as u32, u16le(b, 20)? as u32));
    }
    // L'altezza è negativa per le immagini scritte dall'alto.
    Some(((u32le(b, 18)? as i32).unsigned_abs(), (u32le(b, 22)? as i32).unsigned_abs()))
}

fn webp(b: &[u8]) -> Option<(u32, u32)> {
    if !(b.starts_with(b"RIFF") && b.get(8..12)? == b"WEBP") {
        return None;
    }
    let u24 = |i: usize| Some(u32le(b, i)? & 0xff_ffff);
    match b.get(12..16)? {
        b"VP8 " => Some(((u16le(b, 26)? & 0x3fff) as u32, (u16le(b, 28)? & 0x3fff) as u32)),
        b"VP8L" => {
            let bits = u32le(b, 21)?;
            Some((1 + (bits & 0x3fff), 1 + ((bits >> 14) & 0x3fff)))
        }
        b"VP8X" => Some((1 + u24(24)?, 1 + u24(27)?)),
        _ => None,
    }
}

fn jpeg(src: &mut dyn Source, head: &[u8]) -> Option<(u32, u32)> {
    if !head.starts_with(b"\xff\xd8") {
        return None;
    }
    let mut pos = 2u64;
    for _ in 0..1000 {
        let m = at(src, pos, 9).ok()?;
        if m.first() != Some(&0xff) {
            return None;
        }
        let marker = *m.get(1)?;
        if marker == 0xff {
            pos += 1;
            continue;
        }
        // I marcatori SOF danno le dimensioni; C4, C8 e CC hanno lo stesso numero ma sono altro.
        if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
            return Some((u16be(&m, 7)? as u32, u16be(&m, 5)? as u32));
        }
        pos += 2 + u16be(&m, 2)? as u64;
    }
    None
}

fn icon_sizes(src: &mut dyn Source, head: &[u8]) -> Vec<String> {
    if u16le(head, 0) != Some(0) || u16le(head, 2) != Some(1) {
        return vec![];
    }
    let count = u16le(head, 4).unwrap_or(0).min(256) as usize;
    let Ok(dir) = at(src, 6, count * 16) else { return vec![] };
    let mut sizes: Vec<(u32, u32)> = dir
        .chunks_exact(16)
        .map(|e| {
            let side = |v: u8| if v == 0 { 256 } else { v as u32 };
            // Un'immagine PNG dentro l'icona ha le sue dimensioni vere.
            let inner = u32le(e, 12).and_then(|off| at(src, off as u64, 24).ok()).and_then(|b| png(&b));
            inner.unwrap_or((side(e[0]), side(e[1])))
        })
        .collect();
    sizes.sort();
    sizes.dedup();
    sizes.into_iter().map(|(w, h)| format!("{w}×{h}")).collect()
}
