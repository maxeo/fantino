//! Messaggi di NuGet nell'output di `dotnet`: si riconoscono dai codici come `NU1301` e dagli indirizzi dei feed, mai
//! dal testo, che dipende dalla lingua dell'SDK (REQ-441, REQ-460); e le richieste dei gestori delle credenziali
//! (REQ-461).
use super::feeds::Feed;
use serde::Serialize;
use std::time::{Duration, Instant};

/// Feed che non risponde o che rifiuta l'accesso (REQ-460).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    pub feed: String,
    pub denied: bool,
    pub reason: String,
}

/// Codici di NuGet di un feed che non si carica: errore, o avviso con `--ignore-failed-sources`.
const UNREACHABLE: [&str; 3] = ["NU1301", "NU1801", "NU1900"];
/// Segno con cui i gestori delle credenziali scrivono i messaggi per l'utente, per esempio l'accesso con un codice.
const CREDENTIALS: &str = "[CredentialProvider]";

/// Errore o avviso nel formato di MSBuild e NuGet: `<file> : error NU1101: <testo>`, `error: <testo>`. Restituisce se
/// è un errore, il codice (vuoto se manca) e il testo, senza il progetto che MSBuild aggiunge in fondo.
pub fn coded(line: &str) -> Option<(bool, &str, &str)> {
    // Vale la prima parola trovata: il testo di un avviso può contenere «error».
    let (_, error, code, text) = [("error", true), ("warning", false)].into_iter().filter_map(|(word, error)| {
        let (at, code, text) = find(line, word)?;
        Some((at, error, code, text))
    }).min_by_key(|c| c.0)?;
    let text = text.trim();
    let text = match text.rfind(" [") {
        Some(i) if text.ends_with(']') => text[..i].trim_end(),
        _ => text,
    };
    Some((error, code, text))
}

/// Prima `word` all'inizio o dopo i due punti, seguita da un codice e dai due punti o solo dai due punti.
fn find<'a>(line: &'a str, word: &str) -> Option<(usize, &'a str, &'a str)> {
    let mut from = 0;
    while let Some(i) = line[from..].find(word) {
        let at = from + i;
        from = at + word.len();
        let before = line[..at].trim_end();
        if !(before.is_empty() || before.ends_with(':')) {
            continue;
        }
        let rest = line[from..].trim_start();
        if let Some(text) = rest.strip_prefix(':') {
            return Some((at, "", text));
        }
        let n = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        if n > 0 && rest[..n].bytes().any(|b| b.is_ascii_digit()) && let Some(text) = rest[n..].strip_prefix(':') {
            return Some((at, &rest[..n], text));
        }
    }
    None
}

/// Primo errore scritto da NuGet o da MSBuild, per il riquadro di avviso (REQ-441): codice e testo.
pub fn first_error(text: &str) -> Option<(String, String)> {
    text.lines().filter_map(coded).find(|(error, _, t)| *error && !t.is_empty()).map(|(_, code, t)| (code.to_string(), t.to_string()))
}

/// Il testo contiene il codice HTTP 401 o 403 come numero a sé.
fn denied(text: &str) -> bool {
    let b = text.as_bytes();
    ["401", "403"].iter().any(|code| {
        text.match_indices(code).any(|(i, _)| {
            let digit = |j: Option<&u8>| j.is_some_and(u8::is_ascii_digit);
            !digit(i.checked_sub(1).and_then(|j| b.get(j))) && !digit(b.get(i + 3)) && b.get(i.wrapping_sub(1)) != Some(&b':')
        })
    })
}

/// Feed che non rispondono o rifiutano l'accesso, dai messaggi di NuGet: una riga con il codice o con `error:` che
/// nomina il feed, seguita dalle righe che la continuano.
pub fn problems(text: &str, feeds: &[Feed]) -> Vec<Problem> {
    let text = redact(text);
    let mut out: Vec<(Problem, String)> = vec![];
    // Problema in corso e codice delle sue righe.
    let mut current: Option<(usize, String)> = None;
    for line in text.lines() {
        let Some((_, code, message)) = coded(line) else {
            current = None;
            continue;
        };
        if !code.is_empty() && !UNREACHABLE.contains(&code) {
            current = None;
            continue;
        }
        if let Some(feed) = super::feeds::named_in(feeds, message) {
            let at = match out.iter().position(|(p, _)| p.feed == feed.name) {
                Some(at) => at,
                None => {
                    out.push((Problem { feed: feed.name.clone(), denied: false, reason: message.to_string() }, redact(&feed.source)));
                    out.len() - 1
                }
            };
            current = Some((at, code.to_string()));
        } else if let Some((at, c)) = &current && c == code {
            let reason = &mut out[*at].0.reason;
            if !reason.contains(message) {
                reason.push(' ');
                reason.push_str(message);
            }
        }
    }
    out.into_iter().map(|(mut p, source)| {
        p.denied = denied(&p.reason.replace(&source, ""));
        p
    }).collect()
}

/// Messaggio di un gestore delle credenziali per l'utente, senza il segno che lo precede.
pub fn credential(line: &str) -> Option<&str> {
    let at = line.find(CREDENTIALS)?;
    Some(line[at + CREDENTIALS.len()..].trim()).filter(|t| !t.is_empty())
}

/// Le righe che seguono il segno entro questo tempo sono il resto dello stesso messaggio: NuGet scrive un messaggio su
/// più righe tutto insieme, e solo la prima ha il segno.
const SAME_MESSAGE: Duration = Duration::from_millis(300);

/// Cosa cambia nella finestra «NuGet chiede di accedere» (REQ-461).
#[derive(Debug, PartialEq)]
pub enum PromptLine {
    /// Una riga in più del messaggio.
    Text(String),
    /// L'operazione va avanti: la richiesta non vale più.
    End,
}

/// Richieste dei gestori delle credenziali nell'output di un comando, anche su più righe (REQ-461).
#[derive(Default)]
pub struct Prompts {
    /// Ora dell'ultima riga del messaggio in corso.
    last: Option<Instant>,
}

impl Prompts {
    /// Una riga dell'output, arrivata in `now`.
    pub fn line(&mut self, line: &str, now: Instant) -> Option<PromptLine> {
        if let Some(m) = credential(line) {
            self.last = Some(now);
            return Some(PromptLine::Text(m.to_string()));
        }
        let last = self.last?;
        if now.duration_since(last) <= SAME_MESSAGE {
            self.last = Some(now);
            return Some(line.trim()).filter(|l| !l.is_empty()).map(|l| PromptLine::Text(l.to_string()));
        }
        if line.trim().is_empty() {
            return None;
        }
        self.last = None;
        Some(PromptLine::End)
    }

    /// Fine del comando: la richiesta, se c'è, non vale più.
    pub fn finish(&mut self) -> Option<PromptLine> {
        self.last.take().map(|_| PromptLine::End)
    }
}

/// Testo senza le credenziali scritte negli indirizzi: nome utente e password prima di `@` e la parte dopo `?`, che
/// può contenere un token (REQ-432).
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        out.push_str(&rest[..at + 3]);
        rest = &rest[at + 3..];
        let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`')).unwrap_or(rest.len());
        let url = &rest[..end];
        let host_end = url.find(['/', '?', '#']).unwrap_or(url.len());
        let url = match url[..host_end].rfind('@') {
            Some(i) => &url[i + 1..],
            None => url,
        };
        out.push_str(url.find('?').map_or(url, |q| &url[..q]));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "messages_tests.rs"]
mod tests;
