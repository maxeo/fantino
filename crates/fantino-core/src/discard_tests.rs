use super::*;
use crate::{testgit::{Repo, temp}};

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
    plan(&r.dir, path).unwrap()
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
    let c = plan(&r.dir.join("src"), "via.cs").unwrap();
    discard(&r.env, &r.dir.join("src"), &c, false).unwrap();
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
        assert_eq!(s.change.kind, Kind::Renamed);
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
    assert!(replace(&r.dir.join("src/uno.cs"), &s, || Err(failed("no"))).is_err());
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

/// A parità di data e dimensione conta il contenuto, anche se il file è nuovo.
#[test]
fn controlla_anche_i_byte() {
    let r = repo("scarto-byte");
    for name in ["src/uno.cs", "nuovo.txt"] {
        r.write(name, "mio\n");
        let s = seen(&r, name);
        let path = r.dir.join(name);
        let time = fs::metadata(&path).unwrap().modified().unwrap();
        r.write(name, "tuo\n");
        fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        assert_eq!(stamp(&path), s.change.stamp);
        assert_eq!(discard(&r.env, &r.dir, &s, true), Err(DiscardError::Changed));
        assert_eq!(read(&r, name), "tuo\n");
    }
}

#[test]
fn rispetta_indice_e_branch_dopo_la_conferma() {
    let r = repo("scarto-indice");
    let name = "src/uno.cs";
    r.write(name, "mio\n");
    let s = seen(&r, name);
    r.git(&["add", name]);
    assert!(discard(&r.env, &r.dir, &s, false).is_err());
    assert_eq!(r.git(&["show", ":src/uno.cs"]), "mio\n");
    let s = seen(&r, name);
    r.git(&["switch", "-qc", "altro"]);
    assert_eq!(discard(&r.env, &r.dir, &s, false), Err(failed("un altro programma ha cambiato il branch o il commit")));
    let s = seen(&r, name);
    r.write("altro.txt", "altro\n");
    r.git(&["add", "altro.txt"]);
    discard(&r.env, &r.dir, &s, false).unwrap();
    assert_eq!(r.git(&["show", ":altro.txt"]), "altro\n");
    assert_eq!(read(&r, name), "uno\ndue\n");
}

#[test]
fn filtri_e_fine_riga() {
    let r = repo("scarto-filtri");
    let name = "src/uno.cs";
    r.write(".gitattributes", "src/uno.cs text eol=crlf filter=prova\n");
    r.git(&["config", "filter.prova.smudge", "sed -b s/uno/primo/"]);
    r.git(&["config", "filter.prova.clean", "cat"]);
    r.git(&["config", "filter.prova.required", "true"]);
    r.write(name, "mio\n");
    discard(&r.env, &r.dir, &seen(&r, name), false).unwrap();
    assert_eq!(read(&r, name), "primo\r\ndue\r\n");
    r.write(name, "preparato\n");
    r.git(&["add", name]);
    r.write(name, "mio\n");
    r.git(&["config", "filter.prova.smudge", "exit 1"]);
    assert!(discard(&r.env, &r.dir, &seen(&r, name), false).is_err());
    assert_eq!(read(&r, name), "mio\n");
    assert_eq!(r.git(&["show", ":src/uno.cs"]), "preparato\n");
    assert!(!r.dir.join(".git/index.lock").exists());
    r.git(&["config", "filter.prova.smudge", "echo esterno > src/uno.cs; cat"]);
    assert_eq!(discard(&r.env, &r.dir, &seen(&r, name), false), Err(DiscardError::Changed));
    assert_eq!(read(&r, name), "esterno\n");
    assert_eq!(r.git(&["show", ":src/uno.cs"]), "preparato\n");
}

#[cfg(unix)]
#[test]
fn non_segue_i_collegamenti() {
    use std::os::unix::fs::symlink;
    let r = repo("scarto-link");
    let name = "src/uno.cs";
    fs::remove_file(r.dir.join(name)).unwrap();
    symlink("via.cs", r.dir.join(name)).unwrap();
    assert_eq!(crate::git::worktree_text(&r.dir, name).unwrap(), "via.cs");
    symlink("assente", r.dir.join("link")).unwrap();
    assert_eq!(crate::git::worktree_text(&r.dir, "link").unwrap(), "assente");
    fs::remove_file(r.dir.join("link")).unwrap();
    discard(&r.env, &r.dir, &seen(&r, name), false).unwrap();
    assert_eq!(read(&r, "src/via.cs"), "via\n");
    clean(&r);
    fs::rename(r.dir.join("src"), r.dir.join("fuori")).unwrap();
    symlink("fuori", r.dir.join("src")).unwrap();
    assert!(plan(&r.dir, name).is_err());
    assert_eq!(read(&r, "fuori/uno.cs"), "uno\ndue\n");
}

#[test]
fn prima_del_primo_commit() {
    let r = Repo::new(temp("scarto-iniziale"), true);
    r.write("nuovo.txt", "nuovo\n");
    r.git(&["add", "nuovo.txt"]);
    discard(&r.env, &r.dir, &seen(&r, "nuovo.txt"), true).unwrap();
    clean(&r);
}

#[test]
fn non_ripristina_un_sottomodulo_come_file() {
    let r = repo("scarto-sottomodulo");
    let id = r.git(&["rev-parse", "HEAD"]);
    r.git(&["update-index", "--add", "--cacheinfo", "160000", id.trim(), "modulo"]);
    r.git(&["commit", "-qm", "modulo"]);
    r.git(&["update-index", "--force-remove", "modulo"]);
    let s = seen(&r, "modulo");
    assert!(discard(&r.env, &r.dir, &s, false).is_err());
    assert!(!r.dir.join("modulo").exists());
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]), "modulo\n");
}

#[test]
fn rispetta_lo_sparse_checkout() {
    let r = repo("scarto-sparse");
    r.write("altro/due.cs", "due\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "altro"]);
    r.git(&["sparse-checkout", "set", "--cone", "--sparse-index", "src"]);
    r.write("src/uno.cs", "mio\n");
    discard(&r.env, &r.dir, &seen(&r, "src/uno.cs"), false).unwrap();
    assert_eq!(read(&r, "src/uno.cs"), "uno\ndue\n");
    assert!(!r.dir.join("altro/due.cs").exists());
    assert_eq!(r.git(&["ls-files", "-t", "altro/due.cs"]), "S altro/due.cs\n");
    clean(&r);
}
