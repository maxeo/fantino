//! Comandi del .NET SDK delle operazioni NuGet: restore (REQ-449, REQ-481), elenco dei pacchetti e controllo dei feed
//! (REQ-450 - REQ-454), elenco dei feed (REQ-459). Contattano i feed con `--interactive`, così i gestori delle
//! credenziali possono chiedere l'accesso (REQ-461), e continuano con gli altri feed se uno non risponde (REQ-460).
use super::{
    NugetError, Step,
    feeds::{self, Feed, Feeds},
    listing::{self, Kind, Listing},
    messages::{self, Problem},
};
use crate::{build, process::{self, Cancel}};
use std::{ffi::OsString, path::{Path, PathBuf}, time::SystemTime};

/// Cosa serve a un'operazione: `dotnet`, la cartella da cui si lancia e i file su cui lavora.
pub struct Context {
    pub(super) exe: PathBuf,
    pub(super) root: PathBuf,
    pub(super) dir: PathBuf,
    /// La soluzione, o i progetti .NET di una cartella senza soluzione.
    pub(super) targets: Vec<PathBuf>,
    /// Progetti .NET relativi a `root`.
    pub(super) files: Vec<String>,
}

/// Testo di un comando finito.
struct Out {
    ok: bool,
    stdout: String,
    text: String,
}

/// Comandi di un'operazione, interrotti tutti da «Annulla».
struct Runner<'a> {
    ctx: &'a Context,
    cancel: &'a Cancel,
    step: &'a mut dyn FnMut(Step),
}

impl Runner<'_> {
    /// Esegue `dotnet` con gli argomenti, legato a Fantino; manda alla finestra le richieste di accesso (REQ-461).
    fn dotnet(&mut self, args: Vec<OsString>) -> Result<Out, NugetError> {
        let mut c = build::command(&self.ctx.exe, &self.ctx.dir);
        c.args(args);
        let (mut stdout, mut text) = (String::new(), String::new());
        let mut prompting = false;
        let step = &mut self.step;
        let status = process::stream(c, self.cancel, |line, err| {
            text.push_str(line);
            text.push('\n');
            if !err {
                stdout.push_str(line);
                stdout.push('\n');
            }
            if let Some(m) = messages::credential(line) {
                step(Step::Prompt { text: m.to_string() });
                prompting = true;
            } else if prompting && !line.trim().is_empty() {
                // L'operazione va avanti: la richiesta non vale più.
                step(Step::PromptEnd);
                prompting = false;
            }
        });
        if prompting {
            (self.step)(Step::PromptEnd);
        }
        if self.cancel.cancelled() {
            return Err(NugetError::Cancelled);
        }
        match status {
            Ok(status) => Ok(Out { ok: status.success(), stdout, text: text.trim_end().to_string() }),
            Err(e) if e.kind() == std::io::ErrorKind::Other => Err(NugetError::Failed { reason: e.to_string(), details: String::new() }),
            Err(e) => Err(NugetError::Failed { reason: format!("Il comando dotnet non è partito: {}", crate::document::message(&e)), details: String::new() }),
        }
    }

    fn problem(&mut self, problem: Problem) {
        (self.step)(Step::Problem { problem });
    }

    /// Restore di tutto ciò su cui lavora l'operazione; i feed che non rispondono non lo fermano (REQ-460). Restituisce
    /// i nomi di quei feed.
    fn restore(&mut self, feeds: &[Feed]) -> Result<Vec<String>, NugetError> {
        (self.step)(Step::Phase { name: "Restore" });
        let mut failed: Vec<String> = vec![];
        for target in &self.ctx.targets {
            let out = self.dotnet(args(&["restore"], target, &["--interactive", "--ignore-failed-sources"]))?;
            for p in messages::problems(&out.text, feeds) {
                if !failed.contains(&p.feed) {
                    failed.push(p.feed.clone());
                    self.problem(p);
                }
            }
            if !out.ok {
                let reason = messages::first_error(&out.text).map(|(_, t)| t).unwrap_or_else(|| "Il restore non è riuscito".into());
                return Err(NugetError::Restore { reason, details: out.text });
            }
        }
        Ok(failed)
    }
}

fn args(before: &[&str], target: &Path, after: &[&str]) -> Vec<OsString> {
    before.iter().map(OsString::from).chain([target.as_os_str().to_owned()]).chain(after.iter().map(OsString::from)).collect()
}

