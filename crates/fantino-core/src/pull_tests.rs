use super::*;
use crate::testgit::{Repo, temp};
use std::{fs, path::PathBuf, time::Instant};

/// Repository «mia» e «collega», clonate da un remoto «bare» con un commit di base.
fn setup(name: &str) -> (Repo, Repo, PathBuf) {
    let base = temp(name);
    let me = Repo::new(base.join("mia"), true);
    let bare = base.join("remoto.git");
    me.git_in(&base, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    me.write("a.txt", "uno\ndue\ntre\n");
    me.write("b.txt", "b\n");
    me.git(&["add", "."]);
    me.git(&["commit", "-qm", "base"]);
    me.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    me.git(&["push", "-qu", "origin", "main"]);
    let other = base.join("collega");
    me.git_in(&base, &["clone", "-q", bare.to_str().unwrap(), other.to_str().unwrap()]);
    let env = me.env.clone();
    (me, Repo { dir: other, env }, bare)
}

/// Commit del collega, inviato al remoto.
fn theirs(o: &Repo, file: &str, text: &str) {
    o.write(file, text);
    o.git(&["add", "."]);
    o.git(&["commit", "-qm", &format!("collega {file}")]);
    o.git(&["push", "-q"]);
}

fn commit(r: &Repo, file: &str, text: &str) {
    r.write(file, text);
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", &format!("mio {file}")]);
}

fn run(r: &Repo) -> Result<Pulled, PullError> {
    pull(&r.env, &r.dir, &Cancel::default(), |_| {})
}

fn head(r: &Repo) -> String {
    r.git(&["rev-parse", "HEAD"]).trim().to_string()
}

fn read(r: &Repo, file: &str) -> String {
    fs::read_to_string(r.dir.join(file)).unwrap()
}

/// Voci dell'indice: si confrontano queste, non i byte del file.
fn index(r: &Repo) -> String {
    r.git(&["ls-files", "--stage"])
}

/// REQ-235: commit e branch nuovi, branch eliminati, «nessuna novità»; file e branch corrente non cambiano.
#[test]
fn fetch_riceve_e_toglie_i_branch_eliminati() {
    let (r, o, _) = setup("fetch");
    theirs(&o, "c.txt", "c\n");
    o.git(&["push", "-q", "origin", "main:lavoro"]);
    let before = head(&r);
    let f = fetch(&r.env, &r.dir, &Cancel::default(), |_| {}).unwrap();
    assert_eq!((f.behind, f.news, f.failed.len()), (1, true, 0));
    assert_eq!(head(&r), before);
    assert!(!r.dir.join("c.txt").exists());
    assert!(r.git(&["branch", "-r"]).contains("origin/lavoro"));
    let f = fetch(&r.env, &r.dir, &Cancel::default(), |_| {}).unwrap();
    assert_eq!((f.behind, f.news), (1, false));
    o.git(&["push", "-q", "origin", "--delete", "lavoro"]);
    let f = fetch(&r.env, &r.dir, &Cancel::default(), |_| {}).unwrap();
    assert!(f.news && !r.git(&["branch", "-r"]).contains("origin/lavoro"));
}

/// REQ-248: con più remoti, uno irraggiungibile non ferma gli altri; senza remoti non si fa nulla.
#[test]
fn fetch_con_un_remoto_irraggiungibile() {
    let (r, o, _) = setup("fetch-lontano");
    theirs(&o, "c.txt", "c\n");
    r.git(&["remote", "add", "assente", r.dir.with_file_name("non-esiste.git").to_str().unwrap()]);
    let f = fetch(&r.env, &r.dir, &Cancel::default(), |_| {}).unwrap();
    assert_eq!(f.behind, 1);
    match f.failed.as_slice() {
        [PullError::Unreachable { remote, reason, .. }] => assert!(remote == "assente" && !reason.is_empty(), "{reason}"),
        e => panic!("{e:?}"),
    }
    let solo = Repo::new(temp("fetch-solo").join("repo"), true);
    commit(&solo, "a", "a");
    assert_eq!(fetch(&solo.env, &solo.dir, &Cancel::default(), |_| {}).unwrap_err(), PullError::NoRemotes);
}

/// REQ-238, REQ-239: avanzamento con modifiche locali e versioni preparate da altri programmi in file non toccati.
#[test]
fn avanzamento_con_modifiche_locali() {
    let (r, o, _) = setup("pull-avanti");
    theirs(&o, "a.txt", "uno\nDUE\ntre\n");
    theirs(&o, "nuovo/c.txt", "c\n");
    r.write("b.txt", "b preparato\n");
    r.git(&["add", "b.txt"]);
    r.write("b.txt", "b su disco\n");
    r.write("mio.txt", "non in Git\n");
    let p = run(&r).unwrap();
    assert_eq!((p.received, p.files, p.merge), (2, 2, false));
    assert_eq!(head(&r), o.git(&["rev-parse", "HEAD"]).trim());
    assert_eq!(read(&r, "a.txt"), "uno\nDUE\ntre\n");
    assert_eq!(read(&r, "nuovo/c.txt"), "c\n");
    assert_eq!((read(&r, "b.txt").as_str(), read(&r, "mio.txt").as_str()), ("b su disco\n", "non in Git\n"));
    assert_eq!(r.git(&["show", ":b.txt"]), "b preparato\n");
    let s = crate::git::status(&r.dir).unwrap();
    assert_eq!((s.ahead, s.behind), (0, 0));
    assert_eq!(run(&r).unwrap(), Pulled { received: 0, files: 0, merge: false });
}

/// REQ-238: commit da entrambe le parti, merge con il messaggio di Git anche con rebase, ff=only e gpgsign spento.
#[test]
fn merge_anche_con_rebase_configurato() {
    let (r, o, _) = setup("pull-merge");
    for (k, v) in [("pull.rebase", "true"), ("pull.ff", "only"), ("merge.ff", "only"), ("rebase.autoStash", "true")] {
        r.git(&["config", k, v]);
    }
    theirs(&o, "c.txt", "c\n");
    commit(&r, "d.txt", "d\n");
    let mine = head(&r);
    r.git(&["fetch", "origin", "main"]);
    let message = r.git(&["fmt-merge-msg", "-F", ".git/FETCH_HEAD"]);
    r.hook("post-merge", "echo \"$1\" > post-merge.txt");

    let p = run(&r).unwrap();
    assert_eq!((p.received, p.files, p.merge), (1, 1, true));
    assert_eq!(r.git(&["log", "-1", "--format=%P"]).trim(), format!("{mine} {}", o.git(&["rev-parse", "HEAD"]).trim()));
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), message.trim());
    assert_eq!(read(&r, "c.txt"), "c\n");
    assert_eq!(read(&r, "post-merge.txt").trim(), "0");
    assert_eq!(r.git(&["rev-parse", "ORIG_HEAD"]).trim(), mine);
    let s = crate::git::status(&r.dir).unwrap();
    assert_eq!((s.ahead, s.behind), (2, 0));
    assert!(!r.dir.join(".git/MERGE_HEAD").exists());
}

