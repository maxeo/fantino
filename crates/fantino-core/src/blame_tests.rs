use super::*;
use std::fs::{create_dir_all, remove_dir_all, write};
use std::path::PathBuf;

fn repo(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fantino-blame-{name}-{}", std::process::id()));
    let _ = remove_dir_all(&d);
    create_dir_all(d.join("src")).unwrap();
    d
}

fn run(d: &Path, args: &[&str]) {
    git::git(d, args).unwrap();
}

fn commit(d: &Path, who: &str, message: &str) {
    let name = format!("user.name={who}");
    run(d, &["-c", &name, "-c", "user.email=prova@example.invalid", "commit", "-qm", message]);
}

fn crlf() -> Format {
    Format { encoding: "utf-8".into(), bom: false, eol: "\r\n".into() }
}

fn authors(b: &Blame) -> Vec<Option<&str>> {
    b.lines.iter().map(|l| l.map(|i| b.commits[i as usize].author.as_str())).collect()
}

/// REQ-130, REQ-131, REQ-133: autore per riga, messaggio completo, righe non committate; primo commit senza genitore,
/// file con CRLF e nome con spazi e accenti.
#[test]
fn annota_le_righe_anche_con_testo_non_salvato() {
    let d = repo("righe");
    run(&d, &["init", "-q"]);
    run(&d, &["config", "core.autocrlf", "false"]);
    let rel = "src/Perché ordini.cs";
    write(d.join(rel), "class Ordini\r\n{\r\n    int conta;\r\n}\r\n").unwrap();
    run(&d, &["add", "."]);
    commit(&d, "Anna Rossi", "Prima stesura\n\nCon una seconda riga nel messaggio.");
    write(d.join(rel), "class Ordini\r\n{\r\n    int totale;\r\n}\r\n").unwrap();
    run(&d, &["add", "."]);
    commit(&d, "Bruno Verdi", "Rinominato il contatore");

    // Testo della scheda con le righe separate da `\n`, come nell'editor, e una riga scritta e non salvata.
    let b = blame(&d, rel, "class Ordini\n{\n    int totale;\n    int nuovo;\n}\n", &crlf()).unwrap();
    assert_eq!(authors(&b), [Some("Anna Rossi"), Some("Anna Rossi"), Some("Bruno Verdi"), None, Some("Anna Rossi")]);
    let first = &b.commits[b.lines[0].unwrap() as usize];
    assert_eq!(first.message, "Prima stesura\n\nCon una seconda riga nel messaggio.");
    assert!(first.time > 1_600_000_000);
    assert_eq!(first.hash.len(), 40);
    // Il commit di una riga ha un solo elemento anche se compare più volte.
    assert_eq!(b.commits.len(), 2);

    // REQ-132: il primo commit non ha genitore e i suoi file risultano tutti nuovi.
    let files = commit_files(&d, &first.hash).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!((files[0].path.as_str(), files[0].kind, files[0].added), (rel, Kind::Added, Some(4)));
    let (before, after) = commit_texts(&d, &first.hash, &files[0]).unwrap();
    assert_eq!(before, "");
    assert!(after.contains("int conta;"));
    let second = &b.commits[b.lines[2].unwrap() as usize];
    let files = commit_files(&d, &second.hash).unwrap();
    assert_eq!((files[0].kind, files[0].added, files[0].removed), (Kind::Modified, Some(1), Some(1)));
    let (before, after) = commit_texts(&d, &second.hash, &files[0]).unwrap();
    assert!(before.contains("conta") && after.contains("totale"));
    let _ = remove_dir_all(&d);
}

