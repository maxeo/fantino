//! Repository finte per le prove, con una configurazione globale propria: quella dell'utente non conta e non cambia.
use crate::process::{self, Env};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Repo {
    pub dir: PathBuf,
    pub env: Env,
}

/// Cartella temporanea vuota per la prova `name`.
pub fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fantino-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

impl Repo {
    /// Repository nuova in `dir`; `identity` falso: Git non sa con quale nome firmare i commit.
    pub fn new(dir: PathBuf, identity: bool) -> Repo {
        fs::create_dir_all(&dir).unwrap();
        let global = dir.with_extension("gitconfig");
        let who = if identity { "[user]\n\tname = Anna Rossi\n\temail = anna@example.invalid\n" } else { "" };
        fs::write(&global, format!("[init]\n\tdefaultBranch = main\n[core]\n\tautocrlf = false\n\tquotepath = false\n{who}")).unwrap();
        let env: Env = vec![("GIT_CONFIG_GLOBAL".into(), global.into()), ("GIT_CONFIG_NOSYSTEM".into(), "1".into())];
        let r = Repo { dir, env };
        r.git(&["init", "-q"]);
        r
    }

    /// Comando Git che deve riuscire; restituisce lo standard output.
    pub fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.dir, args)
    }

    pub fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let mut c = process::command(dir, &self.env);
        c.args(args);
        let o = process::run(c, None, None, |_| {}).unwrap();
        assert!(o.ok, "git {args:?}: {}", o.text());
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    pub fn write(&self, rel: &str, text: &str) {
        let p = self.dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    /// Hook della repository che esegue `body` con sh.
    pub fn hook(&self, name: &str, body: &str) {
        hook_in(&self.dir.join(".git/hooks"), name, body);
    }
}

pub fn hook_in(dir: &Path, name: &str, body: &str) {
    fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
