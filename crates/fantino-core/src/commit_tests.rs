use super::*;
use crate::{
    git::{self, Change},
    testgit::{Repo, temp},
};
use std::fs;

fn picks(r: &Repo, only: &[&str]) -> Vec<Pick> {
    git::status(&r.dir).unwrap().changes.into_iter().filter(|c| only.contains(&c.path.as_str())).map(pick).collect()
}

fn pick(c: Change) -> Pick {
    Pick { path: c.path, old_path: c.old_path, kind: c.kind, stamp: Some(c.stamp) }
}

fn base(name: &str) -> Repo {
    let r = Repo::new(temp(name).join("repo"), true);
    for f in ["a.txt", "b.txt", "c.txt", "vecchio.txt", "via.txt"] {
        r.write(f, &format!("{f}\n"));
    }
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "base"]);
    r
}

/// REQ-213: solo i selezionati, come sono su disco; le versioni preparate dei non selezionati restano.
#[test]
fn committa_i_selezionati_e_conserva_le_versioni_preparate() {
    let r = base("commit-scelti");
    r.write("a.txt", "a cambiato\n");
    r.write("b.txt", "b preparato\n");
    r.git(&["add", "b.txt"]);
    r.write("b.txt", "b su disco\n");
    r.write("c.txt", "c preparato\n");
    r.git(&["add", "c.txt"]);
    r.write("c.txt", "c su disco\n");
    let strano = "dir con spazi/nuovo è [1] #2 & $x.txt";
    r.write(strano, "nuovo\n");
    r.write("lascia.txt", "non selezionato\n");
    fs::remove_file(r.dir.join("via.txt")).unwrap();
    r.git(&["mv", "vecchio.txt", "spostato.txt"]);
    let status = git::status(&r.dir).unwrap();
    let prepared: Vec<_> = status.changes.iter().filter(|c| c.prepared).map(|c| c.path.as_str()).collect();
    assert_eq!(prepared, ["b.txt", "c.txt"]);
    let chosen = picks(&r, &["a.txt", "c.txt", strano, "via.txt", "spostato.txt"]);
    assert_eq!(chosen.len(), 5);
    let done = commit(&r.env, &r.dir, "Commit di prova\n\nCon più righe.", &chosen).unwrap();
    assert!(done.changed.is_empty() && done.index.is_none() && !done.hash.is_empty());

    let shown = r.git(&["show", "--name-status", "-M", "--format=%B", "HEAD"]);
    let mut lines: Vec<_> = shown.lines().filter(|l| l.contains('\t')).collect();
    lines.sort();
    assert_eq!(lines, [format!("A\t{strano}").as_str(), "D\tvia.txt", "M\ta.txt", "M\tc.txt", "R100\tvecchio.txt\tspostato.txt"]);
    assert!(shown.starts_with("Commit di prova\n\nCon più righe."));
    assert_eq!(r.git(&["show", "HEAD:c.txt"]), "c su disco\n");
    // La versione preparata di b resta nell'indice, il file su disco non cambia.
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]).trim(), "b.txt");
    assert_eq!(r.git(&["show", ":b.txt"]), "b preparato\n");
    assert_eq!(fs::read_to_string(r.dir.join("b.txt")).unwrap(), "b su disco\n");
    assert_eq!(r.git(&["status", "--porcelain", "--untracked-files=all"]).lines().collect::<Vec<_>>(), ["MM b.txt", "?? lascia.txt"]);
}

/// REQ-222: il primo commit si fa nello stesso modo; REQ-216 codice breve.
#[test]
fn primo_commit() {
    let r = Repo::new(temp("commit-primo").join("repo"), true);
    r.write("uno.txt", "1\n");
    r.write("due.txt", "2\n");
    let done = commit(&r.env, &r.dir, "Primo", &picks(&r, &["uno.txt"])).unwrap();
    assert_eq!(r.git(&["rev-parse", "--short", "HEAD"]).trim(), done.hash);
    assert_eq!(r.git(&["ls-files"]).trim(), "uno.txt");
    assert_eq!(r.git(&["status", "--porcelain"]).trim(), "?? due.txt");
}