/// REQ-239: i commit ricevuti toccano file modificati, nuovi o eliminati in locale: nessun file cambia.
#[test]
fn rifiutato_se_tocca_file_modificati() {
    let (r, o, _) = setup("pull-toccati");
    theirs(&o, "a.txt", "uno\nDUE\ntre\n");
    theirs(&o, "x.txt", "loro\n");
    theirs(&o, "c.txt", "c\n");
    r.write("a.txt", "uno\ndue\ntre\nmia\n");
    r.write("x.txt", "mio\n");
    let before = (head(&r), index(&r));
    assert_eq!(run(&r), Err(PullError::Touched { files: vec!["a.txt".into(), "x.txt".into()] }));
    assert_eq!((head(&r), index(&r)), before);
    assert_eq!((read(&r, "a.txt").as_str(), read(&r, "x.txt").as_str()), ("uno\ndue\ntre\nmia\n", "mio\n"));
    assert!(!r.dir.join("c.txt").exists());
    // I commit ricevuti restano scaricati e contano tra quelli da ricevere.
    assert_eq!(crate::git::status(&r.dir).unwrap().behind, 3);
    // File eliminato in locale, versione preparata da un altro programma, cartella al posto di un file.
    let (r, o, _) = setup("pull-toccati-2");
    theirs(&o, "a.txt", "nuovo\n");
    theirs(&o, "b.txt", "nuovo b\n");
    theirs(&o, "dir", "file\n");
    fs::remove_file(r.dir.join("a.txt")).unwrap();
    r.write("b.txt", "preparato\n");
    r.git(&["add", "b.txt"]);
    r.write("b.txt", "b\n");
    r.write("dir/dentro.txt", "mio\n");
    assert_eq!(run(&r), Err(PullError::Touched { files: vec!["a.txt".into(), "b.txt".into(), "dir".into()] }));
    assert_eq!(r.git(&["show", ":b.txt"]), "preparato\n");
}

