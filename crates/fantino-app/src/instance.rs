//! Un solo Fantino per cartella dei dati (REQ-39): il primo lancio tiene un lucchetto e ascolta, i successivi
//! gli passano il percorso e terminano subito. Sullo stesso canale arrivano i comandi degli agenti (REQ-373).
use fantino_core::agents::{args, wire::{self, Reply, Request}};
use fantino_core::startup::{self, MAX_MESSAGE};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions, TryLockError},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, atomic::{AtomicUsize, Ordering}, mpsc},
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
/// Tempo per ricevere il testo di una richiesta di un agente, dopo l'intestazione.
const BODY: Duration = Duration::from_secs(30);
/// Tempo massimo per la risposta dell'interfaccia, che può aspettare una conferma dell'utente (REQ-104).
pub(crate) const ANSWER: Duration = Duration::from_secs(600);
/// Tempo per scrivere la risposta a chi l'ha chiesta.
const REPLY: Duration = Duration::from_secs(30);
/// Chi manda un comando aspetta la risposta al massimo per questo tempo.
pub(crate) const CLIENT_WAIT: Duration = Duration::from_secs(660);
/// Collegamenti aperti insieme al massimo: oltre si chiudono subito, così chi non legge non blocca gli altri lanci.
const MAX_CONNECTIONS: usize = 8;
static OPEN: AtomicUsize = AtomicUsize::new(0);

/// Posto per un collegamento, liberato alla fine.
pub(crate) struct Ticket;
impl Ticket {
    pub(crate) fn take() -> Option<Ticket> {
        (OPEN.fetch_add(1, Ordering::SeqCst) < MAX_CONNECTIONS).then_some(Ticket).or_else(|| {
            OPEN.fetch_sub(1, Ordering::SeqCst);
            None
        })
    }
}
impl Drop for Ticket {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::SeqCst);
    }
}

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

/// Messaggio di un altro processo: un lancio successivo o il comando di un agente, che aspetta la risposta.
pub enum Message {
    Open(Option<PathBuf>),
    /// Il comando vale fino alla scadenza: dopo non si esegue più.
    Agent(Request, mpsc::Sender<Reply>, Instant),
}

pub enum Claim {
    /// Questo è il primo lancio: dal canale arrivano i percorsi dei successivi e i comandi degli agenti.
    First(mpsc::Receiver<Message>),
    /// Il percorso è stato consegnato al primo lancio.
    Delivered,
    /// Il primo lancio non risponde: si rinuncia senza restare bloccati.
    Unanswered,
}

/// Cartella dei dati: FANTINO_DATA serve alle prove automatiche, per non toccare l'elenco dell'utente, ed è anche un
/// altro Fantino con un altro canale.
pub fn data_folder(cwd: &Path) -> PathBuf {
    std::env::var_os("FANTINO_DATA")
        .map(|d| startup::absolute(cwd, Path::new(&d)))
        .or_else(|| Some(dirs::data_local_dir()?.join("net.maxeo.fantino")))
        .unwrap_or_default()
}

fn channel_name(data: &Path) -> channel::Name {
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default();
    channel::name(data, &startup::instance_key(data, &user))
}

