use super::*;
use crate::testgit::{Repo, temp};
use std::sync::mpsc;

fn repo(name: &str) -> Repo {
    Repo::new(temp(name).join("Officina"), true)
}

fn commit(r: &Repo, message: &str) -> String {
    r.git(&["add", "-A"]);
    r.git(&["commit", "-q", "--allow-empty", "-m", message]);
    r.git(&["rev-parse", "HEAD"]).trim().to_string()
}

/// Elenco completo con l'ultimo avviso.
fn list(r: &Repo, root: &Path, q: Query) -> (History, Vec<Row>, Progress) {
    let (tx, rx) = mpsc::channel();
    let h = History::start(&r.env, root, q, move |p| { let _ = tx.send(p); });
    let end = rx.iter().find(|p| p.done).unwrap();
    let rows = h.rows(0..usize::MAX);
    assert_eq!(rows.len(), end.count);
    (h, rows, end)
}

fn subjects(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.subject.as_str()).collect()
}

/// REQ-262, REQ-263, REQ-272.
#[test]
fn lists_commits_with_labels() {
    let r = repo("storia-elenco");
    assert_eq!(list(&r, &r.dir, Query::default()).2, Progress { count: 0, done: true, error: None });
    r.write("a.txt", "1\n");
    let first = commit(&r, "Primo è\n\nCorpo lungo\ncon più righe");
    r.git(&["tag", "v1"]);
    r.git(&["switch", "-qc", "laterale"]);
    r.write("b.txt", "1\n");
    commit(&r, "Laterale");
    r.git(&["switch", "-q", "main"]);
    let second = commit(&r, "Secondo");
    r.git(&["update-ref", "refs/remotes/origin/main", &first]);
    r.git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    let (h, rows, _) = list(&r, &r.dir, Query::default());
    assert_eq!(subjects(&rows), ["Secondo", "Primo è"]);
    assert_eq!((rows[1].hash.as_str(), rows[1].author.as_str(), &rows[1].path), (first.as_str(), "Anna Rossi", &None));
    assert_eq!(rows[0].labels, [Label { kind: "local", name: "main".into() }]);
    let l = |kind, name: &str| Label { kind, name: name.into() };
    assert_eq!(rows[1].labels, [l("tag", "v1"), l("remote", "origin/main")]);
    assert_eq!((h.find(&first), h.find(&second[..10]), h.find("ffff")), (Some(1), Some(0), None));
    assert_eq!(subjects(&h.rows(1..2)), ["Primo è"]);
    let all = list(&r, &r.dir, Query { all: true, ..Query::default() }).1;
    assert_eq!(all.len(), 3);
    let d = details(&r.env, &r.dir, &first).unwrap();
    assert_eq!((d.message.as_str(), d.email.as_str(), d.parents.len()), ("Primo è\n\nCorpo lungo\ncon più righe", "anna@example.invalid", 0));
    assert_eq!(details(&r.env, &r.dir, &second).unwrap().parents, [first]);
    assert!(details(&r.env, &r.dir, "--help").is_err());
    // Fuori da Git c'è il motivo.
    let none = temp("storia-fuori");
    assert!(list(&r, &none, Query::default()).2.error.is_some_and(|e| e.contains("non è sotto Git")));
}

/// REQ-264: tutte le parole, in campi diversi, anche nel corpo del messaggio.
#[test]
fn searches_commits() {
    let r = repo("storia-cerca");
    let hash = commit(&r, "Corretta la CASSA\n\nArrotondamento à");
    commit(&r, "Corretto il banco\nSeconda riga");
    let rows = list(&r, &r.dir, Query { text: "seconda".into(), ..Query::default() }).1;
    assert_eq!(subjects(&rows), ["Corretto il banco"]);
    let find = |text: &str| list(&r, &r.dir, Query { text: text.into(), ..Query::default() }).1.len();
    assert_eq!([find("corrett"), find("cassa rossi"), find("À arrot"), find("ANNA@example banco"), find(&hash[..9]), find("cassa banco")], [2, 1, 1, 1, 1, 0]);
}

#[test]
fn preserves_control_characters_in_paths() {
    let mut parser = Parser { fields: vec![], count: 5, path: vec![], paths_left: 0, line: None, patch: false, words: vec![] };
    for token in [b"\x01hash".as_slice(), b"1", b"name", b"title", b"", b"\nR100", b"\x01old", b"\nnew"] {
        parser.add(token);
    }
    let mut list = List::default();
    assert!(parser.finish(&mut list));
    assert_eq!(row(list.record(0)).path.as_deref(), Some("\nnew"));
}

