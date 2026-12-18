//! Guardiano della compilazione su Linux (REQ-320, REQ-339). `PR_SET_PDEATHSIG` vale solo per il figlio diretto: i
//! processi che avvia `dotnet` resterebbero vivi se Fantino terminasse in modo improvviso. Il comando parte quindi
//! attraverso lo stesso eseguibile di Fantino in una modalità nascosta: il guardiano è il capo di un gruppo nuovo, avvia
//! il comando nel gruppo e legge il proprio stdin, collegato a Fantino. Il gruppo vive quanto il guardiano.
//!
//! Il gruppo si chiude, dal guardiano e mai da fuori, quando lo stdin si chiude (Fantino ferma la compilazione o
//! termina), quando termina il thread di Fantino che l'ha avviato, e anche quando il comando finisce da solo: SIGTERM a
//! tutto il gruppo, che il guardiano ignora, fino a due secondi di attesa finché resta qualche altro processo, poi
//! SIGKILL.
use std::{
    ffi::OsString,
    io::{self, Read, Write},
    os::{fd::AsFd, unix::{net::UnixStream, process::ExitStatusExt}},
    process::{Command, ExitStatus, Stdio},
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc},
    thread,
    time::{Duration, Instant},
};

/// Primo argomento del Fantino avviato come guardiano, seguito dal numero del processo di Fantino e dal comando.
const FLAG: &str = "--build-guard";
/// Tempo lasciato ai processi del gruppo per fermarsi da soli.
const GRACE: Duration = Duration::from_secs(2);
/// Ogni quanto il guardiano guarda se è terminato il thread di Fantino che l'ha avviato.
const TICK: Duration = Duration::from_millis(100);

/// Impostato dal segnale che arriva quando termina il thread di Fantino che ha avviato il guardiano.
static ORPHAN: AtomicBool = AtomicBool::new(false);

/// All'avvio riconosce la modalità guardiano. Solo gli errori iniziali tornano al chiamante.
pub fn init() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != FLAG) {
        return None;
    }
    let parent = args.next().and_then(|p| p.to_str().and_then(|p| p.parse().ok()));
    let (Some(parent), Some(program)) = (parent, args.next()) else { return Some(2) };
    Some(guard(parent, program, args.collect()))
}

/// Lo stdin del guardiano è un canale a due vie. Fantino chiude la scrittura per fermarlo e legge il codice del
/// comando separatamente dall'output e dallo stato del guardiano, che termina sempre con SIGKILL.
pub(super) fn wrap(c: &mut Command) -> io::Result<Arc<UnixStream>> {
    let (link, stdin) = UnixStream::pair()?;
    let mut g = Command::new(std::env::current_exe()?);
    g.arg(FLAG).arg(std::process::id().to_string()).arg(c.get_program()).args(c.get_args());
    if let Some(dir) = c.get_current_dir() {
        g.current_dir(dir);
    }
    for (k, v) in c.get_envs() {
        match v {
            Some(v) => g.env(k, v),
            None => g.env_remove(k),
        };
    }
    g.stdin(std::os::fd::OwnedFd::from(stdin)).stdout(Stdio::piped()).stderr(Stdio::piped());
    *c = g;
    Ok(Arc::new(link))
}

/// Dopo la fine del guardiano il codice è già disponibile, salvo arresto o errore di avvio.
pub(super) fn outcome(mut link: &UnixStream) -> Option<ExitStatus> {
    let mut bytes = [0; 4];
    link.read_exact(&mut bytes).ok()?;
    Some(ExitStatus::from_raw(i32::from_ne_bytes(bytes)))
}

extern "C" fn orphaned(_: libc::c_int) {
    ORPHAN.store(true, Ordering::SeqCst);
}

enum Event {
    /// Lo stdin si è chiuso, o Fantino ha scritto «stop».
    Stop,
    /// Il comando è terminato con questo codice.
    Exited(ExitStatus),
}

/// Il gruppo deve essere nostro prima di poterlo fermare.
fn guard(parent: libc::pid_t, program: OsString, args: Vec<OsString>) -> i32 {
    // SAFETY: nessun puntatore. Il gestore del segnale scrive solo un valore atomico.
    unsafe {
        if libc::setpgid(0, 0) != 0
            || libc::signal(libc::SIGHUP, orphaned as *const () as libc::sighandler_t) == libc::SIG_ERR
            || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGHUP) != 0
        {
            return 1;
        }
        // Fantino può essere morto prima di PR_SET_PDEATHSIG.
        if libc::getppid() != parent {
            close();
        }
    }
    let Ok(fd) = io::stdin().as_fd().try_clone_to_owned() else { return 1 };
    let mut link = UnixStream::from(fd);
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null());
    // Se il guardiano stesso viene ucciso, il comando non resta senza controllo.
    super::sys::die_with_parent(&mut c);
    let mut child = match c.spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Impossibile avviare la compilazione: {}", crate::document::message(&e));
            return 127;
        }
    };
    let (tx, rx) = mpsc::channel();
    let stop = tx.clone();
    thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buf = [0u8; 64];
        loop {
            match stdin.read(&mut buf) {
                Ok(n) if n > 0 && !buf[..n].contains(&b'\n') => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                // Fine dello stdin, una riga («stop») o un errore: si ferma tutto.
                _ => break,
            }
        }
        let _ = stop.send(Event::Stop);
    });
    thread::spawn(move || {
        let _ = tx.send(child.wait().map_or(Event::Stop, Event::Exited));
    });
    let event = loop {
        match rx.recv_timeout(TICK) {
            Ok(e) => break e,
            Err(mpsc::RecvTimeoutError::Timeout) if !ORPHAN.load(Ordering::SeqCst) => {}
            Err(_) => break Event::Stop,
        }
    };
    if let Event::Exited(status) = event {
        let _ = link.write_all(&status.into_raw().to_ne_bytes());
    }
    close()
}

/// Anche alla fine normale si fermano i discendenti che potrebbero tenere aperti stdout e stderr.
fn close() -> ! {
    let group = std::process::id() as libc::pid_t;
    // SAFETY: al momento della chiusura nessun nuovo comando erediterà questa scelta.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    signal_group(group, libc::SIGTERM);
    let until = Instant::now() + GRACE;
    while Instant::now() < until && others(group) {
        thread::sleep(Duration::from_millis(50));
    }
    signal_group(group, libc::SIGKILL);
    std::process::abort()
}

fn signal_group(group: libc::pid_t, signal: libc::c_int) {
    // SAFETY: il gruppo è quello del guardiano, che esiste finché il guardiano è vivo.
    unsafe { libc::kill(-group, signal) };
}

/// Nel gruppo c'è ancora un processo vivo oltre al guardiano. Se `/proc` non si legge si considera di sì.
fn others(group: libc::pid_t) -> bool {
    let me = std::process::id();
    let Ok(dir) = std::fs::read_dir("/proc") else { return true };
    dir.flatten().any(|e| {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { return false };
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else { return false };
        // Dopo il nome tra parentesi: stato, padre, gruppo.
        let mut f = stat.rsplit_once(')').map_or("", |(_, rest)| rest).split_whitespace();
        let (state, _, pgrp) = (f.next(), f.next(), f.next());
        pid != me && state != Some("Z") && pgrp.and_then(|p| p.parse::<libc::pid_t>().ok()) == Some(group)
    })
}
