//! Comandi Git avviati per le operazioni (REQ-190): senza finestre di console, senza le variabili di un Git che
//! avesse lanciato Fantino, e interrompibili insieme a tutti i processi che avviano (REQ-247). Anche la compilazione
//! (REQ-320, REQ-339) passa da qui.
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::Path,
    process::{Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering}},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[cfg(target_os = "linux")]
pub mod guard;
mod lines;
#[cfg(unix)]
#[path = "unix.rs"]
mod sys;
#[cfg(windows)]
#[path = "windows.rs"]
mod sys;

pub use lines::{LONG_LINE, Splitter};
#[cfg(all(test, windows))]
pub(crate) use sys::REFUSE_JOB;

/// Variabili aggiunte ai comandi, per esempio per le richieste di password o per le prove.
pub type Env = Vec<(String, OsString)>;

/// Legano Git a un'altra repository o a un altro indice: valgono solo per chi le ha impostate.
const INHERITED: [&str; 6] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"];

/// `git -C root` con le variabili `env`.
pub fn command(root: &Path, env: &Env) -> Command {
    let mut c = Command::new("git");
    for v in INHERITED {
        c.env_remove(v);
    }
    c.envs(env.iter().map(|(k, v)| (k, v)));
    c.arg("-C").arg(root);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

pub struct Output {
    pub ok: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Output {
    /// Tutto il testo scritto dal comando, come in un terminale: è quello di «Dettagli» (REQ-193).
    pub fn text(&self) -> String {
        let mut t = String::from_utf8_lossy(&self.stderr).into_owned();
        let out = String::from_utf8_lossy(&self.stdout);
        if !out.trim().is_empty() {
            if !t.is_empty() && !t.ends_with('\n') {
                t.push('\n');
            }
            t.push_str(&out);
        }
        t.trim_end().to_string()
    }
}

/// Interruzione di un'operazione in corso, chiesta da un altro thread.
#[derive(Default)]
pub struct Cancel {
    asked: AtomicBool,
    tree: Mutex<Option<sys::Tree>>,
}

impl Cancel {
    /// Ferma il comando in corso e tutti i suoi figli; quelli successivi non partono.
    pub fn cancel(&self) {
        self.asked.store(true, Ordering::SeqCst);
        if let Some(t) = self.tree.lock().unwrap().as_ref() {
            t.kill();
        }
    }

    pub fn cancelled(&self) -> bool {
        self.asked.load(Ordering::SeqCst)
    }
}

/// Esegue il comando; `line` riceve una per una le righe di stderr, per esempio l'avanzamento.
pub fn run(c: Command, input: Option<&[u8]>, cancel: Option<&Cancel>, mut line: impl FnMut(&str)) -> std::io::Result<Output> {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut start = 0;
    let status = drive(c, input, cancel, false, &mut |_| {}, |err, bytes| {
        if !err {
            return stdout.extend(bytes);
        }
        stderr.extend(bytes);
        while let Some(n) = stderr[start..].iter().position(|b| matches!(b, b'\n' | b'\r')) {
            line(&String::from_utf8_lossy(&stderr[start..start + n]));
            start += n + 1;
        }
    })?;
    Ok(Output { ok: status.success(), stdout, stderr })
}

/// Comando lungo legato a Fantino, per la compilazione e l'app avviata (REQ-320, REQ-339, REQ-358): se Fantino termina
/// in modo improvviso termina anche lui con i processi che ha avviato. `started` riceve il numero del processo appena
/// partito; `line` riceve man mano le righe di stdout (`false`) e di stderr (`true`), senza il ritorno a capo; una riga
/// troppo lunga arriva a pezzi (`Splitter`).
pub fn stream(c: Command, cancel: &Cancel, mut started: impl FnMut(u32), mut line: impl FnMut(&str, bool)) -> std::io::Result<ExitStatus> {
    let mut parts = [Splitter::default(), Splitter::default()];
    let status = drive(c, None, Some(cancel), true, &mut started, |err, bytes| parts[usize::from(err)].push(bytes, |l| line(l, err)))?;
    for (i, part) in parts.iter_mut().enumerate() {
        part.finish(|l| line(l, i == 1));
    }
    Ok(status)
}

/// Blocchi letti e non ancora passati a chi legge l'output.
const QUEUE: usize = 64;
/// Dati che possono essere già prodotti quando il comando finisce: la coda, il blocco in mano a ogni lettore e i canali
/// del sistema, con un margine largo.
const BACKLOG: usize = (QUEUE + 2) * 16384 + 2 * 1024 * 1024;

#[cfg(test)]
thread_local! {
    /// Nelle prove il limite dopo la fine del comando si può accorciare.
    pub(crate) static LAST_WAIT: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::from_secs(10)) };
    /// Nelle prove ogni lettore può fermarsi fra la lettura di un blocco e il suo invio, come un thread in ritardo.
    pub(crate) static READER_PAUSE: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

/// Attesa massima dei dati dopo la fine del comando.
fn last_wait() -> Duration {
    #[cfg(test)]
    return LAST_WAIT.get();
    #[cfg(not(test))]
    Duration::from_secs(10)
}

/// Avvia il comando e passa a `data` i byte di stdout (`false`) e di stderr (`true`) appena arrivano. `bound`: il
/// comando termina con Fantino. `started` riceve il numero del processo del comando, anche dietro il guardiano.
fn drive(mut c: Command, input: Option<&[u8]>, cancel: Option<&Cancel>, bound: bool, started: &mut dyn FnMut(u32), mut data: impl FnMut(bool, &[u8])) -> std::io::Result<ExitStatus> {
    if input.is_some() {
        c.stdin(Stdio::piped());
    }
    if cancel.is_some_and(Cancel::cancelled) {
        return Err(std::io::ErrorKind::Interrupted.into());
    }
    // Nei test unitari manca l'eseguibile di Fantino, quindi si usa il comando diretto anche su Linux.
    #[cfg(target_os = "linux")]
    let link = (bound && !cfg!(test)).then(|| guard::wrap(&mut c)).transpose()?;
    #[cfg(target_os = "linux")]
    let guarded = link.is_some();
    #[cfg(not(target_os = "linux"))]
    let guarded = false;
    let mut child = sys::start(&mut c, cancel.is_some(), bound && !guarded)?;
    // Il comando conserva una copia dello stdin del guardiano finché non viene rilasciato.
    drop(c);
    #[cfg(target_os = "linux")]
    let pid = link.as_ref().and_then(|link| guard::started(link)).unwrap_or(child.id());
    #[cfg(not(target_os = "linux"))]
    let pid = child.id();
    if let Some(k) = cancel {
        #[cfg(target_os = "linux")]
        let t = match &link {
            Some(link) => sys::Tree::Guard(link.clone()),
            None => sys::Tree::attach(&mut child, bound)?,
        };
        #[cfg(not(target_os = "linux"))]
        let t = sys::Tree::attach(&mut child, bound)?;
        *k.tree.lock().unwrap() = Some(t);
        // Chiesta mentre partiva: il processo esiste solo adesso.
        if k.cancelled() {
            k.tree.lock().unwrap().as_ref().unwrap().kill();
        }
    }
    started(pid);
    // Si scrive in un altro thread: con molto testo git risponde prima di aver letto tutto.
    if let (Some(bytes), Some(mut stdin)) = (input.map(<[u8]>::to_vec), child.stdin.take()) {
        thread::spawn(move || { let _ = stdin.write_all(&bytes); });
    }
    // Un processo lasciato in esecuzione da un hook, o un server della compilazione, può ereditare i canali del comando.
    // Attendiamo il comando, poi solo i dati già in transito, senza aspettare quel processo.
    enum Event {
        Data(bool, Vec<u8>),
        End(std::io::Result<ExitStatus>),
    }
    // Coda limitata: se Fantino resta indietro i lettori aspettano e il comando rallenta, senza perdere righe e senza
    // accumulare memoria (al massimo `QUEUE` blocchi da 16 KB).
    let (tx, rx) = std::sync::mpsc::sync_channel(QUEUE);
    #[cfg(test)]
    let pause = READER_PAUSE.get();
    let read = |pipe: std::fs::File, err| {
        let tx = tx.clone();
        let pipe = Arc::new(Pipe { file: pipe, state: AtomicU8::new(READING), reads: AtomicU64::new(0) });
        let mine = pipe.clone();
        let handle = thread::spawn(move || {
            let mut buf = [0; 16384];
            loop {
                pipe.state.store(READING, Ordering::SeqCst);
                match (&pipe.file).read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        pipe.state.store(HOLDING, Ordering::SeqCst);
                        pipe.reads.fetch_add(1, Ordering::SeqCst);
                        #[cfg(test)]
                        thread::sleep(pause);
                        if tx.send(Event::Data(err, buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            pipe.state.store(DONE, Ordering::SeqCst);
        });
        (handle, mine)
    };
    let [(out, out_pipe), (err, err_pipe)] = [read(sys::pipe(child.stdout.take().unwrap()), false), read(sys::pipe(child.stderr.take().unwrap()), true)];
    let (readers, pipes) = ([out, err], [out_pipe, err_pipe]);
    thread::spawn(move || {
        // Il guardiano dà l'esito e aspetta che Fantino lo accetti prima di uscire.
        #[cfg(target_os = "linux")]
        let outcome = link.as_deref().and_then(guard::outcome);
        let status = child.wait();
        #[cfg(target_os = "linux")]
        let status = match (status, outcome) {
            (Ok(_), Some(status)) => Ok(status),
            (status, _) => status,
        };
        let _ = tx.send(Event::End(status));
    });
    // Dopo la fine del comando ci si ferma quando non arrivano dati e ogni lettore ha finito o aspetta un canale vuoto,
    // cioè tenuto aperto da un processo rimasto che tace. Finché un lettore ha in mano dati o il suo canale ne contiene
    // si continua a raccoglierli, anche oltre i dieci secondi e con chi li raccoglie lento. Passati i dieci secondi i
    // dati nuovi di un processo rimasto contano al più `BACKLOG` byte.
    const QUIET: Duration = Duration::from_secs(1);
    const LATE: Duration = Duration::from_millis(20);
    let last = last_wait();
    let mut backlog = BACKLOG;
    let mut end: Option<(std::io::Result<ExitStatus>, Instant)> = None;
    loop {
        let late = end.as_ref().is_some_and(|(_, at)| at.elapsed() >= last);
        let event = match &end {
            None => rx.recv().ok(),
            Some(_) => match rx.recv_timeout(if late { LATE } else { QUIET }) {
                Ok(event) => Some(event),
                Err(_) if pipes.iter().all(|p| p.idle()) => None,
                Err(_) => continue,
            },
        };
        match event {
            Some(Event::End(status)) => {
                if let Some(k) = cancel && let Some(t) = k.tree.lock().unwrap().as_ref() {
                    t.mark_finished();
                }
                end = Some((status, Instant::now()));
            }
            Some(Event::Data(_, bytes)) if late && bytes.len() > backlog => break,
            Some(Event::Data(err, bytes)) => {
                if late {
                    backlog -= bytes.len();
                }
                data(err, &bytes)
            }
            None => break,
        }
    }
    // I lettori fermi su una coda piena smettono appena la coda non c'è più.
    drop(rx);
    // Fino a qui «Ferma» vale anche per i processi rimasti dopo il comando (REQ-339). Su Linux il guardiano esce alla
    // fine normale del comando: da quel momento i processi rimasti, come i server dell'SDK, continuano.
    if let Some(k) = cancel {
        *k.tree.lock().unwrap() = None;
    }
    finish_readers(readers);
    end.ok_or_else(|| std::io::Error::other("Attesa del comando interrotta"))?.0
}

const READING: u8 = 0;
const HOLDING: u8 = 1;
const DONE: u8 = 2;

/// Canale letto da un lettore: `state` dice se aspetta dati, ne ha in mano o ha finito; `reads` conta i blocchi letti.
struct Pipe {
    file: std::fs::File,
    state: AtomicU8,
    reads: AtomicU64,
}

impl Pipe {
    /// Il lettore ha finito, o aspetta su un canale vuoto senza avere in mano dati: da lui non arriva nulla di già
    /// prodotto. Il conto dei blocchi letti esclude una lettura avvenuta mentre si guardava il canale.
    fn idle(&self) -> bool {
        let reads = self.reads.load(Ordering::SeqCst);
        match self.state.load(Ordering::SeqCst) {
            DONE => true,
            HOLDING => false,
            _ => !sys::available(&self.file) && self.state.load(Ordering::SeqCst) == READING && self.reads.load(Ordering::SeqCst) == reads,
        }
    }
}

/// Smette di leggere i canali ereditati da un processo rimasto: su Windows si interrompe la lettura in corso, su Linux
/// i canali si chiudono quando terminano i processi che li tengono. Si attende ogni lettore per al massimo un secondo.
fn finish_readers(readers: [JoinHandle<()>; 2]) {
    const WAIT: Duration = Duration::from_secs(1);
    for r in readers {
        let until = Instant::now() + WAIT;
        while !r.is_finished() && Instant::now() < until {
            sys::interrupt_read(&r);
            thread::sleep(Duration::from_millis(10));
        }
        if r.is_finished() {
            let _ = r.join();
        }
    }
}

pub(crate) fn spawn(c: &mut Command, cancel: Option<&Cancel>) -> std::io::Result<std::process::Child> {
    sys::start(c, cancel.is_some(), false)
}

#[cfg(test)]
#[path = "process_tests.rs"]
mod tests;