/// REQ-240: conflitto: repository, indice e file restano esattamente com'erano, senza file in rosso.
#[test]
fn conflitto_lascia_tutto_com_era() {
    let (r, o, _) = setup("pull-conflitto");
    theirs(&o, "a.txt", "uno\nLORO\ntre\n");
    commit(&r, "a.txt", "uno\nMIO\ntre\n");
    r.write("b.txt", "preparato\n");
    r.git(&["add", "b.txt"]);
    r.write("b.txt", "su disco\n");
    r.git(&["config", "rerere.enabled", "true"]);
    let before = (head(&r), index(&r));
    assert_eq!(run(&r), Err(PullError::Conflict { files: vec!["a.txt".into()] }));
    assert_eq!((head(&r), index(&r)), before);
    assert_eq!((read(&r, "a.txt").as_str(), read(&r, "b.txt").as_str()), ("uno\nMIO\ntre\n", "su disco\n"));
    assert!(!r.dir.join(".git/MERGE_HEAD").exists() && !r.dir.join(".git/rr-cache").exists());
    assert!(crate::git::status(&r.dir).unwrap().changes.iter().all(|c| c.kind != crate::git::Kind::Conflict));
}

/// Se il commit di merge non si può firmare, nessun file è cambiato.
#[test]
fn firma_non_riuscita_non_cambia_nulla() {
    let (r, o, _) = setup("pull-firma");
    theirs(&o, "c.txt", "c\n");
    commit(&r, "d.txt", "d\n");
    r.git(&["config", "commit.gpgSign", "true"]);
    r.git(&["config", "gpg.program", "programma-che-non-esiste"]);
    let before = (head(&r), index(&r));
    let e = run(&r);
    assert!(matches!(e, Err(PullError::Failed { .. })), "{e:?}");
    assert_eq!((head(&r), index(&r)), before);
    assert!(!r.dir.join("c.txt").exists());
}

/// REQ-237 e casi del branch: HEAD staccato, branch senza collegamento, branch remoto eliminato, remoto `.`.
#[test]
fn casi_del_branch() {
    let (r, o, _) = setup("pull-casi");
    r.git(&["checkout", "-qb", "nuovo"]);
    assert_eq!(run(&r), Err(PullError::NoUpstream { branch: "nuovo".into() }));
    r.git(&["checkout", "-q", "--detach"]);
    assert_eq!(run(&r), Err(PullError::Detached));
    r.git(&["checkout", "-q", "main"]);
    r.git(&["push", "-qu", "origin", "main:lavoro"]);
    r.git(&["checkout", "-q", "-b", "lavoro", "--track", "origin/lavoro"]);
    o.git(&["push", "-q", "origin", "--delete", "lavoro"]);
    r.git(&["fetch", "-q", "--prune"]);
    assert!(crate::git::status(&r.dir).unwrap().gone);
    assert_eq!(run(&r), Err(PullError::Gone { upstream: "origin/lavoro".into() }));
    // Remoto `.`: il branch collegato è locale, non si scarica nulla.
    r.git(&["checkout", "-q", "main"]);
    commit(&r, "d.txt", "d\n");
    r.git(&["checkout", "-q", "-b", "segue", "main~1"]);
    r.git(&["branch", "-q", "--set-upstream-to", "main"]);
    assert_eq!(run(&r).unwrap(), Pulled { received: 1, files: 1, merge: false });
    assert_eq!(head(&r), r.git(&["rev-parse", "main"]).trim());
}

/// REQ-247: «Annulla» durante il download non cambia file né branch.
#[test]
fn annullamento_del_download() {
    let (r, o, _) = setup("pull-annulla");
    theirs(&o, "c.txt", "c\n");
    r.git(&["config", "remote.origin.uploadpack", "sleep 60; git-upload-pack"]);
    let cancel = std::sync::Arc::new(Cancel::default());
    let c = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(800));
        c.cancel();
    });
    let (before, t) = (head(&r), Instant::now());
    assert_eq!(pull(&r.env, &r.dir, &cancel, |_| {}), Err(PullError::Cancelled));
    assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
    assert_eq!(head(&r), before);
    assert!(!r.dir.join("c.txt").exists());
}