/// Feed della configurazione NuGet del progetto, nell'ordine di NuGet (REQ-459).
pub(super) fn list_feeds(ctx: &Context, cancel: Option<&Cancel>) -> Result<Feeds, NugetError> {
    let mut c = build::command(&ctx.exe, &ctx.dir);
    c.args(["nuget", "list", "source", "--format", "short"]);
    let out = process::run(c, None, cancel, |_| {}).map_err(|e| NugetError::Failed { reason: format!("Il comando dotnet non è partito: {}", crate::document::message(&e)), details: String::new() })?;
    if cancel.is_some_and(Cancel::cancelled) {
        return Err(NugetError::Cancelled);
    }
    let text = out.text();
    if !out.ok {
        let reason = messages::first_error(&text).map(|(_, t)| t).unwrap_or_else(|| "Impossibile leggere i feed".into());
        return Err(NugetError::Failed { reason, details: text });
    }
    let listed = feeds::parse_short(&String::from_utf8_lossy(&out.stdout));
    Ok(feeds::describe(&ctx.root, &feeds::configs(&ctx.dir), listed))
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// I risultati del restore mancano o sono più vecchi dei file di progetto (REQ-449). I progetti con packages.config
/// non hanno risultati del restore del .NET SDK.
pub(super) fn stale(ctx: &Context) -> bool {
    ctx.files.iter().map(|f| ctx.root.join(f)).any(|project| {
        let dir = project.parent().unwrap_or(&ctx.root);
        if dir.join("packages.config").is_file() {
            return false;
        }
        let Some(assets) = modified(&dir.join("obj").join("project.assets.json")) else { return true };
        let inputs = ["Directory.Build.props", "Directory.Build.targets", "Directory.Packages.props"].into_iter().filter_map(|n| super::refs::nearest(dir, n));
        std::iter::once(project.clone()).chain(inputs).filter_map(|p| modified(&p)).any(|m| m > assets)
    })
}

/// «Restore» (REQ-481): restore della soluzione o dei progetti .NET della cartella, senza cambiare file di progetto.
pub fn restore(ctx: &Context, cancel: &Cancel, step: &mut dyn FnMut(Step)) -> Result<(), NugetError> {
    let feeds = list_feeds(ctx, Some(cancel))?;
    Runner { ctx, cancel, step }.restore(&feeds.feeds).map(|_| ())
}

/// Controllo dei pacchetti (REQ-449 - REQ-454): restore se serve, versioni risolte e transitivi, poi versioni nuove
/// (con le pre-release se `prerelease`), vulnerabilità e deprecazioni. Un feed che non risponde si lascia fuori dai
/// comandi successivi e si segnala (REQ-460).
pub fn check(ctx: &Context, prerelease: bool, cancel: &Cancel, step: &mut dyn FnMut(Step)) -> Result<(), NugetError> {
    let feeds = list_feeds(ctx, Some(cancel))?.feeds;
    let mut r = Runner { ctx, cancel, step };
    let mut failed = vec![];
    for f in feeds.iter().filter(|f| f.enabled && !f.source.contains("://") && !Path::new(&f.source).is_dir()) {
        r.problem(Problem { feed: f.name.clone(), denied: false, reason: "la cartella non esiste".into() });
        failed.push(f.name.clone());
    }
    // Un feed che non ha risposto al restore non si contatta di nuovo: ogni tentativo può durare decine di secondi.
    if stale(ctx) {
        failed.extend(r.restore(&feeds)?);
    }
    (r.step)(Step::Phase { name: "Controllo dei feed" });
    let mut all = Listing::default();
    for target in &ctx.targets {
        let out = r.dotnet(args(&["list"], target, &["package", "--format", "json", "--include-transitive"]))?;
        all.projects.extend(parse(&out, &ctx.root)?.projects);
    }
    (r.step)(Step::Listing { listing: all.clone(), complete: false });
    let mut left: Vec<&Feed> = feeds.iter().filter(|f| f.enabled && !failed.contains(&f.name)).collect();
    let kinds = [(Kind::Outdated, "--outdated"), (Kind::Vulnerable, "--vulnerable"), (Kind::Deprecated, "--deprecated")];
    for (i, (kind, flag)) in kinds.into_iter().enumerate() {
        for target in &ctx.targets {
            let mut extra = vec!["package", "--format", "json", flag, "--interactive"];
            extra.push(if kind == Kind::Outdated { if prerelease { "--include-prerelease" } else { "" } } else { "--include-transitive" });
            extra.retain(|a| !a.is_empty());
            // Senza più feed da contattare non c'è nulla da controllare.
            while !left.is_empty() {
                let mut a = args(&["list"], target, &extra);
                if left.len() < feeds.iter().filter(|f| f.enabled).count() {
                    for f in &left {
                        a.extend([OsString::from("--source"), OsString::from(&f.source)]);
                    }
                }
                let out = r.dotnet(a)?;
                let error = match parse(&out, &ctx.root) {
                    Ok(l) => {
                        listing::merge(&mut all, l, kind);
                        break;
                    }
                    Err(e) => e,
                };
                let found: Vec<Problem> = messages::problems(&out.text, &feeds).into_iter().filter(|p| left.iter().any(|f| f.name == p.feed)).collect();
                if found.is_empty() {
                    return Err(error);
                }
                for p in found {
                    left.retain(|f| f.name != p.feed);
                    r.problem(p);
                }
            }
        }
        (r.step)(Step::Listing { listing: all.clone(), complete: i == kinds.len() - 1 });
    }
    Ok(())
}

/// Elenco di un comando, o il suo errore con il motivo (REQ-441).
fn parse(out: &Out, root: &Path) -> Result<Listing, NugetError> {
    listing::parse(&out.stdout, root).map_err(|reason| {
        let reason = messages::first_error(&out.text).map(|(_, t)| t).filter(|_| reason.is_empty() || reason.starts_with("error")).unwrap_or(reason);
        let reason = if reason.is_empty() { "Il comando dotnet non è riuscito".into() } else { reason };
        NugetError::Failed { reason, details: out.text.clone() }
    })
}
