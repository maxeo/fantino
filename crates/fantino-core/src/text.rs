//! Codifiche e fine riga: il testo si legge e si riscrive come era sul disco.
use serde::{Deserialize, Serialize};

/// Come è scritto un file: serve per riscriverlo uguale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Format {
    /// `utf-8`, `utf-16le`, `utf-16be` o `windows-1252`.
    pub encoding: String,
    pub bom: bool,
    /// Fine riga più frequente: `\r\n`, `\n` o `\r`.
    pub eol: String,
}

/// Esito della lettura dei byte di un file.
pub enum Decoded {
    Text { text: String, format: Format, lossless: bool },
    Binary,
}

/// Fine riga usato quando il file non ne ha ancora nessuno.
pub const NATIVE_EOL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Byte da 0x80 a 0x9F di Windows-1252; quelli non assegnati restano i controlli C1, come nei browser.
const CP1252: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F,
    0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

pub fn decode(bytes: &[u8]) -> Decoded {
    let (encoding, bom, text, lossless) = if let Some(b) = bytes.strip_prefix(b"\xef\xbb\xbf") {
        let lossless = std::str::from_utf8(b).is_ok();
        ("utf-8", true, String::from_utf8_lossy(b).into_owned(), lossless)
    } else if let Some(b) = bytes.strip_prefix(b"\xff\xfe") {
        let (t, ok) = utf16(b, u16::from_le_bytes);
        ("utf-16le", true, t, ok)
    } else if let Some(b) = bytes.strip_prefix(b"\xfe\xff") {
        let (t, ok) = utf16(b, u16::from_be_bytes);
        ("utf-16be", true, t, ok)
    } else if bytes.contains(&0) {
        return Decoded::Binary;
    } else {
        match std::str::from_utf8(bytes) {
            Ok(t) => ("utf-8", false, t.to_string(), true),
            // Non è UTF-8: ogni byte ha un carattere, quindi la rilettura è sempre esatta.
            Err(_) => ("windows-1252", false, bytes.iter().map(|&b| cp1252_char(b)).collect(), true),
        }
    };
    if text.contains('\0') { return Decoded::Binary; }
    let eol = dominant_eol(&text).to_string();
    Decoded::Text { text, format: Format { encoding: encoding.into(), bom, eol }, lossless }
}

fn utf16(b: &[u8], read: fn([u8; 2]) -> u16) -> (String, bool) {
    let units = b.chunks(2).map(|c| read([c[0], *c.get(1).unwrap_or(&0)]));
    let mut ok = b.len() % 2 == 0;
    let text = char::decode_utf16(units).map(|r| r.unwrap_or_else(|_| { ok = false; '\u{FFFD}' })).collect();
    (text, ok)
}

fn cp1252_char(b: u8) -> char {
    match b {
        0x80..=0x9F => char::from_u32(CP1252[(b - 0x80) as usize] as u32).unwrap_or('\u{FFFD}'),
        _ => b as char,
    }
}

/// Riporta il testo nei byte della codifica. Un carattere che la codifica non ha è un errore, non un `?`.
pub fn encode(text: &str, format: &Format) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() + 3);
    match format.encoding.as_str() {
        "utf-8" => {
            if format.bom {
                out.extend_from_slice(b"\xef\xbb\xbf");
            }
            out.extend_from_slice(text.as_bytes());
        }
        "utf-16le" | "utf-16be" => {
            let le = format.encoding == "utf-16le";
            out.extend_from_slice(if le { b"\xff\xfe" } else { b"\xfe\xff" });
            for u in text.encode_utf16() {
                out.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
            }
        }
        "windows-1252" => {
            let mut missing = String::new();
            for c in text.chars() {
                match cp1252_byte(c) {
                    Some(b) => out.push(b),
                    None if !missing.contains(c) && missing.chars().count() < 5 => missing.push(c),
                    None => {}
                }
            }
            if !missing.is_empty() {
                let list: Vec<String> = missing.chars().map(|c| format!("«{c}»")).collect();
                return Err(format!("la codifica Windows-1252 del file non può contenere {}", list.join(" ")));
            }
        }
        other => return Err(format!("codifica {other} non gestita")),
    }
    Ok(out)
}

fn cp1252_byte(c: char) -> Option<u8> {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    CP1252.iter().position(|&x| x as u32 == u).map(|i| 0x80 + i as u8)
}

/// Righe con il loro fine riga; l'ultima non ne ha.
pub fn split_lines(text: &str) -> Vec<(&str, &str)> {
    let mut out = vec![];
    let (b, mut start, mut i) = (text.as_bytes(), 0, 0);
    while i < b.len() {
        let len = match b[i] {
            b'\r' if b.get(i + 1) == Some(&b'\n') => 2,
            b'\r' | b'\n' => 1,
            _ => {
                i += 1;
                continue;
            }
        };
        out.push((&text[start..i], &text[i..i + len]));
        i += len;
        start = i;
    }
    out.push((&text[start..], ""));
    out
}

