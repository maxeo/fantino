use super::*;
use crate::testgit::{Repo, hook_in, temp};
use std::{path::PathBuf, time::Instant};

/// Repository con un commit e, accanto, un remoto «bare» chiamato `origin`.
fn with_remote(name: &str) -> (Repo, PathBuf) {
    let base = temp(name);
    let r = Repo::new(base.join("repo"), true);
    let bare = base.join("remoto.git");
    r.git_in(&base, &["init", "-q", "--bare", bare.to_str().unwrap()]);
    r.write("a.txt", "a\n");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "base"]);
    r.git(&["remote", "add", "origin", bare.to_str().unwrap()]);
    (r, bare)
}

fn commit(r: &Repo, file: &str, message: &str) {
    r.write(file, message);
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", message]);
}

fn run(r: &Repo, plan: &Plan) -> Result<(), PushError> {
    push(&r.env, &r.dir, plan, &Cancel::default(), |_| {})
}

/// REQ-241, REQ-242, REQ-245: primo push di un branch nuovo, che diventa collegato, poi i commit da inviare.
#[test]
fn branch_nuovo_e_commit_da_inviare() {
    let (r, bare) = with_remote("push-nuovo");
    let p = plan(&r.env, &r.dir, None).unwrap();
    assert_eq!((p.branch.as_str(), p.remote.as_str(), p.target.as_str(), p.new, p.choose, p.total), ("main", "origin", "main", true, false, 1));
    run(&r, &p).unwrap();
    assert_eq!(r.git(&["rev-parse", "--abbrev-ref", "main@{upstream}"]).trim(), "origin/main");
    assert_eq!(r.git_in(&bare, &["log", "--format=%s"]).trim(), "base");
    let s = crate::git::status(&r.dir).unwrap();
    assert_eq!((s.upstream.as_deref(), s.ahead, s.behind), (Some("origin/main"), 0, 0));
    for m in ["uno", "due"] {
        commit(&r, "a.txt", m);
    }
    let p = plan(&r.env, &r.dir, None).unwrap();
    assert!(!p.new && p.total == 2 && p.behind == 0);
    assert_eq!(p.commits.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["due", "uno"]);
    assert_eq!(p.commits[0].author, "Anna Rossi");
    assert_eq!(crate::git::status(&r.dir).unwrap().ahead, 2);
    run(&r, &p).unwrap();
    assert_eq!(plan(&r.env, &r.dir, None).unwrap().total, 0);
}

/// REQ-243, REQ-244: il remoto ha commit che il branch non ha; il push non è mai forzato.
#[test]
fn rifiutato_se_il_remoto_ha_commit_nuovi() {
    let (r, bare) = with_remote("push-indietro");
    run(&r, &plan(&r.env, &r.dir, None).unwrap()).unwrap();
    let other = bare.parent().unwrap().join("altro");
    r.git_in(bare.parent().unwrap(), &["clone", "-q", bare.to_str().unwrap(), other.to_str().unwrap()]);
    let o = Repo { dir: other, env: r.env.clone() };
    commit(&o, "b.txt", "dal collega");
    o.git(&["push", "-q"]);
    commit(&r, "a.txt", "mio");
    r.git(&["fetch", "-q"]);
    let p = plan(&r.env, &r.dir, None).unwrap();
    assert_eq!((p.total, p.behind), (1, 1));
    assert!(matches!(run(&r, &p), Err(PushError::Behind { .. })));
    assert_eq!(r.git_in(&bare, &["log", "-1", "--format=%s"]).trim(), "dal collega");
}

/// REQ-244: rifiutato da un controllo del server.
#[test]
fn rifiutato_da_un_hook_del_remoto() {
    let (r, bare) = with_remote("push-hook");
    hook_in(&bare.join("hooks"), "pre-receive", "echo 'Il branch main è protetto' >&2\nexit 1");
    match run(&r, &plan(&r.env, &r.dir, None).unwrap()) {
        Err(PushError::Rejected { reason, details }) => {
            assert_eq!(reason, "pre-receive hook declined");
            assert!(details.contains("protetto"), "{details}");
        }
        e => panic!("{e:?}"),
    }
}

/// REQ-242, REQ-246: senza remoti, con HEAD staccato, con più remoti senza `origin`.
#[test]
fn senza_remoti_staccato_e_scelta_del_remoto() {
    let r = Repo::new(temp("push-casi").join("repo"), true);
    commit(&r, "a.txt", "base");
    assert_eq!(plan(&r.env, &r.dir, None).unwrap_err(), PushError::NoRemotes);
    r.git(&["remote", "add", "zeta", "../z.git"]);
    r.git(&["remote", "add", "alfa", "../a.git"]);
    let p = plan(&r.env, &r.dir, None).unwrap();
    assert!(p.choose && p.remote == "alfa" && p.remotes == ["alfa", "zeta"]);
    assert_eq!(plan(&r.env, &r.dir, Some("zeta")).unwrap().remote, "zeta");
    r.git(&["checkout", "-q", "--detach"]);
    assert_eq!(plan(&r.env, &r.dir, None).unwrap_err(), PushError::Detached);
}

