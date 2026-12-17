//! Stringhe internate: ogni nome dell'indice è salvato una volta sola in un unico buffer e indicato con un numero.
//! Costa la lunghezza del testo più 12 byte per stringa, contro i circa 70 di una mappa di `String`.

/// Numero di una stringa internata; 0 è la stringa vuota.
pub(crate) type Sym = u32;

#[derive(Debug, Clone)]
pub(crate) struct Interner {
    buf: String,
    /// Inizio di ogni stringa in `buf`; la fine è l'inizio della successiva.
    starts: Vec<u32>,
    /// Tabella a indirizzamento aperto: numero della stringa + 1, 0 se vuota.
    table: Vec<u32>,
}

/// FNV-1a: veloce e senza dipendenze; le collisioni si risolvono confrontando il testo.
pub(crate) fn hash(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

impl Default for Interner {
    fn default() -> Self {
        let mut i = Interner { buf: String::new(), starts: vec![0, 0], table: vec![0; 64] };
        // La stringa vuota è sempre la numero 0.
        let slot = i.slot("");
        i.table[slot] = 1;
        i
    }
}

impl Interner {
    pub fn len(&self) -> usize {
        self.starts.len() - 1
    }

    pub fn get(&self, s: Sym) -> &str {
        let i = s as usize;
        &self.buf[self.starts[i] as usize..self.starts[i + 1] as usize]
    }

    fn slot(&self, s: &str) -> usize {
        let mask = self.table.len() - 1;
        let mut i = hash(s) as usize & mask;
        loop {
            match self.table[i] {
                0 => return i,
                n if self.get(n - 1) == s => return i,
                _ => i = (i + 1) & mask,
            }
        }
    }

    /// Numero di `s`, se è già internata.
    pub fn find(&self, s: &str) -> Option<Sym> {
        match self.table[self.slot(s)] {
            0 => None,
            n => Some(n - 1),
        }
    }

    pub fn intern(&mut self, s: &str) -> Sym {
        let slot = self.slot(s);
        if self.table[slot] != 0 {
            return self.table[slot] - 1;
        }
        let id = self.len() as u32;
        self.buf.push_str(s);
        self.starts.push(self.buf.len() as u32);
        self.table[slot] = id + 1;
        if self.len() * 2 > self.table.len() {
            self.grow();
        }
        id
    }

    fn grow(&mut self) {
        self.table = vec![0; self.table.len() * 2];
        for id in 0..self.len() {
            let slot = self.slot(self.get(id as u32));
            self.table[slot] = id as u32 + 1;
        }
    }

    /// Byte occupati.
    pub fn heap(&self) -> usize {
        self.buf.capacity() + self.starts.capacity() * 4 + self.table.capacity() * 4
    }

    pub fn strings(&self) -> impl Iterator<Item = &str> {
        (0..self.len()).map(|i| self.get(i as u32))
    }

    pub fn shrink(&mut self) {
        self.buf.shrink_to_fit();
        self.starts.shrink_to_fit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interns_and_finds_again() {
        let mut i = Interner::default();
        assert_eq!(i.find(""), Some(0));
        let a = i.intern("Ordine");
        let b = i.intern("Cliente");
        assert_eq!(i.intern("Ordine"), a);
        for n in 0..1000 {
            i.intern(&format!("Nome{n}"));
        }
        assert_eq!(i.get(a), "Ordine");
        assert_eq!(i.get(b), "Cliente");
        assert_eq!(i.find("Nome999").map(|s| i.get(s)), Some("Nome999"));
        assert_eq!(i.find("Assente"), None);
    }
}
