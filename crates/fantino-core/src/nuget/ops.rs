//! Comandi del .NET SDK delle operazioni NuGet: restore (REQ-449, REQ-481), elenco dei pacchetti e controllo dei feed
//! (REQ-450 - REQ-454), elenco dei feed (REQ-459). Contattano i feed con `--interactive`, così i gestori delle
//! credenziali possono chiedere l'accesso (REQ-461), e continuano con gli altri feed se uno non risponde (REQ-460).
use super::{
    NugetError, Step,
    feeds::{self, Feed, Feeds},
    listing::{self, Kind, Listing},
    messages::{self, Problem, PromptLine, Prompts, redact},
};
use crate::{build, process::{self, Cancel}};
use std::{ffi::OsString, path::{Path, PathBuf}, time::{Instant, SystemTime}};

/// Cosa serve a un'operazione: `dotnet`, la cartella da cui si lancia e i file su cui lavora.
pub struct Context {
    pub(super) exe: PathBuf,
    pub(super) root: PathBuf,
    pub(super) dir: PathBuf,
    /// La soluzione, o i progetti .NET di una cartella senza soluzione.
    pub(super) targets: Vec<PathBuf>,
    /// Progetti .NET relativi a `root`.
    pub(super) files: Vec<String>,
    /// Versione del .NET SDK. Dal 10.0.100 il .NET SDK fa da solo il restore prima di `dotnet list package`: si spegne
    /// con `--no-restore`, perché lo rifarebbe con tutti i feed del `nuget.config`, anche quelli lasciati fuori (REQ-460).
    pub(super) sdk: (u64, u64, u64),
}

