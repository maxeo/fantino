//! Output di un pannello per un progetto: le ultime righe, fino a un massimo (REQ-330).
use serde::Serialize;
use std::collections::VecDeque;

/// Righe tenute per pannello e progetto.
pub const MAX_LINES: usize = 50_000;
/// Aspetto di una riga: testo normale, errore in rosso (REQ-354, REQ-360), messaggio per il debugger in grigio (REQ-366).
pub const NORMAL: u8 = 0;
pub const ERROR: u8 = 1;
pub const DEBUG: u8 = 2;

pub struct Output {
    lines: VecDeque<String>,
    styles: VecDeque<u8>,
    /// Righe tolte dall'inizio, perché oltre il massimo o con «Pulisci».
    dropped: usize,
    /// Righe tolte perché oltre il massimo, da dire nella prima riga.
    trimmed: usize,
    max: usize,
}

/// Righe da un certo punto in poi, per l'interfaccia. `start` è il numero della prima riga dall'inizio dell'output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lines {
    pub start: usize,
    pub lines: Vec<String>,
    /// Righe tolte perché oltre il massimo.
    pub trimmed: usize,
    /// Aspetto di ogni riga; vuoto se sono tutte normali.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<u8>,
}

impl Default for Output {
    fn default() -> Output {
        Output::with_max(MAX_LINES)
    }
}

impl Output {
    pub fn with_max(max: usize) -> Output {
        Output { lines: VecDeque::new(), styles: VecDeque::new(), dropped: 0, trimmed: 0, max }
    }

    pub fn push(&mut self, line: String) {
        self.push_styled(line, NORMAL);
    }

    pub fn push_styled(&mut self, line: String, style: u8) {
        self.lines.push_back(line);
        self.styles.push_back(style);
        if self.lines.len() > self.max {
            self.lines.pop_front();
            self.styles.pop_front();
            self.dropped += 1;
            self.trimmed += 1;
        }
    }

    /// Numero della riga dopo l'ultima.
    pub fn end(&self) -> usize {
        self.dropped + self.lines.len()
    }

    /// Righe ancora nel pannello.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// «Pulisci»: le righe mostrate spariscono; quelle che arrivano dopo si aggiungono.
    pub fn clear(&mut self) {
        self.dropped += self.lines.len();
        self.lines.clear();
        self.styles.clear();
        self.trimmed = 0;
    }

    /// Righe dal numero `from` in poi, o dalla prima ancora tenuta.
    pub fn since(&self, from: usize) -> Lines {
        self.since_limited(from, usize::MAX)
    }

    /// Come `since`, entro `bytes` di testo JSON, comprese virgolette, virgole, sequenze di escape e aspetto della riga
    /// (REQ-413).
    pub fn since_limited(&self, from: usize, bytes: usize) -> Lines {
        let start = from.max(self.dropped);
        let mut left = bytes;
        let lines: Vec<String> = self.lines.iter().skip(start - self.dropped).take_while(|line| {
            let size = 5 + line.bytes().map(|b| match b {
                b'"' | b'\\' | b'\n' | b'\r' | b'\t' | 8 | 12 => 2,
                0..=31 => 6,
                _ => 1,
            }).sum::<usize>();
            if size > left { return false; }
            left -= size;
            true
        }).cloned().collect();
        let styles: Vec<u8> = self.styles.iter().skip(start - self.dropped).take(lines.len()).copied().collect();
        let styles = if styles.iter().all(|s| *s == NORMAL) { Vec::new() } else { styles };
        Lines { start, lines, trimmed: self.trimmed, styles }
    }

    /// Come `since_limited`, ma avanza sempre: se la prima riga non sta nel limite arriva da sola, tagliata con «…»
    /// (REQ-413). Chi chiede le pagine una dopo l'altra arriva così sempre alla fine.
    pub fn page(&self, from: usize, bytes: usize) -> Lines {
        let mut lines = self.since_limited(from, bytes);
        if !lines.lines.is_empty() || lines.start >= self.end() {
            return lines;
        }
        let at = lines.start - self.dropped;
        let (line, style) = (&self.lines[at], self.styles[at]);
        // Ogni carattere vale al massimo 6 byte di JSON con l'escape, più virgolette e virgola.
        let keep = (bytes.saturating_sub(16) / 6).max(1);
        let cut: String = line.chars().take(keep).chain(std::iter::once('…')).collect();
        lines.lines.push(cut);
        lines.styles = if style == NORMAL { Vec::new() } else { vec![style] };
        lines
    }
}
