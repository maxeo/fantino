//! Messaggi di NuGet nell'output di `dotnet`: si riconoscono dai codici come `NU1301` e dagli indirizzi dei feed, mai
//! dal testo, che dipende dalla lingua dell'SDK (REQ-441, REQ-460); e le richieste dei gestori delle credenziali
//! (REQ-461).
use super::feeds::Feed;
use serde::Serialize;
use std::time::{Duration, Instant};

/// Feed che non risponde o che rifiuta l'accesso (REQ-460).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    /// Nome del feed com'è nella configurazione: alla finestra arriva senza credenziali (REQ-432).
    #[serde(serialize_with = "hidden")]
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
/// nomina il feed, seguita dalle righe che la continuano. Il feed si riconosce sul testo originale, con credenziali e
/// parametri, così due feed che differiscono solo in quelli non si confondono; il motivo è filtrato (REQ-432).
pub fn problems(text: &str, feeds: &[Feed]) -> Vec<Problem> {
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
        let shown = redact(message);
        if let Some(feed) = super::feeds::named_in(feeds, message) {
            let at = match out.iter().position(|(p, _)| p.feed == feed.name) {
                Some(at) => at,
                None => {
                    out.push((Problem { feed: feed.name.clone(), denied: false, reason: shown }, redact(&feed.source)));
                    out.len() - 1
                }
            };
            current = Some((at, code.to_string()));
        } else if let Some((at, c)) = &current && c == code {
            let reason = &mut out[*at].0.reason;
            if !reason.contains(&shown) {
                reason.push(' ');
                reason.push_str(&shown);
            }
        }
    }
    out.into_iter().map(|(mut p, source)| {
        p.denied = denied(&p.reason.replace(&source, ""));
        p
    }).collect()
}

/// Messaggio di un gestore delle credenziali per l'utente, senza il segno che lo precede: la rientranza della riga e
/// il testo, vuoto se il segno è da solo sulla riga.
fn marked(line: &str) -> Option<(&str, &str)> {
    let at = line.find(CREDENTIALS)?;
    Some((indent(line), line[at + CREDENTIALS.len()..].trim()))
}

/// Messaggio di un gestore delle credenziali per l'utente, senza il segno che lo precede.
pub fn credential(line: &str) -> Option<&str> {
    marked(line).map(|(_, t)| t).filter(|t| !t.is_empty())
}