/// REQ-199: un altro programma fa un commit durante il download: il pull non cambia nulla.
#[test]
fn branch_cambiato_durante_il_download() {
    let (r, o, _) = setup("pull-spostato");
    theirs(&o, "c.txt", "c\n");
    let script = r.dir.with_file_name("intanto.sh");
    let dir = r.dir.to_str().unwrap().replace('\\', "/");
    fs::write(&script, format!("unset GIT_DIR GIT_WORK_TREE\ngit -C '{dir}' commit -q --allow-empty -m intanto\nexec git-upload-pack \"$@\"\n")).unwrap();
    r.git(&["config", "remote.origin.uploadpack", &format!("sh '{}'", script.to_str().unwrap().replace('\\', "/"))]);
    assert_eq!(run(&r), Err(PullError::Moved));
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "intanto");
    assert!(!r.dir.join("c.txt").exists());
}

/// Git si ferma a metà perché un file è usato da un altro programma: i file già scritti tornano com'erano.
#[cfg(windows)]
#[test]
fn file_bloccato_durante_l_aggiornamento() {
    use std::os::windows::fs::OpenOptionsExt;
    let (r, o, _) = setup("pull-bloccato");
    theirs(&o, "a.txt", "uno\nDUE\ntre\n");
    theirs(&o, "b.txt", "b nuovo\n");
    theirs(&o, "0.txt", "creato\n");
    // Date dei file non più recenti dell'indice: Git non ha bisogno di leggere il file bloccato per sapere che è invariato.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    r.git(&["update-index", "-q", "--refresh"]);
    let lock = fs::OpenOptions::new().read(true).share_mode(0).open(r.dir.join("b.txt")).unwrap();
    let before = (head(&r), index(&r));
    let e = run(&r);
    drop(lock);
    assert!(matches!(e, Err(PullError::Failed { .. })), "{e:?}");
    assert_eq!((head(&r), index(&r)), before);
    assert_eq!((read(&r, "a.txt").as_str(), read(&r, "b.txt").as_str()), ("uno\ndue\ntre\n", "b\n"));
    assert!(!r.dir.join("0.txt").exists());
    assert!(crate::git::status(&r.dir).unwrap().changes.is_empty());
}

#[test]
fn branch_eliminato_con_riferimento_locale_ancora_presente() {
    let (r, o, _) = setup("pull-eliminato");
    r.git(&["push", "-qu", "origin", "main:lavoro"]);
    o.git(&["push", "-q", "origin", "--delete", "lavoro"]);
    assert_eq!(run(&r), Err(PullError::Gone { upstream: "origin/lavoro".into() }));
}

#[test]
fn pull_non_scarica_altri_branch() {
    let (r, o, _) = setup("pull-solo");
    o.git(&["push", "-q", "origin", "main:altro"]);
    theirs(&o, "c.txt", "nuovo\n");
    run(&r).unwrap();
    assert!(!r.git(&["branch", "-r"]).contains("origin/altro"));
}

#[test]
fn hook_di_merge_rifiuta_prima_di_cambiare_file() {
    let (r, o, _) = setup("pull-hook");
    theirs(&o, "c.txt", "nuovo\n");
    commit(&r, "d.txt", "mio\n");
    let before = (head(&r), index(&r));
    for name in ["pre-merge-commit", "prepare-commit-msg", "commit-msg"] {
        r.hook(name, "echo rifiutato >&2; exit 1");
        assert!(matches!(run(&r), Err(PullError::Failed { details, .. }) if details.contains("rifiutato")), "{name}");
        assert_eq!((head(&r), index(&r)), before);
        assert!(!r.dir.join("c.txt").exists());
        r.hook(name, "exit 0");
    }
}

