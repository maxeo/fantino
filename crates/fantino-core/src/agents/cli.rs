//! Riga di comando dei comandi per gli agenti (REQ-382, REQ-383): `fantino <comando> [parametri] [--json]`.
use super::args::{Build, COMMANDS, Diff, Highlight, Launch, Open, Output, Read, Search, Stop, Tour};
use super::place::split_position;
use super::wire::Request;
use crate::startup::absolute;
use serde_json::{Value, json};
use std::{io, path::Path};

#[derive(Debug)]
pub enum Parsed {
    Help(String),
    Version,
    Mcp,
    Run { request: Request, json: bool },
}

const GENERAL: &str = "Uso: fantino <comando> [parametri] [--json]
       fantino [<percorso>]   apre un progetto (cartella o soluzione)

Comandi per gli agenti, verso il Fantino aperto:
  apri       Apre un file a una riga e a una colonna
  evidenzia  Apre un file ed evidenzia delle righe, con una nota
  diff       Mostra le differenze di un file o una modifica proposta
  cerca      Cerca nel progetto
  stato      Dice progetto, file, cursore e selezioni dell'utente
  leggi      Legge un file come lo vede l'utente
  percorso   Mostra un percorso a tappe nel codice
  compila    Compila un progetto aperto e risponde con errori e avvisi
  avvia      Compila e avvia una configurazione di un progetto aperto
  output     Ultime righe dei pannelli «Avvio» e «Compilazione»
  mcp        Avvia il server MCP sullo standard input e output

Gli agenti non modificano file e non fanno commit.
  --json      risposta come oggetto JSON
  --help      aiuto di un comando: fantino <comando> --help
  --versione  versione di Fantino
Codici di uscita: 0 riuscito, 1 non riuscito, 2 Fantino non raggiungibile o comando non valido.
Per aprire una cartella che si chiama come un comando: fantino ./cerca";

/// Aiuto di un comando, in italiano.
pub fn help(command: &str) -> Option<&'static str> {
    Some(match command {
        "apri" => "Uso: fantino apri <file>[:<riga>[:<colonna>]] [--json]
Apre il file nel suo progetto, porta il cursore alla riga e alla colonna e porta Fantino in primo piano.
Se Fantino è chiuso lo apre.",
        "evidenzia" => "Uso: fantino evidenzia <file> <riga>[-<riga fine>] [--nota <testo>] [--json]
Apre il file alla riga e ne colora le righe indicate. Con --nota sopra la prima riga compare la nota.
L'evidenziazione sparisce con Esc o con un'altra evidenziazione nello stesso progetto.",
        "diff" => "Uso: fantino diff <file> [--rif <commit o branch>] [--json]
       fantino diff <file> --proposta <file con il testo>|- [--json]
Mostra le differenze tra l'ultimo commit, o la versione --rif, e il file su disco.
Con --proposta confronta il file su disco con il testo proposto (- lo legge dallo standard input, al massimo 10 MB).
Il file non viene cambiato.",
        "cerca" => "Uso: fantino cerca <testo> [--regex] [--maiuscole] [--parola] [--filtro <modelli>] [--fuori-indice]
                     [--mostra] [--cartella <cartella>] [--json]
Cerca nel progetto della cartella (quella corrente se non indicata) e risponde con file, riga, colonna e
testo, fino a 2000 risultati. --filtro accetta modelli come *.cs;*.razor. Con --mostra apre anche la
ricerca in Fantino.",
        "stato" => "Uso: fantino stato [--json]
Risponde con progetto attivo, file della scheda attiva, cursore, selezioni, schede aperte e percorso a tappe.
Non cambia nulla.",
        "leggi" => "Uso: fantino leggi <file> [--da <riga>] [--a <riga>] [--json]
Risponde con il testo del file come lo vede l'utente: quello della scheda, anche non salvato, o quello su disco.
Un file più grande di 10 MB si legge solo indicando --da e --a.",
        "percorso" => "Uso: fantino percorso <file JSON>|- [--json]
Mostra un percorso a tappe. Il JSON ha un titolo e da 1 a 200 tappe, tutte nello stesso progetto:
  {\"titolo\": \"...\", \"tappe\": [{\"file\": \"src/Ordini.cs\", \"riga\": 10, \"fine\": 14, \"nota\": \"...\"}]}
I file relativi valgono rispetto alla cartella corrente. - legge il JSON dallo standard input.",
        "compila" => "Uso: fantino compila [<percorso>] [--json]
Compila, come «Compila», il progetto aperto in Fantino che contiene il percorso (la cartella corrente se non
indicato), senza cambiare il progetto attivo. Aspetta la fine e risponde con l'esito, la durata, tutti gli errori e
i primi 200 avvisi. Se un programma della cartella di output è aperto non compila.",
        "avvia" => "Uso: fantino avvia [<percorso>] [--configurazione <nome>] [--debugger] [--json]
Compila e avvia, come «Avvia» o con --debugger come «Avvia con debugger», la configurazione indicata o quella
scelta nel progetto aperto che contiene il percorso. Risponde quando l'app è partita, con il PID, o con gli errori.
Se l'app è già aperta non fa nulla. I valori da chiedere a ogni avvio li scrive l'utente in Fantino.",
        "output" => "Uso: fantino output [<percorso>] [--compilazione] [--righe <N>] [--json]
Risponde con le ultime righe del pannello «Avvio» o, con --compilazione, del pannello «Compilazione» (200 se non
indicato, al massimo 5000) e con lo stato dell'app o della compilazione. Non cambia nulla.",
        "mcp" => "Uso: fantino mcp
Server MCP sullo standard input e output (trasporto stdio), con gli strumenti apri, evidenzia, diff, cerca,
stato, leggi, percorso, compila, avvia e output. Va avviato dall'agente.",
        _ => return None,
    })
}

