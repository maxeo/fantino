//! Righe dell'output di un comando, man mano che arrivano i byte. Si guardano solo i byte nuovi, così una riga molto
//! lunga non costa più del suo testo. Una riga troppo lunga arriva a pezzi che finiscono con «…»: al massimo
//! `LONG_LINE` caratteri e `PIECE_BYTES` byte del testo mostrato, dove ogni byte non valido in UTF-8 diventa «�».

/// Caratteri al massimo in una riga mostrata.
pub const LONG_LINE: usize = 10_000;
/// Byte al massimo di un pezzo mostrato, «…» compreso.
const PIECE_BYTES: usize = 32 * 1024;
/// Segno della riga che continua nel pezzo successivo.
const MORE: char = '…';

#[derive(Default)]
pub struct Splitter {
    text: String,
    chars: usize,
    /// Fino a tre byte di un carattere UTF-8 a cavallo fra due letture.
    pending: Vec<u8>,
    /// Un ritorno carrello può essere la prima metà di CRLF.
    cr: bool,
}

impl Splitter {
    /// Decodifica solo i byte nuovi e l'eventuale carattere rimasto a metà.
    pub fn push(&mut self, bytes: &[u8], mut line: impl FnMut(&str)) {
        let mut buf = std::mem::take(&mut self.pending);
        let data = if buf.is_empty() { bytes } else {
            buf.extend_from_slice(bytes);
            &buf
        };
        let mut chunks = data.utf8_chunks().peekable();
        while let Some(chunk) = chunks.next() {
            for c in chunk.valid().chars() {
                self.accept(c, &mut line);
            }
            if !chunk.invalid().is_empty() {
                // In fondo alla lettura la sequenza potrebbe essere solo incompleta.
                if chunks.peek().is_none() && std::str::from_utf8(chunk.invalid()).unwrap_err().error_len().is_none() {
                    self.pending.extend_from_slice(chunk.invalid());
                } else {
                    self.accept(char::REPLACEMENT_CHARACTER, &mut line);
                }
            }
        }
    }

    fn accept(&mut self, c: char, line: &mut impl FnMut(&str)) {
        if c == '\n' {
            line(&self.text);
            self.text.clear();
            self.chars = 0;
            self.cr = false;
            return;
        }
        if self.cr {
            self.append('\r', line);
        }
        self.cr = c == '\r';
        if !self.cr {
            self.append(c, line);
        }
    }

    fn append(&mut self, c: char, line: &mut impl FnMut(&str)) {
        if self.chars == LONG_LINE || self.text.len() + c.len_utf8() + MORE.len_utf8() > PIECE_BYTES {
            self.text.push(MORE);
            line(&self.text);
            self.text.clear();
            self.chars = 0;
        }
        self.text.push(c);
        self.chars += 1;
    }

    /// Alla fine dell'output anche una sequenza incompleta vale un «�».
    pub fn finish(&mut self, mut line: impl FnMut(&str)) {
        if !self.pending.is_empty() {
            self.accept(char::REPLACEMENT_CHARACTER, &mut line);
        }
        if !self.text.is_empty() || self.cr {
            line(&self.text);
        }
        *self = Self::default();
    }
}
