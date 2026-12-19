//! Impostazioni e aggiornamenti (REQ-419 - REQ-424). Le scelte stanno in `impostazioni.json` nella cartella dei dati; il
//! programma di installazione scaricato va in `aggiornamenti` e parte solo dopo il controllo della firma, quando Fantino
//! esce, perché Windows non lascia sostituire un eseguibile in uso.
use crate::updatenet;
use fantino_core::update::{self, Action, Channel, Frequency, Release, Settings};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{State, ipc::Channel as Progress};

/// Limiti delle risposte: l'elenco delle release, `update.json` e il programma di installazione.
const LIST_LIMIT: u64 = 8 << 20;
const DESCRIPTOR_LIMIT: u64 = 64 << 10;
const INSTALLER_LIMIT: u64 = 512 << 20;

/// La versione completa scritta dalla CI, come nel nome dei pacchetti e nel tag (REQ-424).
pub fn installed() -> String {
    option_env!("FANTINO_VERSION").filter(|v| !v.is_empty()).unwrap_or(env!("CARGO_PKG_VERSION")).to_string()
}

/// Come è installato Fantino: solo il programma di installazione di Windows si aggiorna da Fantino (REQ-423). Lo si
/// riconosce dal programma di disinstallazione di Inno Setup accanto all'eseguibile.
fn kind() -> &'static str {
    if !cfg!(windows) {
        return "linux";
    }
    let installer = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("unins000.exe").is_file()));
    if installer == Some(true) { "installer" } else { "portable" }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Programma di installazione scaricato e controllato.
struct Ready {
    version: String,
    file: PathBuf,
    signature: String,
}

#[derive(Default)]
struct Inner {
    settings: Settings,
    /// Ultima versione nuova trovata, con i suoi file.
    found: Option<Release>,
    ready: Option<Ready>,
    /// Installazione da fare all'uscita, e se riaprire Fantino dopo.
    pending: Option<bool>,
    downloading: bool,
}

pub struct Updates {
    file: PathBuf,
    dir: PathBuf,
    state: Mutex<Inner>,
}

impl Updates {
    pub fn new(data: &Path) -> Updates {
        let dir = data.join("aggiornamenti");
        // I programmi di installazione delle volte precedenti non servono più; uno ancora in esecuzione resta.
        let old = dir.clone();
        std::thread::spawn(move || {
            let _ = std::fs::remove_dir_all(old);
        });
        let file = data.join("impostazioni.json");
        let settings = Settings::read(&file);
        Updates { file, dir, state: Mutex::new(Inner { settings, ..Default::default() }) }
    }

    /// All'uscita di Fantino avvia l'installazione chiesta, se c'è (REQ-423).
    pub fn on_exit(&self) {
        let s = self.state.lock().unwrap();
        let (Some(restart), Some(ready)) = (s.pending, s.ready.as_ref()) else { return };
        // Il file si controlla ancora: tra il download e l'uscita poteva cambiare.
        let ok = std::fs::File::open(&ready.file).map_err(|e| e.to_string()).and_then(|mut f| update::verify(&mut f, &ready.signature));
        if ok.is_ok() {
            // Il registro sta fuori da `aggiornamenti`, che si svuota all'avvio successivo.
            start_installer(&ready.file, restart, &self.file.with_file_name("installazione.log"));
        }
    }
}

/// Avvia il programma di installazione in silenzio, staccato da Fantino. Aspetta che Fantino sia chiuso
/// (`/ATTENDI`), non installa Git senza chiederlo e riapre Fantino solo se `restart`.
fn start_installer(file: &Path, restart: bool, log: &Path) {
    let spawn = |flags: u32| {
        let mut c = std::process::Command::new(file);
        c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/ATTENDI=1", "/MERGETASKS=!git"]);
        c.arg(if restart { "/RIAPRI=1" } else { "/RIAPRI=0" });
        c.arg(format!("/LOG={}", log.display()));
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, flags);
        #[cfg(not(windows))]
        let _ = flags;
        c.spawn().is_ok()
    };
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP, e fuori da un eventuale job di chi ha avviato Fantino.
    let _ = spawn(0x0000_0008 | 0x0000_0200 | 0x0100_0000) || spawn(0x0000_0008 | 0x0000_0200);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    version: String,
    /// `installer`, `portable` o `linux`.
    kind: &'static str,
    frequency: Frequency,
    channel: Channel,
    action: Action,
    last_check: Option<u64>,
    /// Versione già scaricata e controllata.
    ready: Option<String>,
    /// Vero se la versione scaricata si installerà alla chiusura.
    on_close: bool,
}

fn info(s: &Inner) -> Info {
    let version = installed();
    Info {
        channel: s.settings.channel_for(&version),
        version,
        kind: kind(),
        frequency: s.settings.frequency,
        action: s.settings.action,
        last_check: s.settings.last_check,
        ready: s.ready.as_ref().map(|r| r.version.clone()),
        on_close: s.pending == Some(false),
    }
}

/// Con «Scarica e installa alla chiusura di Fantino» la versione pronta si installa uscendo, senza riaprire Fantino.
fn follow_action(s: &mut Inner) {
    let on_close = s.settings.action == Action::InstallOnClose && s.ready.is_some() && kind() == "installer";
    if s.pending != Some(true) {
        s.pending = on_close.then_some(false);
    }
}

#[tauri::command]
pub fn update_info(u: State<Updates>) -> Info {
    info(&u.state.lock().unwrap())
}