/// Testo di un comando finito.
struct Out {
    ok: bool,
    stdout: String,
    /// Tutto il testo, senza credenziali negli indirizzi: per i motivi e i «Dettagli» (REQ-432, REQ-441).
    text: String,
    /// Tutto il testo com'è: solo per riconoscere i feed nominati (REQ-460), mai per la finestra.
    raw: String,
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
        let mut prompts = Prompts::default();
        let step = &mut *self.step;
        let out = dotnet(self.ctx, args, self.cancel, |line| prompt(step, prompts.line(line, Instant::now())));
        prompt(step, prompts.finish());
        out
    }

    fn problem(&mut self, problem: Problem) {
        (self.step)(Step::Problem { problem });
    }

    /// Feed attivi su una cartella che non esiste, segnalati (REQ-460); i loro nomi.
    fn missing(&mut self, feeds: &[Feed]) -> Vec<String> {
        let mut out = vec![];
        for f in feeds.iter().filter(|f| f.enabled && f.folder.as_ref().is_some_and(|p| !p.is_dir())) {
            self.problem(Problem { feed: f.name.clone(), denied: false, reason: "la cartella non esiste".into() });
            out.push(f.name.clone());
        }
        out
    }

    /// Restore di tutto ciò su cui lavora l'operazione, senza i feed `skip`; i feed che non rispondono non lo fermano
    /// (REQ-460). Restituisce i nomi di quei feed.
    fn restore(&mut self, feeds: &[Feed], skip: &[String]) -> Result<Vec<String>, NugetError> {
        (self.step)(Step::Phase { name: "Restore" });
        let mut failed: Vec<String> = skip.to_vec();
        for target in &self.ctx.targets {
            let mut a = args(&["restore"], target, &["--interactive", "--ignore-failed-sources"]);
            // Su Linux una cartella che non esiste fa fallire il restore anche con `--ignore-failed-sources`: si
            // passano solo gli altri feed.
            a.extend(only(feeds, skip));
            let out = self.dotnet(a)?;
            for p in messages::problems(&out.raw, feeds) {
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
        failed.retain(|f| !skip.contains(f));
        Ok(failed)
    }
}

/// Argomenti `--source` dei feed attivi tranne `skip`; nessuno se non c'è nulla da togliere, o se si toglierebbe tutto.
pub(super) fn only(feeds: &[Feed], skip: &[String]) -> Vec<OsString> {
    let enabled: Vec<&Feed> = feeds.iter().filter(|f| f.enabled).collect();
    let left: Vec<&&Feed> = enabled.iter().filter(|f| !skip.contains(&f.name)).collect();
    if left.len() == enabled.len() || left.is_empty() {
        return vec![];
    }
    left.into_iter().flat_map(|f| [OsString::from("--source"), source(f)]).collect()
}

fn prompt(step: &mut dyn FnMut(Step), line: Option<PromptLine>) {
    match line {
        Some(PromptLine::Text(text)) => step(Step::Prompt { text }),
        Some(PromptLine::End) => step(Step::PromptEnd),
        None => {}
    }
}

/// Esegue `dotnet` con gli argomenti, legato a Fantino e interrotto da `cancel` (REQ-435); `line` riceve le righe man
/// mano. Il testo restituito non ha le credenziali scritte negli indirizzi (REQ-432).
fn dotnet(ctx: &Context, args: Vec<OsString>, cancel: &Cancel, mut line: impl FnMut(&str)) -> Result<Out, NugetError> {
    let mut c = build::command(&ctx.exe, &ctx.dir);
    c.args(args);
    let (mut stdout, mut text) = (String::new(), String::new());
    let status = process::stream(c, cancel, |_| {}, |l, err| {
        text.push_str(l);
        text.push('\n');
        if !err {
            stdout.push_str(l);
            stdout.push('\n');
        }
        line(l);
    });
    if cancel.cancelled() {
        return Err(NugetError::Cancelled);
    }
    match status {
        Ok(status) => Ok(Out { ok: status.success(), stdout, text: redact(text.trim_end()), raw: text }),
        Err(e) if e.kind() == std::io::ErrorKind::Other => Err(NugetError::Failed { reason: e.to_string(), details: String::new() }),
        Err(e) => Err(NugetError::Failed { reason: format!("Il comando dotnet non è partito: {}", crate::document::message(&e)), details: String::new() }),
    }
}

fn args(before: &[&str], target: &Path, after: &[&str]) -> Vec<OsString> {
    before.iter().map(OsString::from).chain([target.as_os_str().to_owned()]).chain(after.iter().map(OsString::from)).collect()
}

/// Feed della configurazione NuGet del progetto, nell'ordine di NuGet (REQ-459).
pub(super) fn list_feeds(ctx: &Context, cancel: &Cancel) -> Result<Feeds, NugetError> {
    let out = dotnet(ctx, ["nuget", "list", "source", "--format", "short"].map(OsString::from).to_vec(), cancel, |_| {})?;
    if !out.ok {
        let reason = messages::first_error(&out.text).map(|(_, t)| t).unwrap_or_else(|| "Impossibile leggere i feed".into());
        return Err(NugetError::Failed { reason, details: out.text });
    }
    let mut found = feeds::describe(&ctx.root, &feeds::configs(&ctx.dir), feeds::parse_short(&out.stdout));
    // Una cartella relativa senza `nuget.config` che la definisce vale rispetto alla cartella da cui si lancia `dotnet`.
    for f in &mut found.feeds {
        if let Some(p) = f.folder.as_mut().filter(|p| p.is_relative()) {
            *p = feeds::folder(&p.to_string_lossy(), Some(&ctx.dir)).unwrap_or_default();
        }
    }
    Ok(found)
}

/// Argomenti di `dotnet list <target> package --format json`, con `--no-restore` se serve, seguiti da `extra`.
fn list(ctx: &Context, target: &Path, extra: &[&str]) -> Vec<OsString> {
    let mut a = args(&["list"], target, &["package", "--format", "json"]);
    if ctx.sdk >= (10, 0, 100) {
        a.push("--no-restore".into());
    }
    a.extend(extra.iter().map(OsString::from));
    a
}

/// Origine da passare a `dotnet` con `--source`: la cartella risolta per un feed locale.
fn source(f: &Feed) -> OsString {
    f.folder.as_ref().map_or_else(|| OsString::from(&f.source), |p| p.as_os_str().to_owned())
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Il risultato del restore contiene errori, per esempio di un restore non riuscito.
fn failed_restore(assets: &Path) -> bool {
    #[derive(serde::Deserialize)]
    struct Assets {
        #[serde(default)]
        logs: Vec<Log>,
    }
    #[derive(serde::Deserialize)]
    struct Log {
        #[serde(default)]
        level: String,
    }
    std::fs::read(assets).ok().and_then(|b| serde_json::from_slice::<Assets>(&b).ok()).is_some_and(|a| a.logs.iter().any(|l| l.level.eq_ignore_ascii_case("error")))
}

/// I risultati del restore mancano, sono più vecchi dei file di progetto o contengono errori (REQ-449). I progetti con
/// packages.config non hanno risultati del restore del .NET SDK.
pub(super) fn stale(ctx: &Context) -> bool {
    ctx.files.iter().map(|f| ctx.root.join(f)).any(|project| {
        let dir = project.parent().unwrap_or(&ctx.root);
        if dir.join("packages.config").is_file() {
            return false;
        }
        let path = dir.join("obj").join("project.assets.json");
        let Some(assets) = modified(&path) else { return true };
        if failed_restore(&path) {
            return true;
        }
        let inputs = ["Directory.Build.props", "Directory.Build.targets", "Directory.Packages.props"].into_iter().filter_map(|n| super::refs::nearest(dir, n));
        std::iter::once(project.clone()).chain(inputs).filter_map(|p| modified(&p)).any(|m| m > assets)
    })
}

/// «Restore» (REQ-481): restore della soluzione o dei progetti .NET della cartella, senza cambiare file di progetto.
pub fn restore(ctx: &Context, cancel: &Cancel, step: &mut dyn FnMut(Step)) -> Result<(), NugetError> {
    let feeds = list_feeds(ctx, cancel)?.feeds;
    let mut r = Runner { ctx, cancel, step };
    let missing = r.missing(&feeds);
    r.restore(&feeds, &missing).map(|_| ())
}

/// Controllo dei pacchetti (REQ-449 - REQ-454): restore se serve, versioni risolte e transitivi, poi versioni nuove
/// (con le pre-release se `prerelease`), vulnerabilità e deprecazioni. Un feed che non risponde si lascia fuori dai
/// comandi successivi e si segnala (REQ-460).
pub fn check(ctx: &Context, prerelease: bool, cancel: &Cancel, step: &mut dyn FnMut(Step)) -> Result<(), NugetError> {
    let feeds = list_feeds(ctx, cancel)?.feeds;
    let mut r = Runner { ctx, cancel, step };
    let mut failed = r.missing(&feeds);
    // Un feed che non ha risposto al restore non si contatta di nuovo: ogni tentativo può durare decine di secondi.
    if stale(ctx) {
        let skip = failed.clone();
        failed.extend(r.restore(&feeds, &skip)?);
    }
    (r.step)(Step::Phase { name: "Controllo dei feed" });
    let mut all = Listing::default();
    for target in &ctx.targets {
        let out = r.dotnet(list(ctx, target, &["--include-transitive"]))?;
        let l = parse(&out, ctx)?;
        all.projects.extend(l.projects);
        all.problems.extend(l.problems);
    }
    (r.step)(Step::Listing { listing: all.clone(), complete: false });
    let mut left: Vec<&Feed> = feeds.iter().filter(|f| f.enabled && !failed.contains(&f.name)).collect();
    let kinds = [(Kind::Outdated, "--outdated"), (Kind::Vulnerable, "--vulnerable"), (Kind::Deprecated, "--deprecated")];
    for (i, (kind, flag)) in kinds.into_iter().enumerate() {
        for target in &ctx.targets {
            let mut extra = vec![flag, "--interactive"];
            extra.push(if kind == Kind::Outdated { if prerelease { "--include-prerelease" } else { "" } } else { "--include-transitive" });
            extra.retain(|a| !a.is_empty());
            // Senza più feed da contattare non c'è nulla da controllare.
            while !left.is_empty() {
                let mut a = list(ctx, target, &extra);
                if left.len() < feeds.iter().filter(|f| f.enabled).count() {
                    for f in &left {
                        a.extend([OsString::from("--source"), source(f)]);
                    }
                }
                let out = r.dotnet(a)?;
                let error = match parse(&out, ctx) {
                    Ok(mut l) => {
                        if kind == Kind::Outdated && !prerelease {
                            listing::stable_only(&mut l);
                        }
                        listing::merge(&mut all, l, kind);
                        break;
                    }
                    Err(e) => e,
                };
                let found: Vec<Problem> = messages::problems(&out.raw, &feeds).into_iter().filter(|p| left.iter().any(|f| f.name == p.feed)).collect();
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

/// Il .NET SDK 10.0.1xx e 10.0.2xx non elenca i pacchetti di un progetto con un framework di piattaforma e riferimenti
/// con condizioni su `TargetFramework`: risponde che il restore manca anche subito dopo un restore riuscito (con il
/// 10.0.115 su Linux sì, con il 10.0.300 su Windows e il 10.0.405 su Linux no). L'errore non ha un codice e il testo
/// dipende dalla lingua: il caso si riconosce dalla versione e dal progetto (REQ-441).
pub(super) fn sdk_cannot_list(ctx: &Context, file: &str) -> bool {
    (10, 0, 100) <= ctx.sdk && ctx.sdk < (10, 0, 300) && super::refs::platform_conditions(&ctx.root, file)
}

/// Elenco di un comando, o il suo errore con il motivo (REQ-441). Gli errori dei singoli progetti restano
/// nell'elenco, tranne quelli dei progetti con packages.config, che `dotnet list package` non legge (REQ-457); un
/// comando non riuscito senza nessun errore che lo spieghi è un errore.
fn parse(out: &Out, ctx: &Context) -> Result<Listing, NugetError> {
    let failed = |reason: String| {
        let reason = redact(&reason);
        let reason = messages::first_error(&out.text).map(|(_, t)| t).filter(|_| reason.is_empty() || reason.starts_with("error")).unwrap_or(reason);
        let reason = if reason.is_empty() { "Il comando dotnet non è riuscito".into() } else { reason };
        NugetError::Failed { reason, details: out.text.clone() }
    };
    let mut l = listing::parse(&out.stdout, &ctx.root).map_err(failed)?;
    listing::written_frameworks(&mut l, |file| super::refs::declared_frameworks(&ctx.root, file));
    let explained = !l.problems.is_empty();
    l.problems.retain(|p| !ctx.root.join(&p.file).parent().is_some_and(|d| d.join("packages.config").is_file()));
    for p in &mut l.problems {
        p.text = if sdk_cannot_list(ctx, &p.file) {
            format!("il .NET SDK {}.{}.{} non riesce a elencare i pacchetti di un progetto con un framework di piattaforma (per esempio -windows o -browser) e riferimenti con condizioni su TargetFramework: aggiorna il .NET SDK (con il 10.0.300 o successivo funziona)", ctx.sdk.0, ctx.sdk.1, ctx.sdk.2)
        } else {
            redact(&p.text)
        };
    }
    if !out.ok && !explained {
        return Err(failed(String::new()));
    }
    Ok(l)
}