/// REQ-268: il file si segue tra i cambi di nome, anche da un progetto in una sottocartella.
#[test]
fn follows_a_renamed_file() {
    let r = repo("storia-file");
    r.write("src/uno [x].txt", "a\nb\nc\nd\n");
    commit(&r, "nasce");
    r.write("src/altro.txt", "x\n");
    commit(&r, "altro");
    r.git(&["mv", "src/uno [x].txt", "src/due.txt"]);
    commit(&r, "rinominato");
    r.write("src/due.txt", "a\nb\nc\nd\ne\n");
    commit(&r, "cambiato");
    let file = |root: &Path, path: &str| list(&r, root, Query { paths: vec![path.into()], ..Query::default() }).1;
    let rows = file(&r.dir, "src/due.txt");
    assert_eq!(rows.iter().map(|x| (x.subject.as_str(), x.path.as_deref().unwrap())).collect::<Vec<_>>(),
        [("cambiato", "src/due.txt"), ("rinominato", "src/due.txt"), ("nasce", "src/uno [x].txt")]);
    assert_eq!(file(&r.dir.join("src"), "due.txt")[2].path.as_deref(), Some("uno [x].txt"));
    let dir = list(&r, &r.dir, Query { paths: vec!["src".into()], folder: true, text: "a".into(), ..Query::default() }).1;
    assert_eq!(dir.len(), 4);
    for (path, yes) in [("src/due.txt", true), ("src", true), ("src/uno [x].txt", false), ("manca", false)] {
        assert_eq!(committed(&r.env, &r.dir, path), yes, "{path}");
    }
}

/// REQ-270.
#[test]
fn fingerprint_changes_with_branch_and_commit() {
    let r = repo("storia-impronta");
    let mut seen = vec![stamp(&r.env, &r.dir)];
    commit(&r, "uno");
    seen.push(stamp(&r.env, &r.dir));
    r.git(&["branch", "altro"]);
    seen.push(stamp(&r.env, &r.dir));
    r.git(&["switch", "-q", "altro"]);
    seen.push(stamp(&r.env, &r.dir));
    r.git(&["tag", "v1"]);
    seen.push(stamp(&r.env, &r.dir));
    r.write("solo disco.txt", "x");
    assert_eq!(seen.last(), Some(&stamp(&r.env, &r.dir)));
    seen.dedup();
    assert_eq!(seen.len(), 5);
}

/// Chiudendo l'elenco Git si ferma e non arrivano altri avvisi.
#[test]
fn stops_when_closed() {
    let r = repo("storia-ferma");
    for i in 0..5 {
        commit(&r, &format!("{i}"));
    }
    let (tx, rx) = mpsc::channel();
    drop(History::start(&r.env, &r.dir, Query::default(), move |p| { let _ = tx.send(p); }));
    assert!(rx.iter().all(|p| !p.done || p.count <= 5));
}

/// REQ-425: righe scelte nel file su disco, con modifiche non committate e cambi di nome.
#[test]
fn follows_selected_lines() {
    let r = repo("storia-righe");
    let write = |path: &str, lines: &[&str]| r.write(path, &(lines.join("\n") + "\n"));
    write("src/a b.txt", &["a", "b", "c", "d", "e"]);
    commit(&r, "nasce");
    write("src/a b.txt", &["a", "b", "C", "d", "e"]);
    commit(&r, "cambia c");
    r.git(&["mv", "src/a b.txt", "src/due.txt"]);
    commit(&r, "rinominato");
    write("src/due.txt", &["A", "b", "C", "d", "e"]);
    commit(&r, "cambia a");
    write("src/due.txt", &["A", "b", "CC", "d", "e"]);
    commit(&r, "cambia ancora c");
    // Su disco due righe in più all'inizio e una in fondo.
    write("src/due.txt", &["x", "y", "A", "b", "CC", "d", "e", "z"]);
    let at = |from, to| lines(&r.env, &r.dir, "src/due.txt", "src/due.txt", from, to).unwrap();
    let range = |from, to| at(from, to).map(|l| (l.from, l.to));
    assert_eq!([range(5, 5), range(1, 3), range(1, 2), range(8, 8), range(7, 8)], [Some((3, 3)), Some((1, 1)), None, None, Some((5, 5))]);
    let query = |l: Option<Lines>, text: &str| Query { paths: vec!["src/due.txt".into()], lines: l, text: text.into(), ..Query::default() };
    let chosen = at(5, 5);
    let rows = list(&r, &r.dir, query(chosen.clone(), "")).1;
    assert_eq!(rows.iter().map(|x| (x.subject.as_str(), x.path.as_deref().unwrap(), x.line.unwrap())).collect::<Vec<_>>(),
        [("cambia ancora c", "src/due.txt", 3), ("cambia c", "src/a b.txt", 3), ("nasce", "src/a b.txt", 3)]);
    assert_eq!(subjects(&list(&r, &r.dir, query(chosen.clone(), "ancora anna@")).1), ["cambia ancora c"]);
    // Dopo un commit che sposta le righe la stessa scelta le segue.
    commit(&r, "righe nuove");
    write("src/due.txt", &["x", "y", "A", "b", "ccc", "d", "e", "z"]);
    commit(&r, "terza volta");
    assert_eq!(subjects(&list(&r, &r.dir, query(chosen, "")).1), ["terza volta", "cambia ancora c", "cambia c", "nasce"]);
    // Da un progetto in una sottocartella.
    let sub = r.dir.join("src");
    let l = lines(&r.env, &sub, "due.txt", "due.txt", 5, 5).unwrap();
    let rows = list(&r, &sub, Query { paths: vec!["due.txt".into()], lines: l, ..Query::default() }).1;
    assert_eq!((rows.len(), rows[3].path.as_deref()), (4, Some("a b.txt")));
}