/// REQ-134: file nuovo, ignorato, progetto senza Git; il file rinominato e non ancora committato segue il vecchio nome.
#[test]
fn distingue_i_file_senza_blame() {
    let d = repo("stato");
    assert_eq!(state(&d, "src/a.cs"), State::NotRepo);
    run(&d, &["init", "-q"]);
    write(d.join(".gitignore"), "*.log\n").unwrap();
    write(d.join("src/vecchio [1].cs"), "uno\ndue\n").unwrap();
    run(&d, &["add", "."]);
    commit(&d, "Carla Neri", "Base");
    write(d.join("src/nuovo.cs"), "x\n").unwrap();
    write(d.join("src/note.log"), "x\n").unwrap();
    assert_eq!(state(&d, "src/vecchio [1].cs"), State::Ready);
    assert_eq!(state(&d, "src/nuovo.cs"), State::Untracked);
    assert_eq!(state(&d, "src/note.log"), State::Untracked);
    // Un nome con parentesi quadre è un percorso, non un modello che trova altri file.
    write(d.join("src/vecchio 1.cs"), "x\n").unwrap();
    assert_eq!(state(&d, "src/vecchio 1.cs"), State::Untracked);
    assert!(blame(&d, "src/nuovo.cs", "x\n", &crlf()).is_err());

    run(&d, &["mv", "src/vecchio [1].cs", "src/rinominato.cs"]);
    assert_eq!(state(&d, "src/rinominato.cs"), State::Ready);
    let b = blame(&d, "src/rinominato.cs", "uno\ndue\n", &Format { eol: "\n".into(), ..crlf() }).unwrap();
    assert_eq!(authors(&b), [Some("Carla Neri"), Some("Carla Neri")]);
    // I percorsi fuori dal progetto non arrivano a git.
    assert_eq!(state(&d, "../altro.cs"), State::Untracked);
    let _ = remove_dir_all(&d);
}

/// Il codice del commit non può diventare un'opzione di git.
#[test]
fn rifiuta_codici_non_validi() {
    let d = repo("codici");
    for bad in ["--output=x", "HEAD", "abc;rm", "-1234567", "12345", ""] {
        assert!(commit_files(&d, bad).is_err(), "{bad}");
    }
    let _ = remove_dir_all(&d);
}

#[test]
fn legge_il_blame_incrementale() {
    let zero = "0".repeat(40);
    let a = "a".repeat(40);
    let out = format!(
        "{a} 1 1 2\nauthor Dario Blu\nauthor-time 1700000000\nsummary x 1 2 3\nfilename f\n{zero} 3 3 1\nauthor Not Committed Yet\nfilename f\n{a} 4 4 1\nfilename f\n"
    );
    let (commits, lines) = parse(out.as_bytes());
    assert_eq!(commits.len(), 1);
    assert_eq!((commits[0].author.as_str(), commits[0].time), ("Dario Blu", 1_700_000_000));
    assert_eq!(lines, [Some(0), Some(0), None, Some(0)]);
}

#[test]
fn sottocartella_nome_con_trattino_e_autocrlf() {
    let d = repo("sotto");
    run(&d, &["init", "-q"]);
    run(&d, &["config", "core.autocrlf", "true"]);
    let root = d.join("src");
    let name = "-città e note.txt";
    write(root.join(name), b"citt\xe0\r\ndue\r\n").unwrap();
    run(&d, &["add", "."]);
    commit(&d, "A", "Base");
    let format = Format { encoding: "windows-1252".into(), ..crlf() };
    let b = blame(&root, name, "città\ndue\n", &format).unwrap();
    assert_eq!(authors(&b), [Some("A"), Some("A")]);
    let hash = &b.commits[0].hash;
    let files = commit_files(&root, hash).unwrap();
    assert_eq!(files[0].path, name);
    assert_eq!(commit_texts(&root, hash, &files[0]).unwrap().1, "città\ndue\n");
    let _ = remove_dir_all(&d);
}

#[test]
fn confronto_di_un_merge_rispetto_al_primo_genitore() {
    let d = repo("merge");
    run(&d, &["init", "-q"]);
    run(&d, &["config", "user.name", "A"]);
    run(&d, &["config", "user.email", "prova@example.invalid"]);
    write(d.join("base"), "base").unwrap();
    run(&d, &["add", "."]);
    commit(&d, "A", "Base");
    run(&d, &["checkout", "-qb", "ramo"]);
    write(d.join("src/nuovo"), "uno").unwrap();
    run(&d, &["add", "."]);
    commit(&d, "B", "Aggiunta");
    run(&d, &["checkout", "-q", "-"]);
    run(&d, &["merge", "--no-ff", "-qm", "Unione", "ramo"]);
    let id = String::from_utf8(git::git(&d, &["rev-parse", "HEAD"]).unwrap()).unwrap();
    let files = commit_files(&d, id.trim()).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "src/nuovo");
    assert_eq!(commit_texts(&d, id.trim(), &files[0]).unwrap(), (String::new(), "uno".into()));
    let _ = remove_dir_all(&d);
}