#[test]
fn modifiche_nascoste_e_file_ignorato_sopra_una_cartella() {
    let (r, o, _) = setup("pull-nascosti");
    r.git(&["update-index", "--assume-unchanged", "a.txt"]);
    r.git(&["update-index", "--skip-worktree", "b.txt"]);
    r.write("a.txt", "mio\n");
    r.write("b.txt", "mio\n");
    r.write(".gitignore", "segreto\n");
    r.write("segreto", "mio\n");
    o.write("a.txt", "nuovo\n");
    o.write("b.txt", "nuovo\n");
    theirs(&o, "segreto/dentro", "nuovo\n");
    assert_eq!(run(&r), Err(PullError::Touched { files: vec!["a.txt".into(), "b.txt".into(), "segreto/dentro".into()] }));
    for path in ["a.txt", "b.txt", "segreto"] {
        assert_eq!(read(&r, path), "mio\n");
    }
    fs::remove_file(r.dir.join("a.txt")).unwrap();
    assert!(matches!(run(&r), Err(PullError::Touched { files }) if files.contains(&"a.txt".into())));
}

#[test]
fn cartella_tracciata_sostituita_da_file() {
    let (r, o, _) = setup("pull-cartella");
    theirs(&o, "dir/a", "prima\n");
    run(&r).unwrap();
    o.git(&["rm", "-qr", "dir"]);
    theirs(&o, "dir", "dopo\n");
    run(&r).unwrap();
    assert_eq!(read(&r, "dir"), "dopo\n");
    o.git(&["mv", "a.txt", "A.txt"]);
    o.git(&["commit", "-qm", "maiuscola"]);
    o.git(&["push", "-q"]);
    run(&r).unwrap();
    assert_eq!(read(&r, "A.txt"), "uno\ndue\ntre\n");
}

#[test]
fn operazione_esterna_dopo_il_download() {
    let (r, o, _) = setup("pull-operazione");
    theirs(&o, "c.txt", "nuovo\n");
    let res = pull(&r.env, &r.dir, &Cancel::default(), |step| {
        if step == Step::Merging { r.write(".git/CHERRY_PICK_HEAD", &head(&r)); }
    });
    assert_eq!(res, Err(PullError::Operation { name: "cherry-pick".into() }));
    assert!(!r.dir.join("c.txt").exists());
}

#[test]
fn blocco_del_branch_non_e_un_cambio_di_commit() {
    let (r, o, _) = setup("pull-blocco");
    theirs(&o, "c.txt", "nuovo\n");
    r.write(".git/refs/heads/main.lock", "altrui");
    assert_eq!(run(&r), Err(PullError::Locked));
    assert_eq!(read(&r, ".git/refs/heads/main.lock"), "altrui");
    assert!(!r.dir.join("c.txt").exists());
}

