//! Gli hook possono rifiutare il merge prima che cambi la cartella di lavoro (REQ-190).
use super::{Git, PullError, failed, repo};
use std::fs;

pub(super) fn check(g: &Git, place: &repo::Place, tree: &str, message: &[u8]) -> Result<Vec<u8>, PullError> {
    let io = |e: std::io::Error| failed(crate::document::message(&e), None);
    let dir = crate::commit::temporary(&place.git_dir).map_err(io)?;
    let result = (|| {
        // Gli hook vedono l'indice del merge, senza le versioni preparate dall'utente.
        let mut env = g.env.clone();
        env.push(("GIT_INDEX_FILE".into(), dir.join("index").into()));
        env.push(("GIT_EDITOR".into(), ":".into()));
        let tmp = Git { top: g.top, env: &env };
        let run = |args: &[&str]| {
            let out = tmp.run(args, None)?;
            if out.ok { Ok(()) } else { Err(failed("Git ha rifiutato il merge", Some(&out))) }
        };
        run(&["read-tree", tree])?;
        run(&["hook", "run", "--ignore-missing", "pre-merge-commit"])?;
        let file = dir.join("MERGE_MSG");
        fs::write(&file, message).map_err(io)?;
        let path = file.to_string_lossy().replace('\\', "/");
        run(&["hook", "run", "--ignore-missing", "prepare-commit-msg", "--", &path, "merge"])?;
        run(&["hook", "run", "--ignore-missing", "commit-msg", "--", &path])?;
        if tmp.text(&["write-tree"]).as_deref() != Some(tree) {
            return Err(failed("Un hook ha cambiato l'indice del merge. Esegui il pull con un altro programma.", None));
        }
        fs::read(file).map_err(io)
    })();
    let _ = fs::remove_dir_all(dir);
    result
}