/// REQ-217, REQ-219: un hook che rifiuta non lascia traccia nell'indice né in HEAD.
#[test]
fn hook_che_rifiuta_lascia_tutto_com_era() {
    let r = base("commit-hook-no");
    r.write("a.txt", "a cambiato\n");
    r.write("nuovo.txt", "nuovo\n");
    r.write("b.txt", "b preparato\n");
    r.git(&["add", "b.txt"]);
    let index = fs::read(r.dir.join(".git/index")).unwrap();
    let head = r.git(&["rev-parse", "HEAD"]);
    r.hook("pre-commit", "echo 'controllo: riga troppo lunga' >&2\nexit 1");
    let err = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt", "nuovo.txt"])).unwrap_err();
    assert!(matches!(&err, CommitError::Hook { details } if details.contains("riga troppo lunga")), "{err:?}");
    assert_eq!(fs::read(r.dir.join(".git/index")).unwrap(), index);
    assert_eq!(r.git(&["rev-parse", "HEAD"]), head);
    assert!(!fs::read_dir(r.dir.join(".git")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("fantino-index")));
}

/// REQ-214, REQ-217: un hook che cambia un file selezionato; il commit riesce e lo segnala.
#[test]
fn hook_che_cambia_i_file() {
    let r = base("commit-hook-cambia");
    r.write("a.txt", "a cambiato\n");
    r.hook("pre-commit", "echo aggiunta >> a.txt");
    let done = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap();
    assert_eq!(done.changed, ["a.txt"]);
}

/// REQ-218: nome ed email mancanti, poi salvati per tutti i repository.
#[test]
fn identita_mancante() {
    let r = Repo::new(temp("commit-identita").join("repo"), false);
    // Su Linux Git può ricavare l'email da utente e computer, come dalla riga di comando: qui non deve indovinare.
    r.git(&["config", "--global", "user.useConfigOnly", "true"]);
    r.write("a.txt", "a\n");
    let err = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap_err();
    assert_eq!(err, CommitError::Identity { name: String::new(), email: String::new() });
    r.git(&["config", "--global", "user.name", "Anna"]);
    let err = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap_err();
    assert_eq!(err, CommitError::Identity { name: "Anna".into(), email: String::new() });
    set_identity(&r.env, &r.dir, "Anna Rossi", "anna@example.invalid").unwrap();
    commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap();
    assert_eq!(r.git(&["log", "-1", "--format=%an <%ae>"]).trim(), "Anna Rossi <anna@example.invalid>");
    assert!(fs::read_to_string(r.dir.with_extension("gitconfig")).unwrap().contains("anna@example.invalid"));
}

/// REQ-214, REQ-197, REQ-198: file cambiato dopo l'elenco, lock e operazione di un altro programma.
#[test]
fn rifiuta_file_cambiati_lock_e_operazioni_altrui() {
    let r = base("commit-rifiuti");
    r.write("a.txt", "a cambiato\n");
    let chosen = picks(&r, &["a.txt"]);
    std::thread::sleep(std::time::Duration::from_millis(20));
    r.write("a.txt", "cambiato ancora, più lungo\n");
    assert_eq!(commit(&r.env, &r.dir, "msg", &chosen), Err(CommitError::Changed { files: vec!["a.txt".into()] }));
    let lock = r.dir.join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    assert_eq!(commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])), Err(CommitError::Locked));
    // Il lock di un altro programma non si tocca.
    assert!(lock.exists());
    fs::remove_file(&lock).unwrap();
    let head = r.git(&["rev-parse", "HEAD"]);
    fs::write(r.dir.join(".git/MERGE_HEAD"), &head).unwrap();
    assert_eq!(commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])), Err(CommitError::Operation { name: "merge".into() }));
    assert_eq!(git::status(&r.dir).unwrap().operation.as_deref(), Some("merge"));
}