/// Decide se questo è il primo Fantino per la cartella `data`; altrimenti gli consegna `path`.
pub fn claim(data: &Path, path: Option<&Path>) -> Claim {
    let (tx, rx) = mpsc::channel();
    if data.as_os_str().is_empty() || std::fs::create_dir_all(data).is_err() {
        return Claim::First(rx);
    }
    let name = channel_name(data);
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

fn first(lock: File, name: &channel::Name, tx: mpsc::Sender<Message>, rx: mpsc::Receiver<Message>) -> Claim {
    // Il lucchetto resta per tutta la vita del processo e il sistema lo libera anche dopo una chiusura improvvisa.
    std::mem::forget(lock);
    channel::listen(name, tx);
    Claim::First(rx)
}

/// Collegamento accettato, con una scadenza assoluta per leggere e scrivere.
pub(crate) trait Conn: Read + Write {
    fn deadline(&mut self, at: Instant);
}

/// Legge un messaggio di un altro processo. Ciò che non torna si scarta; un comando di un agente riceve la risposta.
fn receive(mut stream: impl Conn, tx: &mpsc::Sender<Message>) {
    let mut head = [0; 10];
    if stream.read_exact(&mut head).is_err() {
        return;
    }
    if head == wire::MAGIC {
        stream.deadline(Instant::now() + BODY);
        let Ok(body) = wire::read_frame(&mut stream) else { return };
        let reply = match wire::decode_request(&body) {
            None => Reply::unreachable("Richiesta non valida"),
            Some(r) => match args::check(&r) {
                Err(e) => e,
                Ok(()) => {
                    let (rtx, rrx) = mpsc::channel();
                    let until = Instant::now() + ANSWER;
                    let _ = tx.send(Message::Agent(r, rtx, until));
                    // Alla scadenza il comando esce anche dalla coda dell'interfaccia.
                    rrx.recv_timeout(until.saturating_duration_since(Instant::now())).unwrap_or_else(|_| Reply::failed("Fantino non ha risposto"))
                }
            },
        };
        stream.deadline(Instant::now() + REPLY);
        let _ = wire::write_reply(&mut stream, &reply);
        return;
    }
    let mut bytes = head.to_vec();
    if stream.take((MAX_MESSAGE - head.len()) as u64 + 1).read_to_end(&mut bytes).is_err() || bytes.len() > MAX_MESSAGE {
        return;
    }
    if let Some(path) = startup::decode(&bytes) {
        let _ = tx.send(Message::Open(path));
    }
}

/// Esito di un comando mandato dalla riga di comando o dal server MCP.
pub enum Asked {
    Reply(Reply),
    /// Nessun Fantino ascolta con questa cartella dei dati.
    Closed,
    /// REQ-374: il canale è di un programma di un altro utente.
    OtherUser,
    /// Un Fantino di una versione che non conosce i comandi degli agenti.
    Old,
    /// La risposta non è arrivata in tempo.
    Late,
    /// È arrivato qualcosa che non è una risposta.
    Malformed,
}

impl Asked {
    /// Dalla risposta letta, o dal motivo per cui manca.
    pub(crate) fn from(r: Result<Reply, wire::Missing>) -> Asked {
        match r {
            Ok(r) => Asked::Reply(r),
            Err(wire::Missing::Closed) => Asked::Old,
            Err(wire::Missing::Late) => Asked::Late,
            Err(wire::Missing::Malformed) => Asked::Malformed,
        }
    }
}

/// Manda una richiesta al Fantino che usa la cartella `data` e ne aspetta la risposta.
pub fn ask(data: &Path, request: &Request) -> Asked {
    channel::exchange(&channel_name(data), &wire::encode_request(request))
}

/// Richieste arrivate e non ancora lette dall'interfaccia.
#[derive(Default)]
pub struct Requests(Mutex<Vec<Launch>>);

/// Porta in primo piano la finestra principale.
pub fn raise(handle: &AppHandle) {
    if let Some(w) = handle.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Porta in primo piano la finestra e avvisa l'interfaccia a ogni lancio successivo; passa i comandi degli agenti.
pub fn forward(handle: AppHandle, rx: mpsc::Receiver<Message>) {
    thread::spawn(move || {
        for message in rx {
            match message {
                Message::Open(path) => {
                    let launch = Launch::new(path);
                    handle.state::<Requests>().0.lock().unwrap().push(launch);
                    raise(&handle);
                    let _ = handle.emit("open-request", ());
                }
                Message::Agent(request, reply, until) => {
                    if handle.state::<crate::agentops::Agents>().push(request, reply, until) {
                        let _ = handle.emit("agent-request", ());
                    }
                }
            }
        }
    });
}

/// Richieste dei lanci successivi, da eseguire una alla volta.
#[tauri::command]
pub fn take_requests(requests: State<Requests>) -> Vec<Launch> {
    std::mem::take(&mut *requests.0.lock().unwrap())
}