pub fn dominant_eol(text: &str) -> &'static str {
    let (mut crlf, mut lf, mut cr, mut first) = (0, 0, 0, None);
    let mut bytes = text.bytes().peekable();
    while let Some(b) = bytes.next() {
        let e = match b {
            b'\r' if bytes.next_if_eq(&b'\n').is_some() => "\r\n",
            b'\r' => "\r",
            b'\n' => "\n",
            _ => continue,
        };
        match e {
            "\r\n" => crlf += 1,
            "\n" => lf += 1,
            "\r" => cr += 1,
            _ => continue,
        }
        first.get_or_insert(e);
    }
    let best = crlf.max(lf).max(cr);
    if best == 0 {
        return NATIVE_EOL;
    }
    // A parità vince il fine riga della prima riga.
    let first = match first { Some("\r\n") => "\r\n", Some("\r") => "\r", _ => "\n" };
    let count = |e: &str| match e { "\r\n" => crlf, "\r" => cr, _ => lf };
    if count(first) == best { first } else if crlf == best { "\r\n" } else if lf == best { "\n" } else { "\r" }
}

/// Rimette i fine riga nel testo dell'editor, che usa solo `\n`.
/// `base` è il testo su disco: le righe non toccate conservano il loro fine riga,
/// quelle nuove prendono il più frequente.
pub fn apply_eol(text: &str, base: Option<&str>, fallback: &str) -> String {
    let dominant = base.map(dominant_eol).unwrap_or(fallback);
    if base.is_none_or(|b| match dominant {
        "\n" => !b.contains('\r'),
        "\r" => !b.contains('\n'),
        _ => b.bytes().filter(|&c| c == b'\n' || c == b'\r').count() == 2 * b.matches("\r\n").count(),
    }) {
        return text.replace('\n', dominant);
    }
    let new: Vec<&str> = text.split('\n').collect();
    let old = base.map(split_lines).unwrap_or_default();
    let mut out = String::with_capacity(text.len() + new.len());
    let endings = matched_endings(&old, &new, dominant);
    for (i, line) in new.iter().enumerate() {
        out.push_str(line);
        if i + 1 < new.len() {
            out.push_str(endings[i]);
        }
    }
    out
}

/// Oltre questo numero di differenze il confronto riga per riga si ferma e le righe si abbinano in ordine.
const MAX_EDITS: usize = 4000;

fn matched_endings<'a>(old: &[(&str, &'a str)], new: &[&str], dominant: &'a str) -> Vec<&'a str> {
    let pairs = common_lines(old, new);
    let mut endings = vec![dominant; new.len()];
    let (mut o, mut n) = (0, 0);
    for &(po, pn) in pairs.iter().chain(std::iter::once(&(old.len(), new.len()))) {
        // Tratto con tante righe tolte quante aggiunte: sono righe cambiate e tengono il loro fine riga.
        if po - o == pn - n {
            for (i, (_, e)) in old[o..po].iter().enumerate() {
                if !e.is_empty() {
                    endings[n + i] = e;
                }
            }
        }
        if po < old.len() && pn < new.len() && !old[po].1.is_empty() {
            endings[pn] = old[po].1;
        }
        (o, n) = (po + 1, pn + 1);
    }
    endings
}

