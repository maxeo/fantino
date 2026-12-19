//! Errori e avvisi nella risposta di `compila` e `avvia` (REQ-399, REQ-401): tutti gli errori e i primi 200 avvisi,
//! con il totale, ognuno con file, riga, colonna, codice, messaggio e progetto .NET.
use crate::build::diagnostic::Diagnostic;
use serde::Serialize;

/// Avvisi al massimo nella risposta.
pub const MAX_WARNINGS: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    /// Percorso completo del file, se l'errore ne indica uno.
    pub file: Option<String>,
    pub riga: Option<u32>,
    pub colonna: Option<u32>,
    pub codice: String,
    pub messaggio: String,
    /// Progetto .NET che lo segnala.
    pub progetto: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Problems {
    pub errori: Vec<Problem>,
    pub avvisi: Vec<Problem>,
    pub totale_errori: usize,
    pub totale_avvisi: usize,
    /// Le righe degli errori e degli avvisi per la risposta leggibile; l'interfaccia non lo ripete nei dati.
    pub testo: String,
}

fn problem(d: &Diagnostic) -> Problem {
    Problem { file: d.file.clone(), riga: d.line, colonna: d.column, codice: d.code.clone(), messaggio: d.message.clone(), progetto: d.project.clone() }
}

/// Una riga come la scrive MSBuild: `file(riga,colonna): error CODICE: messaggio [progetto]`.
fn line(p: &Problem, error: bool) -> String {
    let place = match (&p.file, p.riga, p.colonna) {
        (Some(f), Some(r), Some(c)) => format!("{f}({r},{c})"),
        (Some(f), Some(r), None) => format!("{f}({r})"),
        (Some(f), _, _) => f.clone(),
        (None, _, _) => p.progetto.clone().unwrap_or_default(),
    };
    let kind = if error { "error" } else { "warning" };
    let code = if p.codice.is_empty() { String::new() } else { format!(" {}", p.codice) };
    let project = p.progetto.as_deref().filter(|_| p.file.is_some()).map(|n| format!(" [{n}]")).unwrap_or_default();
    format!("{place}: {kind}{code}: {}{project}", p.messaggio)
}

/// Errori e avvisi di una compilazione, nell'ordine in cui la compilazione li scrive.
pub fn problems(all: &[Diagnostic]) -> Problems {
    let errori: Vec<Problem> = all.iter().filter(|d| d.error).map(problem).collect();
    let warnings = all.iter().filter(|d| !d.error);
    let totale_avvisi = warnings.clone().count();
    let avvisi: Vec<Problem> = warnings.take(MAX_WARNINGS).map(problem).collect();
    let mut out: Vec<String> = Vec::new();
    if !errori.is_empty() {
        out.push(format!("Errori ({}):", errori.len()));
        out.extend(errori.iter().map(|p| line(p, true)));
    }
    if !avvisi.is_empty() {
        let shown = if totale_avvisi > avvisi.len() { format!("primi {} di {totale_avvisi}", avvisi.len()) } else { totale_avvisi.to_string() };
        out.push(format!("Avvisi ({shown}):"));
        out.extend(avvisi.iter().map(|p| line(p, false)));
    }
    Problems { totale_errori: errori.len(), errori, avvisi, totale_avvisi, testo: out.join("\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostic(error: bool, n: u32) -> Diagnostic {
        Diagnostic {
            error,
            code: format!("CS{n:04}"),
            message: format!("messaggio {n}"),
            file: Some("C:/Officina/App/Program.cs".into()),
            path: Some("App/Program.cs".into()),
            line: Some(n),
            column: Some(5),
            project: Some("App".into()),
            tool: None,
        }
    }

    #[test]
    fn all_errors_and_the_first_200_warnings() {
        let mut all: Vec<Diagnostic> = (1..=250).map(|n| diagnostic(false, n)).collect();
        all.insert(3, diagnostic(true, 999));
        let p = problems(&all);
        assert_eq!((p.errori.len(), p.totale_errori, p.avvisi.len(), p.totale_avvisi), (1, 1, 200, 250));
        assert_eq!(p.avvisi[0].riga, Some(1));
        let lines: Vec<&str> = p.testo.lines().collect();
        assert_eq!(lines[0], "Errori (1):");
        assert_eq!(lines[1], "C:/Officina/App/Program.cs(999,5): error CS0999: messaggio 999 [App]");
        assert_eq!(lines[2], "Avvisi (primi 200 di 250):");
        assert_eq!(lines.len(), 203);
    }

    #[test]
    fn a_problem_without_a_file_names_the_project() {
        let d = Diagnostic { file: None, path: None, line: None, column: None, code: String::new(), ..diagnostic(true, 1) };
        assert_eq!(problems(&[d]).testo, "Errori (1):\nApp: error: messaggio 1");
        assert_eq!(problems(&[]).testo, "");
    }
}