#[test]
fn maps_lines_through_changes() {
    let d = "@@ -2,2 +2 @@\n@@ -5,0 +5,2 @@\n@@ -8,3 +8,0 @@\n@@ -20 +18,3 @@";
    let m = |from, to| old_lines(d, from, to);
    assert_eq!([m(1, 1), m(2, 2), m(3, 4), m(5, 6), m(4, 7)], [Some((1, 1)), Some((2, 3)), Some((4, 5)), None, Some((5, 6))]);
    assert_eq!([m(8, 8), m(9, 9), m(19, 19), m(21, 22)], [Some((7, 7)), Some((11, 11)), Some((20, 20)), Some((21, 22))]);
}

/// REQ-426.
#[test]
fn lists_commits_of_several_elements() {
    let r = repo("storia-insieme");
    for (path, message) in [("uno.txt", "uno"), ("due.txt", "due"), ("src/tre.txt", "tre")] {
        r.write(path, "x\n");
        commit(&r, message);
    }
    let rows = list(&r, &r.dir, Query { paths: vec!["uno.txt".into(), "src".into()], folder: true, ..Query::default() }).1;
    assert_eq!(subjects(&rows), ["tre", "uno"]);
}

/// Righe ritrovate dopo un cambio di nome, confronto sulla riga cambiata, nomi che sembrano argomenti di Git.
#[test]
fn selected_lines_survive_renames_and_odd_names() {
    let r = repo("storia-righe-nomi");
    // Git riconosce il cambio di nome se il resto del file è uguale.
    let rest = (1..30).map(|i| format!("riga {i}\n")).collect::<String>();
    for name in ["HEAD", "-u", "a.txt"] {
        r.write(name, &format!("a\nb\nc\nd\n{rest}"));
    }
    commit(&r, "nascono");
    for name in ["HEAD", "-u", "a.txt"] {
        r.write(name, &format!("a\nb\nC\nd\n{rest}"));
    }
    commit(&r, "cambia c");
    let query = |path: &str, l| Query { paths: vec![path.into()], lines: l, ..Query::default() };
    for name in ["HEAD", "-u"] {
        let l = lines(&r.env, &r.dir, name, name, 2, 4).unwrap();
        let rows = list(&r, &r.dir, query(name, l)).1;
        assert_eq!(rows.iter().map(|x| x.line).collect::<Vec<_>>(), [Some(3), Some(2)], "{name}");
    }
    let chosen = lines(&r.env, &r.dir, "a.txt", "a.txt", 3, 3).unwrap();
    r.git(&["mv", "a.txt", "b.txt"]);
    commit(&r, "nome");
    r.write("b.txt", &format!("sopra\na\nb\nCC\nd\n{rest}"));
    commit(&r, "ancora c");
    assert_eq!(subjects(&list(&r, &r.dir, query("a.txt", chosen.clone())).1), ["ancora c", "cambia c", "nascono"]);
    // Un file nuovo prende il nome di prima: le righe restano quelle del file rinominato.
    r.write("a.txt", "altro\naltro\naltro\n");
    commit(&r, "nome ripreso");
    assert_eq!(subjects(&list(&r, &r.dir, query("a.txt", chosen.clone())).1), ["ancora c", "cambia c", "nascono"]);
    r.git(&["rm", "-q", "a.txt", "b.txt"]);
    commit(&r, "tolto");
    assert!(list(&r, &r.dir, query("a.txt", chosen)).2.error.is_some_and(|e| e.contains("non ci sono più")));
}