/// REQ-220: con HEAD staccato il commit si fa e resta fuori dai branch.
#[test]
fn head_staccato() {
    let r = base("commit-staccato");
    r.git(&["checkout", "-q", "--detach"]);
    r.write("a.txt", "staccato\n");
    let s = git::status(&r.dir).unwrap();
    assert!(s.detached && s.branch.is_empty());
    commit(&r.env, &r.dir, "fuori", &picks(&r, &["a.txt"])).unwrap();
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "fuori");
    assert_eq!(r.git(&["log", "-1", "--format=%s", "main"]).trim(), "base");
}

/// REQ-280: rinomina di sole maiuscole; REQ-190: core.autocrlf rispettato.
#[test]
fn maiuscole_e_fine_riga() {
    let r = base("commit-maiuscole");
    r.git(&["config", "core.autocrlf", "true"]);
    r.git(&["mv", "a.txt", "A.txt"]);
    r.write("c.txt", "riga uno\r\nriga due\r\n");
    commit(&r.env, &r.dir, "maiuscole", &picks(&r, &["A.txt", "c.txt"])).unwrap();
    let files = r.git(&["ls-tree", "--name-only", "HEAD"]);
    assert!(files.lines().any(|f| f == "A.txt") && !files.lines().any(|f| f == "a.txt"), "{files}");
    assert_eq!(r.git(&["cat-file", "-p", "HEAD:c.txt"]), "riga uno\nriga due\n");
}

/// REQ-300: migliaia di file nuovi con nomi qualsiasi, senza elenchi sulla riga di comando.
#[test]
fn migliaia_di_file() {
    let r = base("commit-molti");
    for i in 0..1000 {
        r.write(&format!("generati/cartella {}/file è {i} [x].txt", i % 50), &format!("{i}\n"));
    }
    let all: Vec<Pick> = git::status(&r.dir).unwrap().changes.into_iter().map(pick).collect();
    assert_eq!(all.len(), 1000);
    let t = std::time::Instant::now();
    commit(&r.env, &r.dir, "molti", &all).unwrap();
    assert_eq!(r.git(&["ls-files", "generati"]).lines().count(), 1000);
    assert!(r.git(&["status", "--porcelain"]).is_empty());
    eprintln!("commit di 1000 file: {:?}", t.elapsed());
}

/// Da una sottocartella del repository i percorsi restano relativi al progetto.
#[test]
fn progetto_in_una_sottocartella() {
    let r = base("commit-sotto");
    r.write("sotto/x.txt", "x\n");
    r.write("fuori.txt", "fuori\n");
    let sotto = r.dir.join("sotto");
    let chosen: Vec<Pick> = git::status(&sotto).unwrap().changes.into_iter().map(pick).collect();
    assert_eq!(chosen.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["x.txt"]);
    commit(&r.env, &sotto, "sotto", &chosen).unwrap();
    assert_eq!(r.git(&["show", "--name-only", "--format=", "HEAD"]).trim(), "sotto/x.txt");
}

#[test]
fn indice_isolato_e_residui_intatti() {
    let dir = temp("indici");
    let a = temporary(&dir).unwrap();
    fs::write(a.join("index"), "residuo").unwrap();
    let b = temporary(&dir).unwrap();
    assert_ne!(a, b);
    assert_eq!(fs::read_to_string(a.join("index")).unwrap(), "residuo");
}

#[test]
fn conserva_lo_stage_concorrente_e_quello_dei_file_aggiunti_da_hook() {
    let r = base("commit-stage-hook");
    r.write("a.txt", "a nuovo\n");
    r.write("b.txt", "preparato\n");
    r.git(&["add", "b.txt"]);
    r.write("b.txt", "su disco\n");
    r.hook("pre-commit", "git add b.txt");
    let done = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap();
    assert!(done.index.is_some());
    assert_eq!(r.git(&["show", ":b.txt"]), "preparato\n");
    assert_eq!(r.git(&["show", ":a.txt"]), "a nuovo\n");
    r.write("a.txt", "secondo\n");
    r.hook("pre-commit", "echo concorrente > a.txt\nunset GIT_INDEX_FILE\ngit add a.txt");
    let done = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap();
    assert!(done.index.is_some());
    assert_eq!(r.git(&["show", ":a.txt"]), "concorrente\n");
}

