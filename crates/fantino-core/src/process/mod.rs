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
pub use sys::Watched;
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
    /// Finché è vero la fine del comando principale non libera i processi rimasti: alla fine della raccolta dell'output
    /// si fermano tutti (il debugger, REQ-371).
    hold: Arc<AtomicBool>,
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

    /// Tiene tutti i processi sotto controllo anche dopo la fine del comando principale, finché non arriva `release`:
    /// se il comando finisce prima, si fermano tutti prima di lasciare il job o il guardiano.
    pub fn hold(&self) {
        self.hold.store(true, Ordering::SeqCst);
    }

    /// La fine del comando è normale: i processi rimasti continuano, come per la compilazione (scelta 28).
    pub fn release(&self) {
        self.hold.store(false, Ordering::SeqCst);
    }

    fn held(&self) -> bool {
        self.hold.load(Ordering::SeqCst)
    }
}

/// Esegue il comando; `line` riceve una per una le righe di stderr, per esempio l'avanzamento.
pub fn run(c: Command, input: Option<&[u8]>, cancel: Option<&Cancel>, mut line: impl FnMut(&str)) -> std::io::Result<Output> {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut start = 0;
    let status = drive(c, input.map_or(Input::None, Input::Bytes), cancel, false, &mut |_| {}, |err, bytes| {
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
    let status = drive(c, Input::None, Some(cancel), true, &mut started, |err, bytes| parts[usize::from(err)].push(bytes, |l| line(l, err)))?;
    for (i, part) in parts.iter_mut().enumerate() {
        part.finish(|l| line(l, i == 1));
    }
    Ok(status)
}

/// Come `stream`, ma con lo stdin del comando aperto, per parlargli mentre lavora (il debugger, REQ-365): `input` riceve
/// il canale per scrivergli appena il comando parte, prima di `started`; `data` riceve i byte di stdout (`false`) e di
/// stderr (`true`) appena arrivano.
pub fn session(c: Command, cancel: &Cancel, input: impl FnOnce(Box<dyn Write + Send>), mut started: impl FnMut(u32), data: impl FnMut(bool, &[u8])) -> std::io::Result<ExitStatus> {
    let mut input = Some(input);
    let mut give = |w: Box<dyn Write + Send>| if let Some(f) = input.take() { f(w) };
    drive(c, Input::Pipe(&mut give), Some(cancel), true, &mut started, data)
}

/// Ingresso del comando: niente, byte scritti tutti insieme, o un canale aperto lasciato a chi avvia il comando.
enum Input<'a> {
    None,
    Bytes(&'a [u8]),
    Pipe(&'a mut dyn FnMut(Box<dyn Write + Send>)),
}

/// Blocchi letti e non ancora passati a chi legge l'output.
const QUEUE: usize = 64;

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
fn drive(mut c: Command, mut input: Input, cancel: Option<&Cancel>, bound: bool, started: &mut dyn FnMut(u32), mut data: impl FnMut(bool, &[u8])) -> std::io::Result<ExitStatus> {
    if !matches!(input, Input::None) {
        c.stdin(Stdio::piped());
    }
    if cancel.is_some_and(Cancel::cancelled) {
        return Err(std::io::ErrorKind::Interrupted.into());
    }
    // Nei test unitari manca l'eseguibile di Fantino, quindi si usa il comando diretto anche su Linux.
    #[cfg(target_os = "linux")]
    let (link, mut pipe) = match (bound && !cfg!(test)).then(|| guard::wrap(&mut c, matches!(input, Input::Pipe(_)))).transpose()? {
        Some((link, pipe)) => (Some(link), pipe.map(|p| Box::new(p) as Box<dyn Write + Send>)),
        None => (None, None),
    };
    #[cfg(not(target_os = "linux"))]
    let mut pipe: Option<Box<dyn Write + Send>> = None;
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
    let read = |mut pipe: Box<dyn Read + Send>, peek: Option<std::fs::File>, err| {
        let tx = tx.clone();
        let shared = Arc::new(Pipe { peek, state: AtomicU8::new(READING), produced: AtomicU64::new(0) });
        let me = shared.clone();
        let handle = thread::spawn(move || {
            let mut buf = [0; 16384];
            loop {
                me.state.store(READING, Ordering::SeqCst);
                match pipe.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        me.state.store(HOLDING, Ordering::SeqCst);
                        me.produced.fetch_add(n as u64, Ordering::SeqCst);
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
            me.state.store(DONE, Ordering::SeqCst);
        });
        (handle, shared)
    };
    // Si legge con i lettori del processo; una copia della maniglia serve solo per guardare nel canale e interromperlo.
    let (stdout, stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (out_peek, err_peek) = (sys::watch(&stdout), sys::watch(&stderr));
    let [(out, out_pipe), (err, err_pipe)] = [read(Box::new(stdout), out_peek, false), read(Box::new(stderr), err_peek, true)];
    let (readers, pipes) = ([out, err], [out_pipe, err_pipe]);
    // L'ingresso si dà solo con i lettori già avviati: chi scrive al comando non aspetta un comando fermo su un output
    // che nessuno legge.
    match &mut input {
        Input::Pipe(give) => {
            if pipe.is_none() {
                pipe = child.stdin.take().map(|s| Box::new(s) as Box<dyn Write + Send>);
            }
            if let Some(p) = pipe.take() {
                give(p);
            }
        }
        // Si scrive in un altro thread: con molto testo git risponde prima di aver letto tutto.
        Input::Bytes(bytes) => if let Some(mut stdin) = child.stdin.take() {
            let bytes = bytes.to_vec();
            thread::spawn(move || { let _ = stdin.write_all(&bytes); });
        },
        Input::None => {}
    }
    started(pid);
    #[cfg(target_os = "linux")]
    let held = cancel.map(|k| k.hold.clone());
    thread::spawn(move || {
        // Il guardiano dà l'esito e aspetta che Fantino lo accetti prima di uscire. Con i processi tenuti (`hold`) la
        // scelta fra fine normale e arresto si fa dopo la raccolta dell'output, quindi si va avanti senza aspettarlo.
        #[cfg(target_os = "linux")]
        if let Some(link) = link.as_deref() && let Some(status) = guard::status(link) {
            if held.as_ref().is_some_and(|h| h.load(Ordering::SeqCst)) {
                let _ = tx.send(Event::End(Ok(status)));
                let _ = child.wait();
            } else {
                guard::accept(link);
                let _ = child.wait();
                let _ = tx.send(Event::End(Ok(status)));
            }
            return;
        }
        let status = child.wait();
        let _ = tx.send(Event::End(status));
    });
    // Dopo la fine del comando ci si ferma quando non arrivano dati e ogni lettore ha finito o aspetta un canale vuoto,
    // cioè tenuto aperto da un processo rimasto che tace; fino a dieci secondi si raccoglie anche ciò che quel processo
    // scrive. Alla fine del comando si fissa quanto c'è già per ciascun canale, nel canale o in mano al lettore: passati i
    // dieci secondi si raccoglie solo quello, anche con chi lo raccoglie lento, senza aspettare i dati nuovi.
    const QUIET: Duration = Duration::from_secs(1);
    const LATE: Duration = Duration::from_millis(20);
    let last = last_wait();
    let mut taken = [0u64; 2];
    let mut owed: Option<[u64; 2]> = None;
    let mut end: Option<(std::io::Result<ExitStatus>, Instant)> = None;
    loop {
        let late = end.as_ref().is_some_and(|(_, at)| at.elapsed() >= last);
        // Un lettore inattivo non ha altro da dare solo se tutto ciò che ha letto è già stato raccolto: i suoi ultimi
        // blocchi possono essere ancora in coda anche dopo che ha finito.
        let drained = |i: usize| taken[i] >= pipes[i].produced.load(Ordering::SeqCst) && pipes[i].idle();
        if late && owed.is_some_and(|o| (0..2).all(|i| taken[i] >= o[i] || drained(i))) {
            break;
        }
        let event = match &end {
            None => rx.recv().ok(),
            Some(_) => match rx.recv_timeout(if late { LATE } else { QUIET }) {
                Ok(event) => Some(event),
                Err(_) if (0..2).all(drained) => None,
                Err(_) => continue,
            },
        };
        match event {
            Some(Event::End(status)) => {
                if let Some(k) = cancel && let Some(t) = k.tree.lock().unwrap().as_ref() {
                    t.mark_finished();
                }
                owed = Some([pipes[0].owed(), pipes[1].owed()]);
                end = Some((status, Instant::now()));
            }
            Some(Event::Data(err, bytes)) => {
                taken[usize::from(err)] += bytes.len() as u64;
                data(err, &bytes)
            }
            None => break,
        }
    }
    // I lettori fermi su una coda piena smettono appena la coda non c'è più.
    drop(rx);
    // Fino a qui «Ferma» vale anche per i processi rimasti dopo il comando (REQ-339). Su Linux il guardiano esce alla
    // fine normale del comando: da quel momento i processi rimasti, come i server dell'SDK, continuano. Se i processi
    // sono ancora tenuti la fine del comando non è normale: si fermano tutti prima di lasciarli.
    if let Some(k) = cancel && let Some(t) = k.tree.lock().unwrap().take() {
        if k.held() {
            t.kill();
        } else {
            t.release();
        }
    }
    finish_readers(readers, &pipes);
    end.ok_or_else(|| std::io::Error::other("Attesa del comando interrotta"))?.0
}

const READING: u8 = 0;
const HOLDING: u8 = 1;
const DONE: u8 = 2;

/// Canale letto da un lettore: `state` dice se aspetta dati, ne ha in mano o ha finito; `produced` conta i byte letti;
/// `peek` è una copia della maniglia, per guardare nel canale.
struct Pipe {
    peek: Option<std::fs::File>,
    state: AtomicU8,
    produced: AtomicU64,
}

impl Pipe {
    /// Byte nel canale, non ancora letti.
    fn waiting(&self) -> u64 {
        self.peek.as_ref().map_or(0, sys::available)
    }

    /// Byte prodotti finora: quelli già letti e quelli nel canale. Si guarda prima il canale: una lettura nel frattempo
    /// può solo far contare qualche byte due volte, e allora vale `idle`.
    fn owed(&self) -> u64 {
        let waiting = self.waiting();
        waiting + self.produced.load(Ordering::SeqCst)
    }

    /// Il lettore ha finito, o aspetta su un canale vuoto senza avere in mano dati: da lui non arriva nulla di già
    /// prodotto. Il conto dei byte letti esclude una lettura avvenuta mentre si guardava il canale.
    fn idle(&self) -> bool {
        let produced = self.produced.load(Ordering::SeqCst);
        match self.state.load(Ordering::SeqCst) {
            DONE => true,
            HOLDING => false,
            _ => self.waiting() == 0 && self.state.load(Ordering::SeqCst) == READING && self.produced.load(Ordering::SeqCst) == produced,
        }
    }
}

/// Smette di leggere i canali ereditati da un processo rimasto: su Windows si interrompe la lettura in corso, su Linux
/// i canali si chiudono quando terminano i processi che li tengono. Si attende ogni lettore per al massimo un secondo; un
/// lettore che non si interrompe resta indietro da solo e non trattiene la fine del comando.
fn finish_readers(readers: [JoinHandle<()>; 2], pipes: &[Arc<Pipe>; 2]) {
    const WAIT: Duration = Duration::from_secs(1);
    for (r, pipe) in readers.into_iter().zip(pipes) {
        let until = Instant::now() + WAIT;
        while !r.is_finished() && Instant::now() < until {
            sys::interrupt_read(&r, pipe.peek.as_ref());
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
