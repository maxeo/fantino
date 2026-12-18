//! Righe dell'output di un comando, man mano che arrivano i byte. Si guardano solo i byte nuovi, così una riga molto
//! lunga non costa più del suo testo; oltre `LONG_LINE` caratteri la riga arriva a pezzi che finiscono con «…».

/// Caratteri al massimo in una riga mostrata.
pub const LONG_LINE: usize = 10_000;
/// Segno della riga che continua nel pezzo successivo.
const MORE: char = '…';

#[derive(Default)]
pub struct Splitter {
    buf: Vec<u8>,
    /// Byte di `buf` già cercati senza trovare il ritorno a capo.
    scanned: usize,
    /// Caratteri dei byte già cercati, per sapere quando la riga è troppo lunga senza ricontarli.
    chars: usize,
}

impl Splitter {
    /// Aggiunge i byte arrivati e passa a `line` le righe complete, senza `\r\n`.
    pub fn push(&mut self, bytes: &[u8], mut line: impl FnMut(&str)) {
        self.buf.extend_from_slice(bytes);
        let mut start = 0;
        let mut i = self.scanned;
        while i < self.buf.len() {
            let b = self.buf[i];
            if b == b'\n' {
                emit(&self.buf[start..i], &mut line);
                start = i + 1;
                self.chars = 0;
            } else if b & 0xC0 != 0x80 {
                // Inizio di un carattere: oltre il massimo la riga si spezza prima di questo.
                if self.chars == LONG_LINE {
                    piece(&self.buf[start..i], &mut line);
                    start = i;
                    self.chars = 0;
                }
                self.chars += 1;
            }
            i += 1;
        }
        self.buf.drain(..start);
        self.scanned = self.buf.len();
    }

    /// Fine dell'output: passa l'ultima riga, se non finiva con il ritorno a capo.
    pub fn finish(&mut self, mut line: impl FnMut(&str)) {
        if !self.buf.is_empty() {
            emit(&self.buf, &mut line);
        }
        *self = Splitter::default();
    }
}

fn emit(bytes: &[u8], line: &mut impl FnMut(&str)) {
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    line(&String::from_utf8_lossy(bytes));
}

fn piece(bytes: &[u8], line: &mut impl FnMut(&str)) {
    let mut text = String::from_utf8_lossy(bytes).into_owned();
    text.push(MORE);
    line(&text);
}