/// Un `git status` o uno stage di altri file durante il commit non impediscono di allineare l'indice.
#[test]
fn indice_riscritto_da_altri_durante_il_commit() {
    let r = base("commit-indice-riscritto");
    r.write("a.txt", "a nuovo\n");
    r.write("b.txt", "b nuovo\n");
    r.hook("pre-commit", "unset GIT_INDEX_FILE\ntouch -d 2001-01-01 c.txt\ngit status > /dev/null\ngit add b.txt");
    let done = commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])).unwrap();
    assert_eq!(done.index, None);
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]).trim(), "b.txt");
    assert_eq!(r.git(&["show", ":a.txt"]), "a nuovo\n");
}

/// Con molti file il filtro di ognuno si esegue una volta sola, e gli altri si preparano comunque in parallelo.
#[test]
fn filtro_eseguito_una_volta_con_molti_file() {
    let r = base("commit-filtro-molti");
    r.write(".gitattributes", "*.dat filter=conta\n");
    r.git(&["config", "filter.conta.clean", "echo x >> .git/volte; cat"]);
    for i in 0..300 {
        r.write(&format!("molti/{i}.txt"), &format!("{i}\n"));
    }
    r.write("uno.dat", "dati\n");
    let all: Vec<Pick> = git::status(&r.dir).unwrap().changes.into_iter().map(pick).collect();
    let _ = fs::remove_file(r.dir.join(".git/volte"));
    let prepared = r.dir.join(".git/prova-indice");
    let place = repo::locate(&r.dir).unwrap();
    prepare(&Git { top: &r.dir, env: &r.env }, &place, &r.dir, &all, Some("HEAD"), &prepared).unwrap();
    assert_eq!(fs::read_to_string(r.dir.join(".git/volte")).unwrap().lines().count(), 1);
}

#[test]
fn cambio_branch_o_file_dopo_il_salvataggio() {
    let r = base("commit-conferma");
    r.write("a.txt", "salvato\n");
    let mut files = picks(&r, &["a.txt"]);
    files[0].stamp = Some(format!("version:{}", crate::document::version(&r.dir, "a.txt").unwrap().unwrap()));
    r.git(&["checkout", "-qb", "altro"]);
    assert_eq!(commit_on(&r.env, &r.dir, "msg", &files, Some("main")), Err(CommitError::Moved));
    r.write("a.txt", "cambiato\n");
    assert!(matches!(commit(&r.env, &r.dir, "msg", &files), Err(CommitError::Changed { .. })));
}

#[test]
fn firma_fallita_con_hook_presente() {
    let r = base("firma-hook");
    r.write("a.txt", "nuovo\n");
    r.hook("pre-commit", "exit 0");
    r.git(&["config", "commit.gpgSign", "true"]);
    r.git(&["config", "gpg.program", "fantino-gpg-inesistente"]);
    assert!(matches!(commit(&r.env, &r.dir, "msg", &picks(&r, &["a.txt"])), Err(CommitError::Failed { .. })));
}

