use super::*;
use crate::{git::status, testgit::{Repo, temp}};

fn repo(name: &str) -> Repo {
    let r = Repo::new(temp(name).join("Officina"), true);
    r.write("src/uno.cs", "uno\ndue\n");
    r.write("src/via.cs", "via\n");
    r.write("src/vecchio.cs", "a\nb\nc\nd\ne\nf\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "base"]);
    r
}

fn seen(r: &Repo, path: &str) -> Seen {
    let c = status(&r.dir).unwrap().changes.into_iter().find(|c| c.path == path).unwrap_or_else(|| panic!("{path} non è nell'elenco"));
    Seen { path: c.path, old_path: c.old_path, kind: c.kind, stamp: c.stamp }
}

fn read(r: &Repo, rel: &str) -> String {
    fs::read_to_string(r.dir.join(rel)).unwrap()
}

/// Nessuna modifica, nell'indice e su disco, e nessun file temporaneo.
fn clean(r: &Repo) {
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

/// REQ-225: modificato, anche con una versione preparata, ed eliminato.
#[test]
fn riporta_un_file_modificato_o_eliminato() {
    let r = repo("scarto-modificato");
    r.write("src/uno.cs", "preparato\n");
    r.git(&["add", "."]);
    r.write("src/uno.cs", "su disco\n");
    discard(&r.env, &r.dir, &seen(&r, "src/uno.cs"), false).unwrap();
    assert_eq!(read(&r, "src/uno.cs"), "uno\ndue\n");
    clean(&r);
    fs::remove_file(r.dir.join("src/via.cs")).unwrap();
    discard(&r.env, &r.dir, &seen(&r, "src/via.cs"), false).unwrap();
    assert_eq!(read(&r, "src/via.cs"), "via\n");
    r.git(&["rm", "-q", "src/via.cs"]);
    // Da un progetto in una sottocartella i percorsi partono da lì.
    let c = status(&r.dir.join("src")).unwrap().changes.remove(0);
    discard(&r.env, &r.dir.join("src"), &Seen { path: c.path, old_path: None, kind: c.kind, stamp: c.stamp }, false).unwrap();
    assert_eq!(read(&r, "src/via.cs"), "via\n");
    clean(&r);
}

/// REQ-225: il file rinominato torna al vecchio nome, anche se cambia solo una maiuscola.
#[test]
fn riporta_un_file_rinominato() {
    let r = repo("scarto-rinominato");
    for new in ["src/nuovo.cs", "src/Vecchio.cs"] {
        r.git(&["mv", "src/vecchio.cs", new]);
        r.write(new, "a\nb\nc\nd\ne\nG\n");
        let s = seen(&r, new);
        assert_eq!(s.kind, Kind::Renamed);
        discard(&r.env, &r.dir, &s, false).unwrap();
        assert_eq!(read(&r, "src/vecchio.cs"), "a\nb\nc\nd\ne\nf\n");
        clean(&r);
    }
    // Il vecchio nome è occupato da un altro file: non si tocca niente.
    r.git(&["mv", "src/vecchio.cs", "src/nuovo.cs"]);
    let s = seen(&r, "src/nuovo.cs");
    r.write("src/vecchio.cs", "altro\n");
    assert!(matches!(discard(&r.env, &r.dir, &s, false), Err(DiscardError::Failed { message, .. }) if message == "esiste già src/vecchio.cs"));
    assert_eq!((read(&r, "src/vecchio.cs"), read(&r, "src/nuovo.cs")), ("altro\n".into(), "a\nb\nc\nd\ne\nf\n".into()));
}

/// Un nome con caratteri che Git leggerebbe come filtro riguarda solo quel file.
#[test]
fn i_caratteri_speciali_del_nome_non_sono_filtri() {
    let r = repo("scarto-nomi");
    r.write("[uv].cs", "base\n");
    r.write("u.cs", "base\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "nomi"]);
    r.write("[uv].cs", "x\n");
    r.write("u.cs", "x\n");
    discard(&r.env, &r.dir, &seen(&r, "[uv].cs"), false).unwrap();
    assert_eq!((read(&r, "[uv].cs"), read(&r, "u.cs")), ("base\n".into(), "x\n".into()));
}

/// REQ-226, REQ-197, REQ-198: cambiato dopo la conferma, repository bloccato o con un'operazione a metà.
#[test]
fn non_tocca_il_file_se_non_si_puo() {
    let r = repo("scarto-fermo");
    r.write("src/uno.cs", "mio\n");
    let s = seen(&r, "src/uno.cs");
    r.write("src/uno.cs", "scritto da un agente\n");
    assert_eq!(discard(&r.env, &r.dir, &s, false), Err(DiscardError::Changed));
    let s = seen(&r, "src/uno.cs");
    fs::write(r.dir.join(".git/index.lock"), "").unwrap();
    assert_eq!(discard(&r.env, &r.dir, &s, false), Err(DiscardError::Locked));
    fs::remove_file(r.dir.join(".git/index.lock")).unwrap();
    fs::write(r.dir.join(".git/MERGE_HEAD"), "").unwrap();
    assert!(matches!(discard(&r.env, &r.dir, &s, false), Err(DiscardError::Operation { .. })));
    fs::remove_file(r.dir.join(".git/MERGE_HEAD")).unwrap();
    assert_eq!(read(&r, "src/uno.cs"), "scritto da un agente\n");
}

/// REQ-227: file aperto da un altro programma.
#[cfg(windows)]
#[test]
fn un_file_in_uso_resta_com_era() {
    use std::os::windows::fs::OpenOptionsExt;
    let r = repo("scarto-in-uso");
    r.write("src/uno.cs", "mio\n");
    let s = seen(&r, "src/uno.cs");
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(r.dir.join("src/uno.cs")).unwrap();
    assert_eq!(discard(&r.env, &r.dir, &s, false), Err(failed("file bloccato da un altro programma")));
    drop(held);
    assert_eq!(read(&r, "src/uno.cs"), "mio\n");
    assert_eq!(r.git(&["status", "--porcelain"]), " M src/uno.cs\n");
}

/// Se Git non riesce a scrivere, il file messo da parte torna al suo posto.
#[test]
fn se_git_fallisce_il_file_torna() {
    let r = repo("scarto-fallito");
    r.write("src/uno.cs", "mio\n");
    let s = seen(&r, "src/uno.cs");
    assert!(replace(&r.dir.join("src/uno.cs"), &s.stamp, || Err(failed("no"))).is_err());
    assert_eq!(read(&r, "src/uno.cs"), "mio\n");
    assert_eq!(r.git(&["status", "--porcelain"]), " M src/uno.cs\n");
}

/// REQ-225: un file nuovo esce da disco e indice; qui senza Cestino, per non riempire quello di chi lancia i test.
#[test]
fn toglie_un_file_nuovo() {
    let r = repo("scarto-nuovo");
    r.write("nuovo.cs", "x\n");
    discard(&r.env, &r.dir, &seen(&r, "nuovo.cs"), true).unwrap();
    clean(&r);
    r.write("nuovo.cs", "x\n");
    r.git(&["add", "."]);
    discard(&r.env, &r.dir, &seen(&r, "nuovo.cs"), true).unwrap();
    clean(&r);
    // Tolto da Git ma ancora su disco: nell'ultimo commit c'è.
    r.git(&["rm", "-q", "--cached", "src/uno.cs"]);
    r.write("src/uno.cs", "mio\n");
    discard(&r.env, &r.dir, &seen(&r, "src/uno.cs"), true).unwrap();
    assert_eq!(read(&r, "src/uno.cs"), "uno\ndue\n");
    clean(&r);
}

/// Il Cestino vero, provato su Windows con un file vuoto e su Linux in una cartella a parte.
#[test]
fn sposta_nel_cestino() {
    let d = temp("cestino");
    let f = d.join("fantino-prova-cestino.txt");
    fs::write(&f, "").unwrap();
    #[cfg(unix)]
    {
        crate::trash::put_in(&d.join("Trash"), &f).unwrap();
        crate::trash::put_in(&d.join("Trash"), &{ fs::write(&f, "2").unwrap(); f.clone() }).unwrap();
        assert!(d.join("Trash/files/fantino-prova-cestino.txt.2").exists());
        let note = fs::read_to_string(d.join("Trash/info/fantino-prova-cestino.txt.trashinfo")).unwrap();
        assert!(note.starts_with("[Trash Info]\nPath=/"), "{note}");
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&f).unwrap();
        assert!(matches!(trash::trash(&f), Err(TrashError::Failed(_))));
        drop(held);
        assert_eq!(trash::trash(&f), Ok(()));
    }
    assert!(!f.exists());
    let _ = fs::remove_dir_all(&d);
}
