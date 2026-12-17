use super::*;
use crate::testgit::{Repo, temp};
use std::fs;

/// Repository con `main` e `lavoro`, che cambia `a.txt`, e un remoto che li ha entrambi.
fn base(name: &str) -> Repo {
    let dir = temp(name);
    let r = Repo::new(dir.join("mia"), true);
    let bare = dir.join("remoto.git");
    r.git_in(&dir, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    r.write("a.txt", "uno\n");
    r.write("b.txt", "b\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "base"]);
    r.git(&["branch", "lavoro"]);
    r.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    r.git(&["switch", "-q", "lavoro"]);
    r.write("a.txt", "lavoro\n");
    r.write("nuovo/c.txt", "c\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "sul lavoro"]);
    r.git(&["push", "-qu", "origin", "main", "lavoro"]);
    r.git(&["switch", "-q", "main"]);
    r
}

fn to(r: &Repo, name: &str) -> Result<Switched, BranchError> {
    switch(&r.env, &r.dir, &Target::Local(name.into()), None)
}

fn remote(r: &Repo, name: &str) -> Result<Switched, BranchError> {
    switch(&r.env, &r.dir, &Target::Remote(name.into()), None)
}

fn now(r: &Repo) -> String {
    r.git(&["branch", "--show-current"]).trim().to_string()
}

fn read(r: &Repo, file: &str) -> String {
    fs::read_to_string(r.dir.join(file)).unwrap()
}

/// REQ-251: il corrente per primo, numeri, branch remoti senza `origin/HEAD`.
#[test]
fn elenco() {
    let r = base("branch-elenco");
    r.git(&["branch", "Zeta"]);
    r.git(&["branch", "alfa"]);
    r.git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    r.git(&["reset", "-q", "--hard", "lavoro"]);
    r.git(&["push", "-q", "origin", ":lavoro"]);
    let b = list(&r.env, &r.dir, true).unwrap();
    assert_eq!(b.current, "main");
    assert_eq!(b.locals.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["main", "alfa", "lavoro", "Zeta"]);
    assert_eq!((b.locals[0].ahead, b.locals[0].behind, b.locals[0].upstream.as_deref()), (1, 0, Some("origin/main")));
    assert_eq!((&b.locals[1].upstream, &b.locals[2].upstream), (&None, &None));
    assert_eq!(b.remotes, ["origin/main"]);
    let names = list(&r.env, &r.dir, false).unwrap();
    assert_eq!((names.current.as_str(), names.locals.len(), names.locals[0].ahead), ("main", 4, 0));
    assert_eq!(names.remotes, b.remotes);
}

/// REQ-253: le modifiche sui file non toccati restano, anche quelle preparate da altri programmi.
#[test]
fn cambio_con_modifiche_che_restano() {
    let r = base("branch-cambio");
    assert_eq!(to(&r, "lavoro").unwrap(), Switched { name: "lavoro".into(), created: false, behind: 0, kept: false });
    assert_eq!((now(&r).as_str(), read(&r, "a.txt").as_str(), read(&r, "nuovo/c.txt").as_str()), ("lavoro", "lavoro\n", "c\n"));
    r.write("b.txt", "preparato\n");
    r.git(&["add", "b.txt"]);
    r.write("b.txt", "su disco\n");
    r.write("mio.txt", "mio\n");
    r.hook("post-checkout", "echo $3 > .git/esito");
    assert!(to(&r, "main").unwrap().kept);
    assert_eq!((now(&r).as_str(), read(&r, "a.txt").as_str(), read(&r, "b.txt").as_str()), ("main", "uno\n", "su disco\n"));
    assert_eq!(r.git(&["show", ":b.txt"]), "preparato\n");
    assert!(!r.dir.join("nuovo").exists());
    assert_eq!(read(&r, ".git/esito").trim(), "1");
    // Il branch precedente si ritrova come con Git.
    assert_eq!(r.git(&["rev-parse", "--abbrev-ref", "@{-1}"]).trim(), "lavoro");
}

/// REQ-254: file modificati, nuovi o eliminati in locale che il cambio sovrascriverebbe.
#[test]
fn cambio_rifiutato() {
    let r = base("branch-rifiuto");
    r.write("a.txt", "mio\n");
    r.write("nuovo/c.txt", "mio\n");
    assert_eq!(to(&r, "lavoro"), Err(BranchError::Touched { files: vec!["a.txt".into(), "nuovo/c.txt".into()] }));
    assert_eq!((now(&r).as_str(), read(&r, "a.txt").as_str(), read(&r, "nuovo/c.txt").as_str()), ("main", "mio\n", "mio\n"));
    fs::remove_file(r.dir.join("nuovo/c.txt")).unwrap();
    fs::remove_file(r.dir.join("a.txt")).unwrap();
    assert_eq!(to(&r, "lavoro"), Err(BranchError::Touched { files: vec!["a.txt".into()] }));
    assert!(!r.dir.join("a.txt").exists());
    r.git(&["checkout", "-q", "--", "a.txt"]);
    fs::write(r.dir.join(".git/index.lock"), "").unwrap();
    assert_eq!(to(&r, "lavoro"), Err(BranchError::Locked));
    fs::remove_file(r.dir.join(".git/index.lock")).unwrap();
    fs::write(r.dir.join(".git/MERGE_HEAD"), "").unwrap();
    assert!(matches!(to(&r, "lavoro"), Err(BranchError::Operation { .. })));
}

/// REQ-255: branch remoto senza locale, con locale collegato e con locale non collegato.
#[test]
fn branch_remoto() {
    let r = base("branch-remoto");
    r.git(&["push", "-q", "origin", "lavoro:gruppo/nuova"]);
    assert_eq!(remote(&r, "origin/gruppo/nuova").unwrap(), Switched { name: "gruppo/nuova".into(), created: true, behind: 0, kept: false });
    assert_eq!(now(&r), "gruppo/nuova");
    assert_eq!(r.git(&["rev-parse", "--abbrev-ref", "@{upstream}"]).trim(), "origin/gruppo/nuova");
    r.git(&["branch", "-qf", "lavoro", "main"]);
    let s = remote(&r, "origin/lavoro").unwrap();
    assert_eq!((s.name.as_str(), s.created, s.behind), ("lavoro", false, 1));
    to(&r, "main").unwrap();
    r.git(&["branch", "-q", "--unset-upstream", "lavoro"]);
    assert_eq!(remote(&r, "origin/lavoro"), Err(BranchError::NotLinked { name: "lavoro".into(), remote: "origin/lavoro".into() }));
    // Se il cambio non riesce il branch appena creato non resta.
    r.git(&["branch", "-qD", "gruppo/nuova"]);
    r.write("a.txt", "mio\n");
    assert!(matches!(remote(&r, "origin/gruppo/nuova"), Err(BranchError::Touched { .. })));
    assert_eq!(r.git(&["branch", "--list", "gruppo/*"]), "");
}

/// REQ-256, REQ-257.
#[test]
fn creazione() {
    let r = base("branch-creazione");
    r.write("a.txt", "mio\n");
    create(&r.env, &r.dir, "nuova/funzione", true).unwrap();
    assert_eq!((now(&r).as_str(), read(&r, "a.txt").as_str()), ("nuova/funzione", "mio\n"));
    create(&r.env, &r.dir, "altro", false).unwrap();
    assert_eq!(now(&r), "nuova/funzione");
    assert_eq!(create(&r.env, &r.dir, "ALTRO", true), Err(BranchError::Exists { name: "altro".into() }));
    for bad in ["", "con spazi", "-x", "a..b", "a.lock", "a~", "HEAD", "@{-1}"] {
        assert_eq!(create(&r.env, &r.dir, bad, true), Err(BranchError::Invalid), "{bad}");
    }
    let Err(BranchError::Failed { message, .. }) = create(&r.env, &r.dir, "altro/sotto", true) else { panic!() };
    assert_eq!(message, "Non si può creare altro/sotto: esiste già il branch altro");
}

/// REQ-258: commit con HEAD staccato.
#[test]
fn head_staccato() {
    let r = base("branch-staccato");
    r.git(&["switch", "-q", "--detach"]);
    assert_eq!(list(&r.env, &r.dir, false).unwrap().current, "");
    to(&r, "main").unwrap();
    r.git(&["switch", "-q", "--detach"]);
    r.write("b.txt", "solo\n");
    r.git(&["commit", "-qam", "solo"]);
    r.write(r.git(&["rev-parse", "HEAD"]).trim(), "omonimo");
    let Err(BranchError::Orphans { head, commits, total }) = to(&r, "main") else { panic!() };
    assert_eq!((commits[0].subject.as_str(), total), ("solo", 1));
    r.git(&["commit", "--allow-empty", "-qm", "altro"]);
    assert_eq!(switch(&r.env, &r.dir, &Target::Local("main".into()), Some(&head)), Err(BranchError::Moved));
    let Err(BranchError::Orphans { head, total: 2, .. }) = to(&r, "main") else { panic!() };
    switch(&r.env, &r.dir, &Target::Local("main".into()), Some(&head)).unwrap();
    assert_eq!((now(&r).as_str(), read(&r, "b.txt").as_str()), ("main", "b\n"));
}

#[test]
fn aperto_in_un_altra_cartella() {
    let r = base("branch-altrove");
    let other = r.dir.with_file_name("altra");
    r.git(&["worktree", "add", "-q", other.to_str().unwrap(), "lavoro"]);
    assert!(matches!(to(&r, "lavoro"), Err(BranchError::Elsewhere { name, path }) if name == "lavoro" && path.ends_with("altra")));
    // Anche dall'altra cartella il cambio funziona.
    switch(&r.env, &other, &Target::Remote("origin/lavoro".into()), None).unwrap();
    create(&r.env, &other, "terzo", true).unwrap();
    assert_eq!(now(&r), "main");
}

/// Un file bloccato a metà aggiornamento: tutto torna com'era.
#[cfg(windows)]
#[test]
fn file_bloccato() {
    use std::os::windows::fs::OpenOptionsExt;
    let r = base("branch-bloccato");
    r.git(&["switch", "-q", "lavoro"]);
    r.write("b.txt", "cambiato\n");
    r.git(&["commit", "-qam", "b"]);
    r.git(&["switch", "-q", "main"]);
    let f = fs::OpenOptions::new().read(true).share_mode(1).open(r.dir.join("b.txt")).unwrap();
    assert!(matches!(to(&r, "lavoro"), Err(BranchError::Failed { .. })));
    drop(f);
    assert_eq!((now(&r).as_str(), read(&r, "a.txt").as_str(), read(&r, "b.txt").as_str()), ("main", "uno\n", "b\n"));
    assert!(!r.dir.join("nuovo/c.txt").exists());
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

/// REQ-301: 2.000 branch.
#[test]
fn duemila_branch() {
    let r = base("branch-molti");
    let id = r.git(&["rev-parse", "HEAD"]);
    let mut packed = String::from("# pack-refs with: peeled fully-peeled sorted \n");
    for i in 0..2000 {
        packed.push_str(&format!("{} refs/heads/gruppo/ramo-{i:04}\n", id.trim()));
    }
    fs::write(r.dir.join(".git/packed-refs"), packed).unwrap();
    let t = std::time::Instant::now();
    assert!(list(&r.env, &r.dir, false).unwrap().locals.len() >= 2000);
    assert!(t.elapsed().as_millis() < 2000, "{:?}", t.elapsed());
    eprintln!("elenco di 2000 branch: {:?}", t.elapsed());
}

#[test]
fn arrivo_spostato_durante_il_cambio() {
    let r = base("branch-arrivo");
    r.hook("post-index-change", "if test -f nuovo/c.txt; then git update-ref refs/heads/lavoro main; fi");
    assert_eq!(to(&r, "lavoro"), Err(BranchError::Moved));
    assert_eq!(now(&r), "main");
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

#[test]
fn non_elimina_il_branch_spostato_da_altri() {
    let r = base("branch-concorrenza");
    r.git(&["update-ref", "refs/remotes/origin/terzo", "lavoro"]);
    r.hook("post-index-change", "if test -f nuovo/c.txt; then git update-ref refs/heads/terzo main && git symbolic-ref HEAD refs/heads/terzo-altro; fi");
    assert!(remote(&r, "origin/terzo").is_err());
    assert_eq!(r.git(&["rev-parse", "--verify", "refs/heads/terzo"]), r.git(&["rev-parse", "main"]));
    assert_eq!(read(&r, "a.txt"), "uno\n");
}

#[test]
fn senza_commit_non_crea_il_branch_corrente() {
    let r = base("branch-vuoto");
    r.git(&["switch", "-q", "--orphan", "vuoto"]);
    r.git(&["update-ref", "refs/remotes/origin/vuoto", "lavoro"]);
    assert!(remote(&r, "origin/vuoto").is_err());
    assert_eq!(r.git(&["branch", "--list", "vuoto"]), "");
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

#[test]
fn ritorno_impossibile_se_un_file_cambia() {
    let r = base("branch-ritorno");
    r.hook("post-index-change", "if test -f nuovo/c.txt; then echo esterno > a.txt; git symbolic-ref HEAD refs/heads/altro; fi");
    let Err(BranchError::Failed { message, .. }) = to(&r, "lavoro") else { panic!() };
    assert!(message.contains("Controlla"));
    assert_eq!(read(&r, "a.txt").trim(), "esterno");
}

#[test]
fn remoto_con_barra_e_branch_omonimo_di_tag_e_file() {
    let r = base("branch-barra");
    r.git(&["remote", "rename", "origin", "gruppo/origin"]);
    r.git(&["update-ref", "refs/remotes/gruppo/origin/prova", "lavoro"]);
    r.git(&["tag", "prova"]);
    r.git(&["config", "status.showUntrackedFiles", "no"]);
    r.write("prova", "mio\n");
    let s = remote(&r, "gruppo/origin/prova").unwrap();
    assert!(s.created && s.kept);
    assert_eq!(now(&r), "prova");
    assert_eq!(read(&r, "prova"), "mio\n");
    assert_eq!(read(&r, "a.txt"), "lavoro\n");
}

#[test]
fn indice_svuotato_da_eliminazioni_preparate() {
    let r = base("branch-indice-vuoto");
    r.git(&["switch", "-qc", "aggiunta"]);
    r.write("altro", "altro\n");
    r.git(&["add", "altro"]);
    r.git(&["commit", "-qm", "aggiunta"]);
    r.git(&["switch", "-q", "main"]);
    r.git(&["rm", "-q", "a.txt", "b.txt"]);
    assert!(to(&r, "aggiunta").unwrap().kept);
    assert_eq!(r.git(&["ls-files"]), "altro\n");
    assert!(!r.dir.join("a.txt").exists());
}

#[test]
fn non_elimina_un_branch_sostituito() {
    let r = base("branch-sostituito");
    let g = Git { top: &r.dir, env: &r.env };
    let id = r.git(&["rev-parse", "main"]);
    undo_creation(&g, "refs/heads/lavoro", id.trim());
    assert_eq!(r.git(&["rev-parse", "lavoro"]), r.git(&["rev-parse", "origin/lavoro"]));
    r.git(&["symbolic-ref", "refs/heads/copia", "refs/heads/main"]);
    undo_creation(&g, "refs/heads/copia", id.trim());
    assert_eq!(r.git(&["symbolic-ref", "refs/heads/copia"]).trim(), "refs/heads/main");
}

#[test]
fn configurazione_bloccata_durante_il_cambio() {
    let r = base("branch-config");
    r.git(&["update-ref", "refs/remotes/origin/terzo", "lavoro"]);
    r.hook("post-index-change", "if test -f nuovo/c.txt; then echo occupato > .git/config.lock; fi");
    assert_eq!(remote(&r, "origin/terzo"), Err(BranchError::Locked));
    assert_eq!(read(&r, ".git/config.lock").trim(), "occupato");
    assert_eq!(r.git(&["branch", "--list", "terzo"]), "");
    assert_eq!(now(&r), "main");
    assert_eq!(r.git(&["status", "--porcelain"]), "");
}

#[test]
fn ripristino_fallito_non_parla_di_pull() {
    let r = base("branch-filtro");
    r.write(".git/info/attributes", "a.txt filter=prova\n");
    r.git(&["config", "filter.prova.clean", "cat"]);
    r.git(&["config", "filter.prova.smudge", "exit 1"]);
    r.git(&["config", "filter.prova.required", "true"]);
    let Err(BranchError::Failed { message, .. }) = to(&r, "lavoro") else { panic!() };
    assert!(message.contains("interrotto a metà") && !message.contains("Pull"), "{message}");
}