/// Vero se il primo argomento è un comando e non un percorso da aprire (REQ-383).
pub fn is_command(first: &str) -> bool {
    COMMANDS.contains(&first) || matches!(first, "mcp" | "--help" | "-h" | "--versione")
}

fn number(text: &str, what: &str) -> Result<u32, String> {
    text.parse::<u32>().ok().filter(|&n| n > 0).ok_or_else(|| format!("{what} non valida: {text}"))
}

fn args(v: impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// Legge la riga di comando dopo il nome del programma. `input` legge un file indicato o, con «-», lo standard input.
pub fn parse(argv: &[String], cwd: &Path, input: &mut dyn FnMut(&str) -> io::Result<String>) -> Result<Parsed, String> {
    let Some(command) = argv.first().map(String::as_str) else { return Ok(Parsed::Help(GENERAL.into())) };
    match command {
        "--help" | "-h" => return Ok(Parsed::Help(GENERAL.into())),
        "--versione" => return Ok(Parsed::Version),
        _ => {}
    }
    let rest = &argv[1..];
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(Parsed::Help(help(command).unwrap_or(GENERAL).into()));
    }
    if command == "mcp" {
        return if rest.is_empty() { Ok(Parsed::Mcp) } else { Err(format!("mcp non ha parametri: {}", rest.join(" "))) };
    }
    let mut json = false;
    let mut flags: Vec<(&str, Option<&str>)> = Vec::new();
    let mut plain: Vec<&str> = Vec::new();
    const VALUES: [&str; 9] = ["--nota", "--rif", "--proposta", "--filtro", "--da", "--a", "--cartella", "--configurazione", "--righe"];
    let mut i = 0;
    while i < rest.len() {
        let a = rest[i].as_str();
        if a == "--json" {
            json = true;
        } else if VALUES.contains(&a) {
            let v = rest.get(i + 1).ok_or_else(|| format!("{a} vuole un valore"))?;
            flags.push((a, Some(v)));
            i += 1;
        } else if a.starts_with("--") {
            flags.push((a, None));
        } else {
            plain.push(a);
        }
        i += 1;
    }
    let allowed: &[&str] = match command {
        "evidenzia" => &["--nota"],
        "diff" => &["--rif", "--proposta"],
        "cerca" => &["--regex", "--maiuscole", "--parola", "--filtro", "--fuori-indice", "--mostra", "--cartella"],
        "leggi" => &["--da", "--a"],
        "avvia" => &["--configurazione", "--debugger"],
        "output" => &["--compilazione", "--righe"],
        _ => &[],
    };
    if let Some((f, _)) = flags.iter().find(|(f, _)| !allowed.contains(f)) {
        return Err(format!("{command}: parametro sconosciuto {f}"));
    }
    let flag = |name: &str| flags.iter().find(|(f, _)| *f == name).and_then(|(_, v)| *v);
    let has = |name: &str| flags.iter().any(|(f, _)| *f == name);
    let count = |n: usize, usage: &str| if plain.len() == n { Ok(()) } else { Err(format!("Uso: fantino {command} {usage}")) };
    let path = |p: &str| absolute(cwd, Path::new(p)).to_string_lossy().into_owned();
    // Senza percorso vale la cartella da cui è lanciato il comando (REQ-377).
    let place = |usage: &str| if plain.len() <= 1 { Ok(path(plain.first().copied().unwrap_or("."))) } else { Err(format!("Uso: fantino {command} {usage}")) };
    let argomenti = match command {
        "apri" => {
            count(1, "<file>[:<riga>[:<colonna>]]")?;
            let (file, riga, colonna) = split_position(plain[0]);
            args(Open { file: path(&file), riga, colonna })
        }
        "evidenzia" => {
            count(2, "<file> <riga>[-<riga fine>] [--nota <testo>]")?;
            let (first, last) = match plain[1].split_once('-') {
                Some((a, b)) => (number(a, "Riga")?, Some(number(b, "Riga di fine")?)),
                None => (number(plain[1], "Riga")?, None),
            };
            args(Highlight { file: path(plain[0]), riga: first, fine: last, nota: flag("--nota").map(str::to_string) })
        }
        "diff" => {
            count(1, "<file> [--rif <commit o branch>] [--proposta <file>|-]")?;
            let testo = match flag("--proposta") {
                Some(p) => Some(input(if p == "-" { p.to_string() } else { path(p) }.as_str()).map_err(|e| format!("Impossibile leggere la proposta {p}: {e}"))?),
                None => None,
            };
            args(Diff { file: path(plain[0]), rif: flag("--rif").map(str::to_string), testo })
        }
        "cerca" => {
            count(1, "<testo> [opzioni]")?;
            args(Search {
                testo: plain[0].into(),
                regex: has("--regex"),
                maiuscole: has("--maiuscole"),
                parola: has("--parola"),
                filtro: flag("--filtro").map(str::to_string),
                fuori_indice: has("--fuori-indice"),
                mostra: has("--mostra"),
                cartella: path(flag("--cartella").unwrap_or(".")),
            })
        }
        "stato" => {
            count(0, "")?;
            json!({})
        }
        "leggi" => {
            count(1, "<file> [--da <riga>] [--a <riga>]")?;
            let da = flag("--da").map(|v| number(v, "Riga")).transpose()?;
            let a = flag("--a").map(|v| number(v, "Riga")).transpose()?;
            args(Read { file: path(plain[0]), da, a })
        }
        "percorso" => {
            count(1, "<file JSON>|-")?;
            let source = if plain[0] == "-" { "-".to_string() } else { path(plain[0]) };
            let text = input(&source).map_err(|e| format!("Impossibile leggere {}: {e}", plain[0]))?;
            args(tour(&text, cwd)?)
        }
        "compila" => args(Build { percorso: place("[<percorso>]")? }),
        "avvia" => args(Launch {
            percorso: place("[<percorso>] [--configurazione <nome>] [--debugger]")?,
            configurazione: flag("--configurazione").map(str::to_string),
            debugger: has("--debugger"),
        }),
        "output" => args(Output {
            percorso: place("[<percorso>] [--compilazione] [--righe <N>]")?,
            compilazione: has("--compilazione"),
            righe: flag("--righe").map(|v| v.parse::<u32>().ok().filter(|&n| n > 0).ok_or_else(|| format!("--righe non valido: {v}"))).transpose()?,
        }),
        _ => return Err(format!("Comando sconosciuto: {command}")),
    };
    Ok(Parsed::Run { request: Request::new(command, argomenti), json })
}

/// Percorso dal JSON scritto dall'agente; i file relativi valgono rispetto a `cwd`.
pub fn tour(text: &str, cwd: &Path) -> Result<Tour, String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Given {
        titolo: String,
        tappe: Vec<Stop>,
    }
    let g: Given = serde_json::from_str(text).map_err(|e| format!("JSON del percorso non valido: {e}"))?;
    Ok(Tour { titolo: g.titolo, tappe: g.tappe, cartella: cwd.to_string_lossy().into_owned() })
}
