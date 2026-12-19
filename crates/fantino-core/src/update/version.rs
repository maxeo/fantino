//! Versioni di Fantino con le regole del versionamento semantico: `0.0.2` viene dopo `0.0.2-alpha.3`, che viene dopo
//! `0.0.2-alpha.2` (REQ-421).
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Number(u64),
    Text(String),
}

impl Ord for Part {
    /// I numeri vengono prima dei testi, come nel versionamento semantico.
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Part::Number(a), Part::Number(b)) => a.cmp(b),
            (Part::Number(_), Part::Text(_)) => Ordering::Less,
            (Part::Text(_), Part::Number(_)) => Ordering::Greater,
            (Part::Text(a), Part::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Part {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Una versione `X.Y.Z` con un suffisso facoltativo, come `-alpha.3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    suffix: Vec<Part>,
}

impl Version {
    /// Legge `0.0.2`, `v0.0.2-alpha.3` o `0.0.2+abc` (le informazioni dopo `+` non contano); `None` se non è valida.
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let text = text.split('+').next()?;
        let (core, suffix) = match text.split_once('-') {
            Some((core, suffix)) => (core, Some(suffix)),
            None => (text, None),
        };
        let mut numbers = [0; 3];
        let mut parts = core.split('.');
        for n in &mut numbers {
            *n = number(parts.next()?)?;
        }
        if parts.next().is_some() {
            return None;
        }
        let suffix = match suffix {
            None => vec![],
            Some(s) => s
                .split('.')
                .map(|p| match number(p) {
                    Some(n) => Some(Part::Number(n)),
                    None if !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => Some(Part::Text(p.into())),
                    None => None,
                })
                .collect::<Option<Vec<_>>>()?,
        };
        Some(Version { numbers, suffix })
    }

    /// Vero per le versioni senza suffisso, le sole del canale «Stabile» (REQ-420).
    pub fn stable(&self) -> bool {
        self.suffix.is_empty()
    }
}

fn number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers.cmp(&other.numbers).then_with(|| match (self.suffix.is_empty(), other.suffix.is_empty()) {
            (true, true) => Ordering::Equal,
            // Una versione con suffisso viene prima della stessa senza.
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.suffix.cmp(&other.suffix),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
