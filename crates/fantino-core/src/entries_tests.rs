use super::*;
use crate::{
    commit::{Pick, commit},
    document,
    git::{Kind, status},
    testgit::{Repo, temp},
};

fn repo(name: &str) -> Repo {
    let r = Repo::new(temp(name).join("Officina"), true);
    r.write("src/ordini.cs", "uno\ndue\ntre\n");
    r.write("src/Viste/a.txt", "a\n");
    r.write("src/Viste/b.txt", "b\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "base"]);
    r
}

fn moves(list: &[(&str, &str)]) -> Vec<Move> {
    list.iter().map(|(a, b)| Move { from: a.to_string(), to: b.to_string() }).collect()
}

fn go(r: &Repo, list: &[(&str, &str)]) -> Result<Done, EntryError> {
    relocate(&r.env, &r.dir, &moves(list), &[], &[])
}

fn changes(r: &Repo) -> Vec<(String, Option<String>, Kind)> {
    status(&r.dir).unwrap().changes.into_iter().map(|c| {
        assert!(!c.prepared, "{} risulta preparato da un altro programma", c.path);
        (c.path, c.old_path, c.kind)
    }).collect()
}

/// REQ-278.
#[test]
fn controlla_i_nomi() {
    for ok in ["a.cs", ".gitignore", "è b.txt", "console.cs", "COM0", "com10.txt", "nul-2"] {
        assert_eq!(check_name(ok), Ok(()), "{ok}");
    }
    for (bad, why) in [("", "Scrivi"), ("..", "Scrivi"), ("a:b", "contenere"), ("a\\b", "contenere"), ("a\tb", "contenere"), ("a.", "finire"), ("a ", "finire"), ("con", "riservato"), ("NUL.txt", "riservato"), ("lpt1.x.y", "riservato"), ("COM¹.txt", "riservato")] {
        assert!(check_name(bad).is_err_and(|e| e.contains(why)), "{bad}");
    }
}

/// REQ-275 - REQ-277, REQ-289.
#[test]
fn crea_file_e_cartelle_senza_sostituire() {
    let d = temp("voci-crea");
    create(&d, "Servizi/Fatture/Ordini.cs", false, &[]).unwrap();
    assert_eq!(fs::read(d.join("Servizi/Fatture/Ordini.cs")).unwrap(), b"");
    create(&d, "Vuota", true, &[]).unwrap();
    assert_eq!(crate::files::scan(&d).1, ["Vuota"]);
    fs::write(d.join("Servizi/a.txt"), "mio").unwrap();
    assert_eq!(create(&d, "Servizi/A.txt", false, &[]), Err(EntryError::Exists { name: "a.txt".into() }));
    assert_eq!(create(&d, "servizi", true, &[]), Err(EntryError::Exists { name: "Servizi".into() }));
    // Un file al posto di una cartella intermedia, o un nome sbagliato in fondo: le cartelle create spariscono.
    assert!(create(&d, "Servizi/a.txt/b.cs", false, &[]).is_err());
    assert!(create(&d, "Nuova/Altra/nul", false, &[]).is_err());
    assert!(create(&d, "../fuori.txt", false, &[]).is_err());
    assert!(!d.join("Nuova").exists());
    assert_eq!(fs::read(d.join("Servizi/a.txt")).unwrap(), b"mio");
}

/// REQ-280, REQ-281: un solo file rinominato per Git, anche cambiando una maiuscola, e il commit registra il nuovo nome.
#[test]
fn git_vede_un_file_rinominato() {
    let r = repo("voci-git");
    go(&r, &[("src/ordini.cs", "src/Ordini.cs")]).unwrap();
    assert_eq!(changes(&r), [("src/Ordini.cs".into(), Some("src/ordini.cs".into()), Kind::Renamed)]);
    assert!(fs::read_dir(r.dir.join("src")).unwrap().flatten().any(|e| e.file_name() == "Ordini.cs"));
    let c = status(&r.dir).unwrap().changes.remove(0);
    commit(&r.env, &r.dir, "rinominato", &[Pick { path: c.path, old_path: c.old_path, kind: c.kind, stamp: Some(c.stamp) }]).unwrap();
    assert!(r.git(&["ls-tree", "-r", "--name-only", "HEAD"]).contains("src/Ordini.cs"));
    assert!(changes(&r).is_empty());
    // Con modifiche non committate e in una cartella nuova; i file fuori da Git restano nuovi.
    r.write("src/Ordini.cs", "uno\ndue\ntre\nquattro\n");
    r.write("src/Viste/nuovo.txt", "n\n");
    go(&r, &[("src/Ordini.cs", "src/Servizi/Vendite/Ordini.cs"), ("src/Viste", "Pagine")]).unwrap();
    assert_eq!(changes(&r), [
        ("Pagine/a.txt".into(), Some("src/Viste/a.txt".into()), Kind::Renamed),
        ("Pagine/b.txt".into(), Some("src/Viste/b.txt".into()), Kind::Renamed),
        ("Pagine/nuovo.txt".into(), None, Kind::Added),
        ("src/Servizi/Vendite/Ordini.cs".into(), Some("src/Ordini.cs".into()), Kind::Renamed),
    ]);
    // Da un progetto in una sottocartella, e senza Git.
    relocate(&r.env, &r.dir.join("src"), &moves(&[("Servizi/Vendite/Ordini.cs", "Ordini.cs")]), &[], &[]).unwrap();
    assert_eq!(changes(&r).last(), Some(&("src/Ordini.cs".into(), None, Kind::Modified)));
}

/// REQ-289, REQ-290: niente viene sostituito e, se uno non si può spostare, tornano tutti.
#[test]
fn o_tutti_o_nessuno() {
    let r = repo("voci-tutti");
    r.write("src/ordini.css", "css\n");
    r.write("altro/ORDINI.css", "occupato\n");
    let before = changes(&r);
    assert_eq!(go(&r, &[("src/ordini.cs", "altro/ordini.cs"), ("src/ordini.css", "altro/ordini.css")]), Err(EntryError::Exists { name: "ORDINI.css".into() }));
    for bad in [("src/Viste", "src/Viste/dentro"), ("src/ordini.cs", "src/ordini.cs"), ("src/manca.cs", "src/x.cs"), ("src/ordini.cs", "../fuori.cs"), ("src/ordini.cs", "src/aux")] {
        assert!(matches!(go(&r, &[bad]), Err(EntryError::Failed { .. })), "{bad:?}");
    }
    assert_eq!(changes(&r), before);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(r.dir.join("src/ordini.css")).unwrap();
        let e = go(&r, &[("src/ordini.cs", "nuova/ordini.cs"), ("src/ordini.css", "nuova/ordini.css")]);
        assert_eq!(e, Err(failed("il file è usato da un altro programma")));
        assert_eq!(remove(&r.dir, &["src/ordini.css".into()], true, &[], None), Err(failed("file bloccato da un altro programma")));
        drop(held);
        assert!(r.dir.join("src/ordini.cs").exists() && !r.dir.join("nuova").exists());
        assert_eq!(changes(&r), before);
    }
}