/// Coppie (riga vecchia, riga nuova) uguali, in ordine, con l'algoritmo di Myers.
fn common_lines(old: &[(&str, &str)], new: &[&str]) -> Vec<(usize, usize)> {
    let mut pre = 0;
    while pre < old.len() && pre < new.len() && old[pre].0 == new[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < old.len() - pre && suf < new.len() - pre && old[old.len() - 1 - suf].0 == new[new.len() - 1 - suf] {
        suf += 1;
    }
    let a: Vec<&str> = old[pre..old.len() - suf].iter().map(|l| l.0).collect();
    let b = &new[pre..new.len() - suf];
    let mut pairs: Vec<(usize, usize)> = (0..pre).map(|i| (i, i)).collect();
    pairs.extend(myers(&a, b).into_iter().map(|(x, y)| (x + pre, y + pre)));
    pairs.extend((0..suf).map(|i| (old.len() - suf + i, new.len() - suf + i)));
    pairs
}

fn myers(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = ((n + m) as usize).min(MAX_EDITS) as isize;
    let off = max + 1;
    let mut v = vec![0isize; 2 * off as usize + 1];
    // Per ogni passo si tiene solo la parte usata, così la memoria resta piccola.
    let mut trace: Vec<Vec<isize>> = vec![];
    let mut found = None;
    'outer: for d in 0..=max {
        trace.push(v[(off - d) as usize..=(off + d) as usize].to_vec());
        for k in (-d..=d).step_by(2) {
            let i = (k + off) as usize;
            let mut x = if k == -d || (k != d && v[i - 1] < v[i + 1]) { v[i + 1] } else { v[i - 1] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[i] = x;
            if x >= n && y >= m {
                found = Some(d);
                break 'outer;
            }
        }
    }
    let Some(dmax) = found else { return vec![] };
    let (mut x, mut y, mut out) = (n, m, vec![]);
    for d in (1..=dmax).rev() {
        let v = &trace[d as usize];
        let at = |k: isize| v[(k + d) as usize];
        let k = x - y;
        let pk = if k == -d || (k != d && at(k - 1) < at(k + 1)) { k + 1 } else { k - 1 };
        let px = at(pk);
        let py = px - pk;
        while x > px && y > py {
            x -= 1;
            y -= 1;
            out.push((x as usize, y as usize));
        }
        (x, y) = (px, py);
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        out.push((x as usize, y as usize));
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8]) -> (String, Format) {
        match decode(bytes) {
            Decoded::Text { text, format, lossless } => {
                assert!(lossless);
                (text, format)
            }
            Decoded::Binary => panic!("binario"),
        }
    }

    // REQ-95, REQ-105, REQ-106
    #[test]
    fn detects_encodings_and_rewrites_them_identically() {
        let cases: [&[u8]; 5] = [
            b"caff\xc3\xa8\r\nok\r\n",
            b"\xef\xbb\xbfcaff\xc3\xa8\n",
            b"caff\xe8 \x80 \x81\r\n",
            b"\xff\xfec\x00a\x00\n\x00",
            b"\xfe\xff\x00c\x00a\x00\n",
        ];
        let encodings = ["utf-8", "utf-8", "windows-1252", "utf-16le", "utf-16be"];
        for (b, expected) in cases.iter().zip(encodings) {
            let (t, f) = text(b);
            assert_eq!(f.encoding, expected);
            assert_eq!(encode(&t, &f).unwrap(), *b);
        }
        assert_eq!(text(b"caff\xe8 \x80").0, "caffè €");
        assert!(matches!(decode(b"MZ\x00\x01"), Decoded::Binary));
        assert!(matches!(decode(b"\xef\xbb\xbfMZ\0"), Decoded::Binary));
        assert!(matches!(decode(b"\xff\xfeA\0\0\0"), Decoded::Binary));
        // UTF-8 con BOM ma byte non validi: si legge, ma non si potrà salvare.
        assert!(matches!(decode(b"\xef\xbb\xbf\xff"), Decoded::Text { lossless: false, .. }));
    }

    #[test]
    fn rejects_characters_missing_from_the_encoding() {
        let f = Format { encoding: "windows-1252".into(), bom: false, eol: "\n".into() };
        assert_eq!(encode("però €", &f).unwrap(), b"per\xf2 \x80");
        let e = encode("a → b ✓ →", &f).unwrap_err();
        assert!(e.contains("«→» «✓»"), "{e}");
    }

    #[test]
    fn finds_the_most_frequent_line_ending() {
        assert_eq!(dominant_eol("a\r\nb\r\nc\n"), "\r\n");
        assert_eq!(dominant_eol("a\nb\r\n"), "\n");
        assert_eq!(dominant_eol("a"), NATIVE_EOL);
    }

    // REQ-95
    #[test]
    fn keeps_line_ending_and_final_newline() {
        assert_eq!(apply_eol("a\nb\nc\n", Some("a\r\nb\r\n"), "\n"), "a\r\nb\r\nc\r\n");
        assert_eq!(apply_eol("a\nb", Some("a\r\nb"), "\n"), "a\r\nb");
        assert_eq!(apply_eol("x\ny\n", None, "\r\n"), "x\r\ny\r\n");
    }

    // REQ-95: con fine riga misti le righe non toccate tengono il loro.
    #[test]
    fn with_mixed_endings_untouched_lines_stay_identical() {
        let base = "uno\r\ndue\ntre\r\nquattro\r\ncinque\n";
        // Cambiata "tre", aggiunta una riga dopo "quattro", tolta "due".
        let fresh = "uno\nTRE\nquattro\nnuova\ncinque\n";
        assert_eq!(apply_eol(fresh, Some(base), "\n"), "uno\r\nTRE\r\nquattro\r\nnuova\r\ncinque\n");
        let base = "a\nb\r\nc\nd\r\n";
        assert_eq!(apply_eol("a\nb\nc\nd\n", Some(base), "\n"), base);
        assert_eq!(apply_eol("a\nX\nb\nc\nd\n", Some(base), "\n"), "a\nX\nb\r\nc\nd\r\n");
    }

    #[test]
    fn splits_lines_on_every_line_ending() {
        assert_eq!(split_lines("a\r\nb\rc\n"), [("a", "\r\n"), ("b", "\r"), ("c", "\n"), ("", "")]);
    }
}
