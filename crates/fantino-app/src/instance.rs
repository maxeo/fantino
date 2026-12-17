//! Un solo Fantino per cartella dei dati (REQ-39): il primo lancio tiene un lucchetto e ascolta, i successivi
//! gli passano il percorso e terminano subito.
use fantino_core::startup::{self, MAX_MESSAGE};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions, TryLockError},
    io::Read,
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(windows)]
#[path = "instance_windows.rs"]
pub(crate) mod channel;
#[cfg(unix)]
#[path = "instance_unix.rs"]
mod channel;

/// Quanto aspetta il secondo lancio che il primo lo ascolti.
const PATIENCE: Duration = Duration::from_secs(3);

/// Progetto da aprire, o messaggio per la barra di stato (REQ-37, REQ-38). Vale per l'avvio e per i lanci successivi.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Launch {
    pub path: Option<PathBuf>,
    pub warning: Option<String>,
    /// Percorso chiesto che non si può aprire: la sua scheda può avere testo non salvato (REQ-30).
    pub asked: Option<PathBuf>,
}

impl Launch {
    pub fn new(path: Option<PathBuf>) -> Self {
        match path.map(|p| (startup::check(&p), p)) {
            Some((Ok(()), p)) => Launch { path: Some(p), ..Launch::default() },
            Some((Err(w), p)) => Launch { path: None, warning: Some(w), asked: Some(p) },
            None => Launch::default(),
        }
    }
}

pub enum Claim {
    /// Questo è il primo lancio: dal canale arrivano i percorsi dei successivi.
    First(mpsc::Receiver<Option<PathBuf>>),
    /// Il percorso è stato consegnato al primo lancio.
    Delivered,
    /// Il primo lancio non risponde: si rinuncia senza restare bloccati.
    Unanswered,
}

/// Decide se questo è il primo Fantino per la cartella `data`; altrimenti gli consegna `path`.
pub fn claim(data: &Path, path: Option<&Path>) -> Claim {
    let (tx, rx) = mpsc::channel();
    if data.as_os_str().is_empty() || std::fs::create_dir_all(data).is_err() {
        return Claim::First(rx);
    }
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default();
    let name = channel::name(data, &startup::instance_key(data, &user));
    let message = startup::encode(path);
    // Un lucchetto esistente può essere in sola lettura. Non si scrive mai nel file.
    let file = data.join("istanza.lock");
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(&file).or_else(|_| File::open(&file));
    let Ok(lock) = lock else {
        // Su Windows si può riconoscere il proprietario della pipe anche senza il lucchetto.
        #[cfg(windows)]
        if channel::send(&name, &message).is_ok() {
            return Claim::Delivered;
        }
        return Claim::First(rx);
    };
    let end = Instant::now() + PATIENCE;
    loop {
        match lock.try_lock() {
            Ok(()) => return first(lock, &name, tx, rx),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(_)) => return Claim::First(rx),
        }
        // Il primo lancio può essere ancora in partenza o tra un ascolto e l'altro: si riprova per poco.
        if channel::send(&name, &message).is_ok() {
            return Claim::Delivered;
        }
        if Instant::now() > end {
            return Claim::Unanswered;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn first(lock: File, name: &channel::Name, tx: mpsc::Sender<Option<PathBuf>>, rx: mpsc::Receiver<Option<PathBuf>>) -> Claim {
    // Il lucchetto resta per tutta la vita del processo e il sistema lo libera anche dopo una chiusura improvvisa.
    std::mem::forget(lock);
    channel::listen(name, tx);
    Claim::First(rx)
}

/// Legge un messaggio di un altro lancio, al massimo `MAX_MESSAGE` byte: ciò che non torna si scarta.
fn receive(stream: impl Read, tx: &mpsc::Sender<Option<PathBuf>>) {
    let mut bytes = Vec::new();
    if stream.take(MAX_MESSAGE as u64 + 1).read_to_end(&mut bytes).is_err() || bytes.len() > MAX_MESSAGE {
        return;
    }
    if let Some(path) = startup::decode(&bytes) {
        let _ = tx.send(path);
    }
}

/// Richieste arrivate e non ancora lette dall'interfaccia.
#[derive(Default)]
pub struct Requests(Mutex<Vec<Launch>>);

/// Porta in primo piano la finestra e avvisa l'interfaccia a ogni lancio successivo.
pub fn forward(handle: AppHandle, rx: mpsc::Receiver<Option<PathBuf>>) {
    thread::spawn(move || {
        for path in rx {
            let launch = Launch::new(path);
            handle.state::<Requests>().0.lock().unwrap().push(launch);
            if let Some(w) = handle.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            let _ = handle.emit("open-request", ());
        }
    });
}

/// Richieste dei lanci successivi, da eseguire una alla volta.
#[tauri::command]
pub fn take_requests(requests: State<Requests>) -> Vec<Launch> {
    std::mem::take(&mut *requests.0.lock().unwrap())
}