/// REQ-288: la scheda segue il file e il salvataggio riconosce la stessa versione.
#[test]
fn le_schede_seguono_il_file() {
    let r = repo("voci-schede");
    let doc = document::read(&r.dir, "src/Viste/a.txt", false).unwrap();
    let done = relocate(&r.env, &r.dir, &moves(&[("src/Viste", "Pagine")]), &["src/Viste/a.txt".into(), "src/ordini.cs".into()], &[]).unwrap();
    assert_eq!(done.followed.len(), 1);
    let f = &done.followed[0];
    assert_eq!((f.from.as_str(), f.to.as_str(), &f.before), ("src/Viste/a.txt", "Pagine/a.txt", &doc.version));
    assert!(matches!(document::save(&r.dir, "Pagine/a.txt", "a\nancora\n", Some(&f.after), &doc.format), Ok(document::Saved::Saved { .. })));
}

/// REQ-283, REQ-284: qui senza Cestino, per non riempire quello di chi lancia i test.
#[test]
fn elimina_file_e_cartelle() {
    let r = repo("voci-elimina");
    fs::create_dir_all(r.dir.join("src/Viste/.nascosta")).unwrap();
    r.write("src/Viste/.nascosta/c.txt", "c\n");
    assert_eq!(inside(&r.dir, "src/Viste").unwrap(), ["src/Viste/.nascosta/c.txt", "src/Viste/a.txt", "src/Viste/b.txt"]);
    for expected in [None, Some(2)] {
        assert!(remove(&r.dir, &["src/Viste".into()], true, &[], expected).is_err());
    }
    remove(&r.dir, &["src/Viste".into()], true, &[], Some(3)).unwrap();
    remove(&r.dir, &["src/ordini.cs".into()], true, &[], None).unwrap();
    assert_eq!(changes(&r).iter().map(|c| c.2).collect::<Vec<_>>(), [Kind::Deleted; 3]);
    assert!(remove(&r.dir, &["".into()], true, &[], None).is_err());
    assert!(r.dir.exists());
}

#[test]
fn protegge_radice_e_indice() {
    let r = repo("voci-protette");
    for path in [".", "src/.", ".git/index", "src/../src", "src//Viste"] {
        assert!(remove(&r.dir, &[path.into()], true, &[], None).is_err());
    }
    r.write("solo.cs", "testo preparato");
    r.git(&["add", "solo.cs"]);
    fs::remove_file(r.dir.join("solo.cs")).unwrap();
    for to in ["solo.cs", "solo.cs/altro.cs"] {
        assert!(go(&r, &[("src/ordini.cs", to)]).is_err());
        assert_eq!(r.git(&["show", ":solo.cs"]).trim(), "testo preparato");
        assert!(r.dir.join("src/ordini.cs").exists());
    }
}

#[cfg(unix)]
#[test]
fn non_attraversa_collegamenti() {
    use std::os::unix::fs::symlink;
    let r = repo("voci-link");
    let other = temp("voci-esterne");
    fs::write(other.join("testo"), "mio").unwrap();
    symlink(&other, r.dir.join("link")).unwrap();
    assert!(create(&r.dir, "link/nuovo", false, &[]).is_err());
    assert!(go(&r, &[("src/ordini.cs", "link/x")]).is_err());
    assert!(remove(&r.dir, &["link/testo".into()], true, &[], None).is_err());
    assert!(inside(&r.dir, "link").is_err());
    let xml = "<Project><ItemGroup/></Project>";
    fs::write(other.join("esterno.csproj"), xml).unwrap();
    symlink(other.join("esterno.csproj"), r.dir.join("App.csproj")).unwrap();
    assert_eq!(create(&r.dir, "nuovo.cs", false, &[]).unwrap().warnings.len(), 1);
    assert_eq!(fs::read_to_string(other.join("esterno.csproj")).unwrap(), xml);
    assert_eq!(fs::read_to_string(other.join("testo")).unwrap(), "mio");
}