/// Ogni scelta vale subito e resta (REQ-419).
#[tauri::command]
pub fn update_save(u: State<Updates>, frequency: Frequency, channel: Channel, action: Action) -> Result<Info, String> {
    let mut s = u.state.lock().unwrap();
    let mut settings = s.settings.clone();
    settings.frequency = frequency;
    // Il canale resta «quello della versione installata» finché l'utente non ne sceglie un altro.
    if Some(channel) != settings.channel && (settings.channel.is_some() || channel != Channel::of(&installed())) {
        settings.channel = Some(channel);
    }
    settings.action = action;
    settings.write(&u.file)?;
    s.settings = settings;
    follow_action(&mut s);
    Ok(info(&s))
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Outcome {
    /// Il controllo automatico non è ancora da fare.
    NotDue,
    Current,
    New { release: Release },
}

/// Cerca una versione nuova (REQ-421). Il controllo automatico (`manual` falso) si fa solo quando è il momento; quello
/// chiesto dall'utente propone anche una versione saltata.
#[tauri::command(async)]
pub fn update_check(u: State<Updates>, manual: bool, startup: bool) -> Result<Outcome, String> {
    let (settings, version) = (u.state.lock().unwrap().settings.clone(), installed());
    if !manual && !settings.due(now(), startup) {
        return Ok(Outcome::NotDue);
    }
    let body = updatenet::get(&updatenet::releases_url(), true, LIST_LIMIT)?;
    let list = update::parse(&String::from_utf8_lossy(&body))?;
    let skipped = if manual { &[][..] } else { &settings.skipped[..] };
    let found = update::newest(&list, &version, settings.channel_for(&version), skipped).cloned();
    let mut s = u.state.lock().unwrap();
    s.settings.last_check = Some(now());
    let _ = s.settings.write(&u.file);
    s.found = found.clone();
    Ok(found.map_or(Outcome::Current, |release| Outcome::New { release }))
}

/// «Salta questa versione»: non si propone più, e se era pronta per la chiusura non si installa.
#[tauri::command]
pub fn update_skip(u: State<Updates>, version: String) -> Result<(), String> {
    let mut s = u.state.lock().unwrap();
    if !s.settings.skipped.contains(&version) {
        s.settings.skipped.push(version.clone());
    }
    if s.ready.as_ref().is_some_and(|r| r.version == version) {
        s.ready = None;
        s.pending = None;
    }
    let settings = s.settings.clone();
    drop(s);
    settings.write(&u.file)
}

/// Scarica il programma di installazione della versione trovata e ne controlla la firma (REQ-423, REQ-424); se qualcosa
/// non riesce lo dice e non resta nulla. `progress` riceve i byte arrivati e quelli attesi.
#[tauri::command(async)]
pub fn update_download(u: State<Updates>, version: String, progress: Progress<(u64, Option<u64>)>) -> Result<Info, String> {
    let release = {
        let mut s = u.state.lock().unwrap();
        if kind() != "installer" {
            return Err("questa versione di Fantino non si aggiorna da sola".into());
        }
        if s.ready.as_ref().is_some_and(|r| r.version == version) {
            return Ok(info(&s));
        }
        if s.downloading {
            return Err("download già in corso".into());
        }
        let release = s.found.clone().filter(|r| r.version == version).ok_or("versione non trovata: cerca di nuovo gli aggiornamenti")?;
        s.downloading = true;
        release
    };
    let result = fetch(&u.dir, &release, &progress);
    let mut s = u.state.lock().unwrap();
    s.downloading = false;
    let ready = result?;
    s.ready = Some(ready);
    follow_action(&mut s);
    Ok(info(&s))
}

fn fetch(dir: &Path, release: &Release, progress: &Progress<(u64, Option<u64>)>) -> Result<Ready, String> {
    let asset = |name: &str| release.assets.iter().find(|a| a.name == name).map(|a| a.url.clone());
    let url = asset(update::DESCRIPTOR).ok_or_else(|| format!("la release non contiene {}", update::DESCRIPTOR))?;
    let d = update::descriptor(&String::from_utf8_lossy(&updatenet::get(&url, false, DESCRIPTOR_LIMIT)?), release)?;
    let url = asset(&d.windows.file).ok_or_else(|| format!("la release non contiene {}", d.windows.file))?;
    let fail = |e: std::io::Error| format!("impossibile scrivere il file scaricato: {}", fantino_core::document::message(&e));
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(fail)?;
    let part = dir.join(format!("{}.part", d.windows.file));
    let file = dir.join(&d.windows.file);
    let checked = updatenet::download(&url, &part, INSTALLER_LIMIT, |done, total| {
        let _ = progress.send((done, total));
    })
    .and_then(|()| {
        let mut f = std::fs::File::open(&part).map_err(fail)?;
        update::verify(&mut f, &d.windows.signature).map_err(|e| format!("controllo della firma non riuscito: {e}"))
    })
    .and_then(|()| std::fs::rename(&part, &file).map_err(fail));
    if let Err(e) = checked {
        let _ = std::fs::remove_dir_all(dir);
        return Err(e);
    }
    Ok(Ready { version: release.version.clone(), file, signature: d.windows.signature })
}

/// «Installa e riavvia»: l'installazione parte quando Fantino esce, dopo le conferme della chiusura (REQ-423).
#[tauri::command]
pub fn update_arm(u: State<Updates>, version: String) -> Result<(), String> {
    let mut s = u.state.lock().unwrap();
    if !s.ready.as_ref().is_some_and(|r| r.version == version) {
        return Err("aggiornamento non ancora scaricato".into());
    }
    s.pending = Some(true);
    Ok(())
}

/// La chiusura è stata annullata: si torna a quanto deciso dalle impostazioni.
#[tauri::command]
pub fn update_disarm(u: State<Updates>) {
    let mut s = u.state.lock().unwrap();
    s.pending = None;
    follow_action(&mut s);
}