#[test]
fn worktree_con_hook_comune_e_intento_di_aggiungere() {
    let r = base("commit-worktree");
    let dir = r.dir.parent().unwrap().join("secondo");
    r.git(&["worktree", "add", "-qb", "secondo", dir.to_str().unwrap()]);
    let place = repo::locate(&dir).unwrap();
    assert_eq!(place.common_dir().canonicalize().unwrap(), r.dir.join(".git").canonicalize().unwrap());
    r.hook("pre-commit", "exit 1");
    fs::write(dir.join("x"), "test").unwrap();
    r.git_in(&dir, &["add", "-N", "x"]);
    let files: Vec<_> = git::status(&dir).unwrap().changes.into_iter().map(pick).collect();
    assert_eq!(files.len(), 1);
    assert!(matches!(commit(&r.env, &dir, "msg", &files), Err(CommitError::Hook { .. })));
    r.hook("pre-commit", "exit 0");
    commit(&r.env, &dir, "msg", &files).unwrap();
    assert_eq!(r.git_in(&dir, &["show", "HEAD:x"]), "test");
}

#[test]
fn canali_ereditati_da_un_figlio() {
    let r = base("canali");
    r.hook("post-commit", "sleep 5 &");
    let mut c = process::command(&r.dir, &r.env);
    c.args(["commit", "--allow-empty", "-m", "prova"]);
    let t = std::time::Instant::now();
    let out = process::run(c, None, None, |_| {}).unwrap();
    assert!(out.ok && out.text().contains("prova"));
    assert!(t.elapsed().as_secs() < 4);
}

#[test]
fn sottomodulo_solo_se_cambia_il_commit() {
    let r = base("commit-modulo");
    let sub = Repo::new(r.dir.parent().unwrap().join("origine"), true);
    sub.write("x", "uno");
    sub.git(&["add", "x"]);
    sub.git(&["commit", "-qm", "base"]);
    r.git(&["-c", "protocol.file.allow=always", "submodule", "add", "-q", sub.dir.to_str().unwrap(), "modulo"]);
    r.git(&["commit", "-qm", "modulo"]);
    r.write("modulo/x", "due");
    assert!(picks(&r, &["modulo"]).is_empty());
    let dir = r.dir.join("modulo");
    r.git_in(&dir, &["commit", "-qam", "due"]);
    let files = picks(&r, &["modulo"]);
    assert_eq!(files.len(), 1);
    r.git_in(&dir, &["commit", "--allow-empty", "-qm", "tre"]);
    assert!(matches!(commit(&r.env, &r.dir, "msg", &files), Err(CommitError::Changed { .. })));
    commit(&r.env, &r.dir, "msg", &picks(&r, &["modulo"])).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD:modulo"]), r.git_in(&dir, &["rev-parse", "HEAD"]));
}

#[test]
fn filtro_clean_sotto_cartella_e_sparse_checkout() {
    let r = base("commit-filtro");
    r.write("nascosta/file", "resta");
    r.write("visibile/.gitattributes", "*.txt filter=prova\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "cartelle"]);
    r.git(&["sparse-checkout", "set", "visibile"]);
    r.git(&["config", "filter.prova.clean", "tr a-z A-Z"]);
    r.git(&["config", "filter.prova.required", "true"]);
    r.git(&["config", "core.autocrlf", "true"]);
    r.write("visibile/x.txt", "test\r\n");
    let dir = r.dir.join("visibile");
    let files: Vec<_> = git::status(&dir).unwrap().changes.into_iter().map(pick).collect();
    commit(&r.env, &dir, "msg", &files).unwrap();
    assert_eq!(r.git(&["show", "HEAD:visibile/x.txt"]), "TEST\n");
    assert_eq!(r.git(&["show", "HEAD:nascosta/file"]), "resta");
    assert!(!r.dir.join("nascosta/file").exists());
}

#[cfg(unix)]
#[test]
fn modi_eseguibili_e_collegamenti() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let r = base("commit-modi");
    fs::set_permissions(r.dir.join("a.txt"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink("a.txt", r.dir.join("link")).unwrap();
    commit(&r.env, &r.dir, "modi", &picks(&r, &["a.txt", "link"])).unwrap();
    assert!(r.git(&["ls-tree", "HEAD", "a.txt"]).starts_with("100755"));
    assert!(r.git(&["ls-tree", "HEAD", "link"]).starts_with("120000"));
    assert_eq!(r.git(&["show", "HEAD:link"]), "a.txt");
}
