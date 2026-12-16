//! Controlla la superficie prima che il motore web allochi i pixel.
fn fits(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= 16384 && h <= 16384 && w * h <= 8_388_608
}

fn le(b: &[u8], i: usize) -> u32 {
    u32::from(u16::from_le_bytes([b[i], b[i + 1]]))
}

fn be(b: &[u8], i: usize) -> u32 {
    u32::from(u16::from_be_bytes([b[i], b[i + 1]]))
}

fn png(b: &[u8]) -> bool {
    b.len() >= 24 && &b[12..16] == b"IHDR" && fits(be(b, 16) << 16 | be(b, 18), be(b, 20) << 16 | be(b, 22))
}

fn jpeg(mut b: &[u8]) -> bool {
    while b.starts_with(&[255]) {
        b = &b[1..];
        let Some(&marker) = b.first() else { return false };
        if marker == 255 { continue; }
        if b.len() < 3 { return false; }
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            return b.len() >= 8 && fits(be(b, 6), be(b, 4));
        }
        let len = be(b, 1) as usize;
        if len < 2 || len >= b.len() { return false; }
        b = &b[len + 1..];
    }
    false
}

fn bitmap(b: &[u8]) -> bool {
    if b.len() < 12 { return false; }
    if le(b, 0) == 12 { return fits(le(b, 4), le(b, 6)); }
    let h = (le(b, 8) | le(b, 10) << 16) as i32;
    fits(le(b, 4) | le(b, 6) << 16, h.unsigned_abs())
}

fn icon(b: &[u8]) -> bool {
    if b.len() < 6 { return false; }
    let count = le(b, 4) as usize;
    count > 0 && count <= 64 && b.len() >= 6 + 16 * count && b[6..6 + 16 * count].chunks_exact(16).all(|entry| {
        let offset = (le(entry, 12) | le(entry, 14) << 16) as usize;
        b.get(offset..).is_some_and(|data| if data.starts_with(b"\x89PNG") { png(data) } else { bitmap(data) })
    })
}

pub(super) fn allowed(b: &[u8]) -> bool {
    match super::image_type(b) {
        Some("image/png") => png(b),
        Some("image/gif") => b.len() >= 10 && fits(le(b, 6), le(b, 8)),
        Some("image/jpeg") => jpeg(&b[2..]),
        Some("image/bmp") => b.len() >= 14 && bitmap(&b[14..]),
        Some("image/x-icon") => icon(b),
        Some("image/webp") if b.len() >= 30 => match &b[12..16] {
            b"VP8 " => fits(le(b, 26) & 0x3fff, le(b, 28) & 0x3fff),
            b"VP8L" => fits(1 + (le(b, 21) & 0x3fff), 1 + ((le(b, 22) >> 6) | (u32::from(b[24] & 15) << 10))),
            b"VP8X" => fits(1 + le(b, 24) + (u32::from(b[26]) << 16), 1 + le(b, 27) + (u32::from(b[29]) << 16)),
            _ => false,
        },
        Some("image/svg+xml") => true,
        _ => false,
    }
}

#[test]
fn controlla_le_dimensioni_prima_della_decodifica() {
    assert!(allowed(b"GIF89a\x20\0\x20\0"));
    assert!(!allowed(b"GIF89a\xff\xff\xff\xff"));
    assert!(allowed(b"\xff\xd8\xff\xe0\0\x02\xff\xc0\0\x11\x08\0\x10\0\x10"));
    assert!(!allowed(b"\xff\xd8\xff\xc0\0\x11\x08\xff\xff\xff\xff"));
    assert!(!allowed(b"BM"));
    assert!(!allowed(b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\xff\xff\xff\xff\xff\xff"));
}