fn indent(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// Le righe che seguono il segno entro questo tempo, con la stessa rientranza, sono il resto dello stesso messaggio:
/// NuGet scrive un messaggio su più righe tutto insieme, e solo la prima ha il segno.
const SAME_MESSAGE: Duration = Duration::from_millis(300);
/// Righe al massimo nel resto di un messaggio.
const MESSAGE_LINES: usize = 30;

/// Cosa cambia nella finestra «NuGet chiede di accedere» (REQ-461).
#[derive(Debug, PartialEq)]
pub enum PromptLine {
    /// Una riga in più del messaggio.
    Text(String),
    /// L'operazione va avanti: la richiesta non vale più.
    End,
}

/// Messaggio in corso: quando è arrivato il segno, con che rientranza, quante righe ha e se è già finito.
struct Message {
    start: Instant,
    indent: String,
    lines: usize,
    closed: bool,
}

/// Richieste dei gestori delle credenziali nell'output di un comando, anche su più righe (REQ-461).
#[derive(Default)]
pub struct Prompts {
    current: Option<Message>,
}

impl Prompts {
    /// Una riga dell'output, arrivata in `now`. Il testo mandato alla finestra non ha credenziali negli indirizzi, ma
    /// gli indirizzi restano utilizzabili (`redact_link`).
    pub fn line(&mut self, line: &str, now: Instant) -> Option<PromptLine> {
        if let Some((indent, text)) = marked(line) {
            self.current = Some(Message { start: now, indent: indent.to_string(), lines: 0, closed: false });
            return Some(text).filter(|t| !t.is_empty()).map(|t| PromptLine::Text(redact_link(t)));
        }
        let m = self.current.as_mut()?;
        let text = line.trim();
        if now.duration_since(m.start) <= SAME_MESSAGE {
            // Righe vuote nel messaggio non contano; un'altra riga dell'output arrivata insieme non ne fa parte e lo
            // chiude, ma non vuol dire che l'operazione sia andata avanti.
            if text.is_empty() {
                return None;
            }
            if !m.closed && indent(line) == m.indent && m.lines < MESSAGE_LINES {
                m.lines += 1;
                return Some(PromptLine::Text(redact_link(text)));
            }
            m.closed = true;
            return None;
        }
        if text.is_empty() {
            return None;
        }
        self.current = None;
        Some(PromptLine::End)
    }

    /// Fine del comando: la richiesta, se c'è, non vale più.
    pub fn finish(&mut self) -> Option<PromptLine> {
        self.current.take().map(|_| PromptLine::End)
    }
}

/// Testo senza le credenziali scritte negli indirizzi: nome utente e password prima di `@` e la parte dopo `?`, che
/// può contenere un token (REQ-432).
pub fn redact(text: &str) -> String {
    clean(text, |_| String::new())
}

/// Come `redact`, ma per un indirizzo che l'utente deve poter aprire, come quello di una richiesta di accesso o di un
/// avviso: della parte dopo `?` e dopo `#` si tolgono solo i parametri che sembrano segreti.
pub fn redact_link(text: &str) -> String {
    clean(text, |tail| {
        let (query, fragment) = tail.split_once('#').map_or((tail, None), |(q, f)| (q, Some(f)));
        let mut out = String::new();
        let query = params(query.strip_prefix('?').unwrap_or(query));
        if !query.is_empty() {
            out.push('?');
            out.push_str(&query);
        }
        // Un frammento può essere un percorso con parametri, come `#/signin?otc=AB12`, o solo parametri.
        let fragment = fragment.map(|f| match f.split_once('?') {
            Some((path, rest)) => {
                let rest = params(rest);
                if rest.is_empty() { path.to_string() } else { format!("{path}?{rest}") }
            }
            None if f.contains('=') => params(f),
            None => f.to_string(),
        });
        if let Some(f) = fragment.filter(|f| !f.is_empty()) {
            out.push('#');
            out.push_str(&f);
        }
        out
    })
}

/// Parametri `nome=valore` separati da `&`, senza quelli segreti.
fn params(part: &str) -> String {
    part.split('&').filter(|p| !p.is_empty() && !secret(p.split('=').next().unwrap_or_default())).collect::<Vec<_>>().join("&")
}

/// Nomi dei parametri che di solito portano un segreto, confrontati interi.
const SECRETS: [&str; 26] = [
    "token", "access_token", "id_token", "refresh_token", "auth_token", "secret", "client_secret", "password", "passwd",
    "pwd", "pass", "key", "apikey", "api_key", "api-key", "sig", "signature", "auth", "authorization", "credential",
    "credentials", "session", "sessionid", "ticket", "x-amz-signature", "x-amz-security-token",
];

/// Il parametro `name` porta di solito un segreto.
fn secret(name: &str) -> bool {
    SECRETS.iter().any(|s| name.eq_ignore_ascii_case(s))
}

/// Toglie nome utente e password dagli indirizzi del testo e passa a `tail` la parte dall'eventuale `?` o `#`.
fn clean(text: &str, tail: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        out.push_str(&rest[..at + 3]);
        rest = &rest[at + 3..];
        // L'autorità, con l'eventuale `utente:password@`, finisce solo alla prima `/`, `?`, `#` o spazio, come in un
        // indirizzo: una password può contenere apostrofi o virgolette.
        let authority = rest.find(|c: char| c.is_whitespace() || matches!(c, '/' | '?' | '#')).unwrap_or(rest.len());
        if let Some(i) = rest[..authority].rfind('@') {
            rest = &rest[i + 1..];
        }
        let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`')).unwrap_or(rest.len());
        let url = &rest[..end];
        match url.find(['?', '#']) {
            Some(q) => {
                out.push_str(&url[..q]);
                out.push_str(&tail(&url[q..]));
            }
            None => out.push_str(url),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Serializza un testo che arriva alla finestra senza credenziali negli indirizzi (REQ-432).
pub fn hidden<S: serde::Serializer>(text: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&redact(text))
}

#[cfg(test)]
#[path = "messages_tests.rs"]
mod tests;