/// REQ-248: remoto che non si raggiunge.
#[test]
fn remoto_irraggiungibile() {
    let (r, bare) = with_remote("push-lontano");
    std::fs::rename(&bare, bare.with_extension("spostato")).unwrap();
    match run(&r, &plan(&r.env, &r.dir, None).unwrap()) {
        Err(PushError::Unreachable { reason, .. }) => assert!(!reason.is_empty()),
        e => panic!("{e:?}"),
    }
}

/// REQ-247: «Annulla» ferma Git e i processi che ha avviato, anche un hook che non finisce.
#[test]
fn annullamento() {
    let (r, bare) = with_remote("push-annulla");
    r.hook("pre-push", "sleep 60");
    let p = plan(&r.env, &r.dir, None).unwrap();
    let cancel = std::sync::Arc::new(Cancel::default());
    let c = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(800));
        c.cancel();
    });
    let t = Instant::now();
    assert_eq!(push(&r.env, &r.dir, &p, &cancel, |_| {}), Err(PushError::Cancelled));
    assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
    assert!(r.git_in(&bare, &["branch"]).trim().is_empty());
}

/// Esiti riconosciuti dai messaggi in lingua C.
#[test]
fn riconosce_gli_esiti() {
    let out = |err: &str, out: &str| Output { ok: false, stdout: out.as_bytes().to_vec(), stderr: err.as_bytes().to_vec() };
    assert!(matches!(classify(&out("fatal: Authentication failed for 'http://h/r.git/'\n", "")), Err(PushError::Denied { .. })));
    assert!(matches!(classify(&out("fatal: unable to access 'http://h/r.git/': The requested URL returned error: 403\n", "")), Err(PushError::Denied { .. })));
    match classify(&out("fatal: unable to access 'http://127.0.0.1:1/r.git/': Failed to connect to 127.0.0.1 port 1\n", "")) {
        Err(PushError::Unreachable { reason, .. }) => assert!(reason.starts_with("unable to access")),
        e => panic!("{e:?}"),
    }
    assert_eq!(classify(&out("error: cannot lock ref 'refs/remotes/origin/main': Unable to create '/r/.git/refs/remotes/origin/main.lock': File exists.\n", "")), Err(PushError::Locked));
    let ok = Output { ok: true, stdout: b"To /r.git\n*\trefs/heads/main:refs/heads/main\t[new branch]\nDone\n".to_vec(), stderr: vec![] };
    assert_eq!(classify(&ok), Ok(()));
}

#[test]
fn non_invia_un_piano_superato() {
    let (r, bare) = with_remote("push-piano");
    let p = plan(&r.env, &r.dir, None).unwrap();
    r.git(&["checkout", "-qb", "altro"]);
    assert!(matches!(run(&r, &p), Err(PushError::Failed { .. })));
    r.git(&["checkout", "-q", "main"]);
    commit(&r, "b", "nuovo");
    assert!(matches!(run(&r, &p), Err(PushError::Failed { .. })));
    let p = plan(&r.env, &r.dir, None).unwrap();
    r.git(&["config", "remote.origin.pushurl", "../diverso.git"]);
    assert!(matches!(run(&r, &p), Err(PushError::Failed { .. })));
    assert!(r.git_in(&bare, &["branch"]).is_empty());
}

#[test]
fn remoto_locale_push_remote_e_tag_omonimo() {
    let (r, bare) = with_remote("push-config");
    r.git(&["config", "branch.main.remote", "."]);
    r.git(&["config", "branch.main.merge", "refs/heads/locale"]);
    assert!(plan(&r.env, &r.dir, None).is_err());
    r.git(&["remote", "add", "mia/copia", bare.to_str().unwrap()]);
    r.git(&["config", "branch.main.pushRemote", "mia/copia"]);
    r.git(&["tag", "main"]);
    let p = plan(&r.env, &r.dir, None).unwrap();
    assert_eq!((p.branch.as_str(), p.remote.as_str()), ("main", "mia/copia"));
    run(&r, &p).unwrap();
    assert_eq!(r.git_in(&bare, &["log", "--format=%s", "refs/heads/main"]).trim(), "base");
    assert_eq!(r.git(&["config", "branch.main.remote"]).trim(), ".");
    let next = plan(&r.env, &r.dir, None).unwrap();
    assert!(!next.new && !next.link && next.total == 0);
}

#[test]
fn rifiuto_diverso_da_un_branch_indietro() {
    let out = Output { ok: false, stdout: b"!\ta:b\t[rejected] (stale info)\n".to_vec(), stderr: vec![] };
    assert!(matches!(classify(&out), Err(PushError::Rejected { .. })));
}
