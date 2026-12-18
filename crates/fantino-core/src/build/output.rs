//! Output di un pannello per un progetto: le ultime righe, fino a un massimo (REQ-330).
use serde::Serialize;
use std::collections::VecDeque;

/// Righe tenute per pannello e progetto.
pub const MAX_LINES: usize = 50_000;

pub struct Output {
    lines: VecDeque<String>,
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
}

impl Default for Output {
    fn default() -> Output {
        Output::with_max(MAX_LINES)
    }
}

impl Output {
    pub fn with_max(max: usize) -> Output {
        Output { lines: VecDeque::new(), dropped: 0, trimmed: 0, max }
    }

    pub fn push(&mut self, line: String) {
        self.lines.push_back(line);
        if self.lines.len() > self.max {
            self.lines.pop_front();
            self.dropped += 1;
            self.trimmed += 1;
        }
    }

    /// Numero della riga dopo l'ultima.
    pub fn end(&self) -> usize {
        self.dropped + self.lines.len()
    }

    /// «Pulisci»: le righe mostrate spariscono; quelle che arrivano dopo si aggiungono.
    pub fn clear(&mut self) {
        self.dropped += self.lines.len();
        self.lines.clear();
        self.trimmed = 0;
    }

    /// Righe dal numero `from` in poi, o dalla prima ancora tenuta.
    pub fn since(&self, from: usize) -> Lines {
        self.since_limited(from, usize::MAX)
    }

    /// Come `since`, ma con al massimo `bytes` di testo circa e, se `bytes` non è zero, almeno una riga se ce n'è: un
    /// pacchetto per la finestra non deve essere troppo grande (REQ-413).
    pub fn since_limited(&self, from: usize, bytes: usize) -> Lines {
        let start = from.max(self.dropped);
        let mut left = bytes;
        let lines = self
            .lines
            .iter()
            .skip(start - self.dropped)
            .enumerate()
            .take_while(|(i, l)| {
                let size = l.len() + 8;
                let fits = (*i == 0 && bytes > 0) || size <= left;
                left = left.saturating_sub(size);
                fits
            })
            .map(|(_, l)| l.clone())
            .collect();
        Lines { start, lines, trimmed: self.trimmed }
    }
}
