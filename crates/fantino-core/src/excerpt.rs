//! Riga mostrata di un risultato, nella ricerca nei file (REQ-145) e nella tabella della navigazione (REQ-564): senza
//! spazi ai lati, tagliata a `MAX_TEXT` caratteri, con la parte trovata.

/// Caratteri mostrati al più di una riga.
pub(crate) const MAX_TEXT: usize = 300;
/// Caratteri lasciati prima della parte trovata quando la riga va tagliata per mostrarla.
pub(crate) const CONTEXT: usize = 30;

/// Prima riga non vuota di `block`, senza spazi ai lati, e parte trovata `found` (byte di `block`) dentro di essa.
/// Una riga lunga si taglia a `MAX_TEXT` caratteri; se la parte trovata resterebbe fuori, la riga mostrata parte poco
/// prima di essa, preceduta da «…».
pub(crate) fn excerpt(block: &str, found: Option<std::ops::Range<usize>>) -> (String, Option<[usize; 2]>) {
    let mut offset = 0;
    let mut first = ("", 0);
    for line in block.split_inclusive('\n') {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            first = (trimmed, offset + line.len() - line.trim_start().len());
            break;
        }
        offset += line.len();
    }
    let (line, start) = first;
    // Parte trovata in caratteri della riga, se cade almeno in parte su di essa.
    let chars = |byte: usize| line[..byte].chars().count();
    let part = found
        .map(|f| (f.start.clamp(start, start + line.len()) - start, f.end.clamp(start, start + line.len()) - start))
        .filter(|&(a, b)| a < b && line.is_char_boundary(a) && line.is_char_boundary(b))
        .map(|(a, b)| (chars(a), chars(b)));
    let skip = skip_for(part);
    shown(line.chars().skip(skip), skip, part)
}

/// Caratteri da saltare all'inizio della riga perché la parte trovata `part`, in caratteri, resti visibile.
pub(crate) fn skip_for(part: Option<(usize, usize)>) -> usize {
    match part {
        Some((a, b)) if b > MAX_TEXT && a > CONTEXT => a - CONTEXT,
        _ => 0,
    }
}

/// Testo mostrato di una riga senza spazi ai lati, dato da `rest` a partire dal carattere `skip`, e parte trovata
/// `part` in caratteri della riga: legge al più `MAX_TEXT` caratteri, anche da una riga lunghissima.
pub(crate) fn shown(rest: impl Iterator<Item = char>, skip: usize, part: Option<(usize, usize)>) -> (String, Option<[usize; 2]>) {
    let mut text = String::new();
    if skip > 0 {
        text.push('…');
    }
    let room = MAX_TEXT - usize::from(skip > 0);
    text.extend(rest.take(room));
    let mark = part.and_then(|(a, b)| {
        let shift = usize::from(skip > 0);
        let (a, b) = (a - skip + shift, (b - skip).min(room) + shift);
        let utf16 = |n: usize| text.chars().take(n).map(char::len_utf16).sum::<usize>();
        (a < b).then(|| [utf16(a), utf16(b)])
    });
    (text, mark)
}
