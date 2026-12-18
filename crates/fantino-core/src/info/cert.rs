//! Certificati X.509, in DER o PEM: intestatario, emittente, validità e impronta SHA-1.
use super::{Row, Source, at, row};

/// Un certificato è piccolo: oltre questa dimensione non lo è.
const MAX: usize = 1024 * 1024;

pub(super) fn rows(src: &mut dyn Source) -> Vec<Row> {
    let Ok(bytes) = at(src, 0, MAX) else { return vec![] };
    let der = if bytes.starts_with(b"-----BEGIN") { pem(&bytes) } else { Some(bytes) };
    der.and_then(|d| read(&d)).unwrap_or_default()
}

/// Il primo blocco di un file PEM.
fn pem(text: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(text).ok()?;
    let body: String = text.lines().skip_while(|l| !l.starts_with("-----BEGIN")).skip(1).take_while(|l| !l.starts_with("-----END")).collect();
    base64(body.trim())
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let (mut out, mut acc, mut bits) = (vec![], 0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = (acc << 6) | value(c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Un elemento DER: etichetta, contenuto e lunghezza totale.
fn tlv(b: &[u8]) -> Option<(u8, &[u8], usize)> {
    let tag = *b.first()?;
    let first = *b.get(1)? as usize;
    let (len, head) = if first < 0x80 {
        (first, 2)
    } else {
        let n = first & 0x7f;
        if n == 0 || n > 4 {
            return None;
        }
        (b.get(2..2 + n)?.iter().fold(0usize, |a, &x| (a << 8) | x as usize), 2 + n)
    };
    Some((tag, b.get(head..head + len)?, head + len))
}

fn items(mut b: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = vec![];
    while let Some((tag, body, used)) = tlv(b) {
        out.push((tag, body));
        b = &b[used..];
    }
    out
}

fn read(der: &[u8]) -> Option<Vec<Row>> {
    let (_, cert, used) = tlv(der)?;
    let (_, tbs, _) = tlv(cert)?;
    let mut fields = items(tbs).into_iter();
    let mut next = fields.next()?;
    // La versione è facoltativa, con l'etichetta [0].
    if next.0 == 0xa0 {
        next = fields.next()?;
    }
    let _serial = next;
    let _algorithm = fields.next()?;
    let issuer = name(fields.next()?.1);
    let validity = items(fields.next()?.1);
    let subject = name(fields.next()?.1);
    let mut rows = vec![row("Intestatario", subject), row("Emittente", issuer)];
    if let [from, to, ..] = validity.as_slice() {
        rows.extend(time(*from).map(|t| row("Valido dal", t)));
        rows.extend(time(*to).map(|t| row("Valido fino al", t)));
    }
    let print = sha1(&der[..used]).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":");
    rows.push(row("Impronta SHA-1", print));
    Some(rows)
}

/// Nome comune, o in mancanza organizzazione e unità; altrimenti tutto il nome.
fn name(b: &[u8]) -> String {
    const CN: &[u8] = &[0x55, 0x04, 0x03];
    const O: &[u8] = &[0x55, 0x04, 0x0a];
    const OU: &[u8] = &[0x55, 0x04, 0x0b];
    let pairs: Vec<(&[u8], String)> = items(b)
        .into_iter()
        .flat_map(|(_, set)| items(set))
        .filter_map(|(_, attr)| {
            let a = items(attr);
            let (oid, value) = (a.first()?.1, a.get(1)?);
            let text = if value.0 == 0x1e {
                String::from_utf16_lossy(&value.1.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
            } else {
                String::from_utf8_lossy(value.1).into_owned()
            };
            Some((oid, text))
        })
        .collect();
    for wanted in [CN, O, OU] {
        if let Some((_, v)) = pairs.iter().find(|(oid, _)| *oid == wanted) {
            return v.clone();
        }
    }
    pairs.into_iter().map(|(_, v)| v).collect::<Vec<_>>().join(", ")
}

/// Data di UTCTime (AAMMGG...) o GeneralizedTime (AAAAMMGG...), come «31/12/2030».
fn time((tag, b): (u8, &[u8])) -> Option<String> {
    let s = std::str::from_utf8(b).ok()?;
    let (year, rest) = match tag {
        0x17 => {
            let y: u32 = s.get(..2)?.parse().ok()?;
            (if y >= 50 { 1900 + y } else { 2000 + y }, s.get(2..)?)
        }
        0x18 => (s.get(..4)?.parse().ok()?, s.get(4..)?),
        _ => return None,
    };
    Some(format!("{}/{}/{year}", rest.get(2..4)?, rest.get(..2)?))
}

pub(crate) fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a82_7999),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}