#[test]
fn salvataggio_durante_il_pull_controlla_la_versione_finale() {
    use crate::document::{self, Saved};
    let (r, o, _) = setup("pull-salva");
    let doc = document::read(&r.dir, "a.txt", false).unwrap();
    theirs(&o, "a.txt", "nuovo\n");
    let lock = document::writes(&r.dir);
    let saving = lock.read().unwrap();
    std::thread::scope(|scope| {
        let task = scope.spawn(|| run(&r));
        // Il primo salvataggio è ancora in corso quando Git vuole aggiornare la cartella.
        let start = Instant::now();
        while lock.try_read().is_ok() {
            assert!(!task.is_finished() && start.elapsed().as_secs() < 30);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let next = scope.spawn(|| document::save(&r.dir, "a.txt", "mio\n", Some(&doc.version), &doc.format));
        drop(saving);
        // Il sistema decide chi passa per primo: l'altro deve accorgersi del file cambiato, senza perdere testo.
        match (task.join().unwrap(), next.join().unwrap()) {
            (Ok(_), Ok(Saved::Changed { .. })) => assert_eq!(read(&r, "a.txt"), "nuovo\n"),
            (Err(PullError::Touched { .. }), Ok(Saved::Saved { .. })) => assert_eq!(read(&r, "a.txt"), "mio\n"),
            (pull, _) => panic!("{pull:?}"),
        }
    });
}

#[test]
fn tag_non_e_un_branch_collegato() {
    let (r, _, _) = setup("pull-tag");
    r.git(&["config", "branch.main.merge", "refs/tags/versione"]);
    assert_eq!(run(&r), Err(PullError::NoUpstream { branch: "main".into() }));
}

#[test]
fn rifiuto_prima_della_scrittura_non_elimina_un_file_esterno_identico() {
    let (r, o, _) = setup("pull-esterno");
    theirs(&o, "c.txt", "uguale\n");
    r.git(&["fetch", "origin"]);
    let g = Git { top: &r.dir, env: &r.env };
    let files = incoming(&g, "HEAD", "origin/main").unwrap();
    r.write("c.txt", "uguale\n");
    assert!(update(&g, &open(&r.dir).unwrap(), &files, "HEAD", "origin/main").is_err());
    assert_eq!(read(&r, "c.txt"), "uguale\n");
}

#[test]
fn filtro_obbligatorio_fallito_ripristina_anche_il_file_rimosso() {
    let (r, o, _) = setup("pull-filtro");
    o.write("a.txt", "nuovo\n");
    theirs(&o, "b.txt", "nuovo b\n");
    r.write(".git/info/attributes", "b.txt filter=prova\n");
    r.git(&["config", "filter.prova.clean", "cat"]);
    r.git(&["config", "filter.prova.smudge", "grep -v nuovo"]);
    r.git(&["config", "filter.prova.required", "true"]);
    let before = (head(&r), index(&r));
    let error = run(&r);
    assert!(matches!(error, Err(PullError::Failed { .. })) && r.dir.join("b.txt").exists(), "{error:?}");
    assert_eq!((head(&r), index(&r)), before);
    assert_eq!(read(&r, "a.txt"), "uno\ndue\ntre\n");
    assert_eq!(read(&r, "b.txt"), "b\n");
}

#[test]
fn cambio_di_branch_mentre_git_scrive_indice() {
    let (r, o, _) = setup("pull-cambio");
    theirs(&o, "nuovo", "nuovo\n");
    r.git(&["branch", "altro"]);
    let before = (head(&r), index(&r));
    r.hook("post-index-change", "if test -f nuovo; then git symbolic-ref HEAD refs/heads/altro; fi");
    assert_eq!(run(&r), Err(PullError::Moved));
    assert_eq!(r.git(&["branch", "--show-current"]).trim(), "altro");
    assert_eq!(r.git(&["rev-parse", "main"]).trim(), before.0);
    assert_eq!((head(&r), index(&r)), before);
    assert!(!r.dir.join("nuovo").exists());
}

#[test]
fn annullamento_al_passaggio_dal_download_al_merge() {
    let (r, o, _) = setup("pull-confine");
    theirs(&o, "c.txt", "nuovo\n");
    let cancel = Cancel::default();
    let result = pull(&r.env, &r.dir, &cancel, |s| {
        if s == Step::Merging { cancel.cancel(); }
    });
    assert_eq!(result, Err(PullError::Cancelled));
    assert!(!r.dir.join("c.txt").exists());
}

#[test]
fn pull_con_refspec_che_non_mappa_il_branch() {
    let (r, o, _) = setup("pull-refspec");
    theirs(&o, "nuovo", "nuovo\n");
    r.git(&["config", "remote.origin.fetch", "+refs/heads/altro:refs/remotes/origin/altro"]);
    assert_eq!(run(&r).unwrap().received, 1);
    assert_eq!(head(&r), head(&o));
}

#[test]
fn sha256_con_file_ignorato_e_intent_to_add() {
    let base = temp("pull-sha256");
    let seed = Repo::new(base.join("base"), true);
    let r = Repo { dir: base.join("mia"), env: seed.env.clone() };
    seed.git_in(&base, &["init", "-q", "--object-format=sha256", "mia"]);
    commit(&r, ".gitignore", "segreto\n");
    r.git(&["checkout", "-qb", "altro"]);
    r.write("segreto", "nuovo\n");
    r.git(&["add", "-f", "segreto"]);
    commit(&r, "nuovo", "loro\n");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["branch", "-q", "--set-upstream-to", "altro"]);
    r.write("segreto", "mio\n");
    r.write("nuovo", "mio\n");
    r.git(&["add", "-N", "nuovo"]);
    let before = index(&r);
    assert_eq!(run(&r), Err(PullError::Touched { files: vec!["nuovo".into(), "segreto".into()] }));
    assert_eq!(index(&r), before);
    assert_eq!(read(&r, "segreto"), "mio\n");
}

#[test]
fn checkout_sparso_non_crea_file_esclusi() {
    let (r, o, _) = setup("pull-sparso");
    theirs(&o, "fuori/a", "prima\n");
    run(&r).unwrap();
    r.git(&["sparse-checkout", "set", "--cone", "dentro"]);
    theirs(&o, "fuori/a", "dopo\n");
    run(&r).unwrap();
    assert!(!r.dir.join("fuori/a").exists());
    assert_eq!(r.git(&["show", ":fuori/a"]), "dopo\n");
}
