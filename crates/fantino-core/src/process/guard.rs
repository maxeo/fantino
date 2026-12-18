//! Guardiano della compilazione su Linux (REQ-320, REQ-339). `PR_SET_PDEATHSIG` vale solo per il figlio diretto: i
//! processi che avvia `dotnet` resterebbero vivi se Fantino terminasse in modo improvviso. Il comando parte quindi
//! attraverso lo stesso eseguibile di Fantino in una modalità nascosta: il guardiano è il capo di un gruppo nuovo, avvia
//! il comando nel gruppo e legge il proprio stdin, collegato a Fantino.
//!
//! Il guardiano chiude il gruppo se si chiude lo stdin, se termina il thread di Fantino che l'ha avviato o se
//! riceve SIGTERM. Quando il comando finisce da solo lascia in vita i server dell'SDK (REQ-320).
//!
//! Un discendente può uscire dal gruppo con `setsid`: il guardiano è quindi anche `PR_SET_CHILD_SUBREAPER`, adotta i
//! discendenti rimasti orfani e alla chiusura ferma tutti i processi che discendono da lui, nel gruppo o fuori.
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
/// Ogni quanto il guardiano controlla se ha ricevuto un segnale di arresto.
const TICK: Duration = Duration::from_millis(100);

/// SIGHUP alla morte del padre o SIGTERM esterno, anche durante l'attesa del comando.
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

/// All'avvio riconosce la modalità guardiano. In caso di arresto termina con il gruppo.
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
/// comando separatamente dall'output e dallo stato del guardiano.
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

/// Numero del processo del comando, che il guardiano scrive appena lo avvia; niente se non è partito.
pub(super) fn started(mut link: &UnixStream) -> Option<u32> {
    let mut bytes = [0; 4];
    link.read_exact(&mut bytes).ok()?;
    Some(u32::from_ne_bytes(bytes))
}

/// Dopo la fine del guardiano il codice è già disponibile, salvo arresto o errore di avvio.
pub(super) fn outcome(mut link: &UnixStream) -> Option<ExitStatus> {
    let mut bytes = [0; 4];
    link.read_exact(&mut bytes).ok()?;
    Some(ExitStatus::from_raw(i32::from_ne_bytes(bytes)))
}

extern "C" fn request_stop(_: libc::c_int) {
    STOP_REQUESTED.store(true, Ordering::SeqCst);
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
            || libc::signal(libc::SIGHUP, request_stop as *const () as libc::sighandler_t) == libc::SIG_ERR
            || libc::signal(libc::SIGTERM, request_stop as *const () as libc::sighandler_t) == libc::SIG_ERR
            || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGHUP) != 0
            || libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) != 0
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
    let child = match c.spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Impossibile avviare il comando: {}", crate::document::message(&e));
            return 127;
        }
    };
    // Prima dell'esito Fantino legge il numero del processo, per mostrarlo (REQ-354).
    let main = child.id();
    let _ = link.write_all(&main.to_ne_bytes());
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
        STOP_REQUESTED.store(true, Ordering::SeqCst);
        let _ = stop.send(Event::Stop);
    });
    thread::spawn(move || {
        let mut child = child;
        let _ = tx.send(child.wait().map_or(Event::Stop, Event::Exited));
    });
    let mut ticks = 0u32;
    let event = loop {
        match rx.recv_timeout(TICK) {
            Ok(e) => break e,
            Err(mpsc::RecvTimeoutError::Timeout) if !STOP_REQUESTED.load(Ordering::SeqCst) => {
                // Ogni due secondi si raccolgono gli orfani adottati già terminati.
                ticks += 1;
                if ticks % 20 == 0 {
                    reap(main);
                }
            }
            Err(_) => break Event::Stop,
        }
    };
    // Una richiesta di arresto arrivata insieme alla fine del comando ha la precedenza sull'esito, anche se il thread che
    // legge lo stdin o il segnale non l'hanno ancora registrata.
    if let Event::Exited(status) = event && !STOP_REQUESTED.load(Ordering::SeqCst) && !stop_pending(&link, parent) {
        let _ = link.write_all(&status.into_raw().to_ne_bytes());
        // Fine normale: nessun segnale al gruppo, così i server dell'SDK restano in vita (REQ-320).
        if !STOP_REQUESTED.load(Ordering::SeqCst) {
            return status.code().unwrap_or(1);
        }
    }
    close()
}

/// Fantino ha già chiesto l'arresto o è terminato: lo stdin è finito o il padre non è più Fantino.
fn stop_pending(link: &UnixStream, parent: libc::pid_t) -> bool {
    use std::os::fd::AsRawFd;
    let mut byte = 0u8;
    // SAFETY: lettura di prova di un byte, senza toglierlo e senza attendere, su un socket aperto.
    let n = unsafe { libc::recv(link.as_raw_fd(), (&raw mut byte).cast(), 1, libc::MSG_PEEK | libc::MSG_DONTWAIT) };
    // SAFETY: nessun parametro.
    n == 0 || (n > 0 && byte == b'\n') || unsafe { libc::getppid() } != parent
}

/// Solo in caso di arresto, SIGTERM al gruppo e ai discendenti usciti dal gruppo, e dopo al massimo due secondi SIGKILL,
/// guardiano compreso. Se `/proc` non si legge si continua a riprovare e alla fine vale almeno il gruppo.
fn close() -> ! {
    let group = std::process::id() as libc::pid_t;
    // SAFETY: al momento della chiusura nessun nuovo comando erediterà questa scelta.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    signal_group(group, libc::SIGTERM);
    signal_descendants(libc::SIGTERM);
    let until = Instant::now() + GRACE;
    while Instant::now() < until && (others(group) || descendants().is_none_or(|d| !d.is_empty())) {
        // Chi è nato o è stato adottato dopo il primo segnale lo riceve ora.
        signal_descendants(libc::SIGTERM);
        thread::sleep(Duration::from_millis(50));
    }
    // Uccidendo un processo i suoi figli diventano orfani e passano al guardiano: si ripete finché ne restano. Per ultimo
    // il gruppo, che comprende il guardiano.
    for _ in 0..20 {
        if !signal_descendants(libc::SIGKILL) {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    signal_group(group, libc::SIGKILL);
    std::process::abort()
}

/// Processo letto da `/proc`: numero, padre, se è terminato in attesa di essere raccolto e istante di avvio, che lo
/// distingue da un processo nuovo con lo stesso numero.
#[derive(Clone, Copy)]
struct Proc {
    pid: libc::pid_t,
    ppid: libc::pid_t,
    zombie: bool,
    start: u64,
}

/// Processi vivi che discendono dal guardiano, letti da `/proc`; niente se `/proc` non si legge.
fn descendants() -> Option<Vec<Proc>> {
    let me = std::process::id() as libc::pid_t;
    let all = processes()?;
    let mut found = vec![me];
    let mut i = 0;
    while i < found.len() {
        let parent = found[i];
        found.extend(all.iter().filter(|p| p.ppid == parent && !found.contains(&p.pid)).map(|p| p.pid).collect::<Vec<_>>());
        i += 1;
    }
    Some(all.into_iter().filter(|p| p.pid != me && !p.zombie && found.contains(&p.pid)).collect())
}

/// Manda il segnale a ogni discendente vivo; vero se ce n'era almeno uno o se `/proc` non si legge.
///
/// Fra la lettura di `/proc` e il segnale un discendente può terminare ed essere raccolto dal padre, e il suo numero
/// passare a un altro processo. Il segnale parte quindi da un pidfd aperto prima di rileggere l'istante di avvio: se
/// coincide, il pidfd è proprio quel discendente. Senza pidfd (Linux prima della 5.3) si usa `kill` dopo lo stesso
/// controllo.
fn signal_descendants(signal: libc::c_int) -> bool {
    let Some(all) = descendants() else { return true };
    for p in &all {
        // SAFETY: chiamate di sistema senza puntatori, tranne il nullo ammesso da pidfd_send_signal.
        unsafe {
            let fd = libc::syscall(libc::SYS_pidfd_open, p.pid, 0) as libc::c_int;
            if read(p.pid).is_none_or(|now| now.start != p.start || now.zombie) {
                if fd >= 0 {
                    libc::close(fd);
                }
                continue;
            }
            if fd >= 0 {
                libc::syscall(libc::SYS_pidfd_send_signal, fd, signal, std::ptr::null::<libc::siginfo_t>(), 0);
                libc::close(fd);
            } else {
                libc::kill(p.pid, signal);
            }
        }
    }
    !all.is_empty()
}

/// Raccoglie i figli adottati già terminati, tranne il comando, che attende un altro thread.
fn reap(main: u32) {
    let me = std::process::id() as libc::pid_t;
    for p in processes().unwrap_or_default() {
        if p.zombie && p.ppid == me && p.pid as u32 != main {
            // SAFETY: il processo è un figlio terminato del guardiano.
            unsafe { libc::waitpid(p.pid, std::ptr::null_mut(), libc::WNOHANG) };
        }
    }
}

/// Processi del sistema; niente se `/proc` non si legge.
fn processes() -> Option<Vec<Proc>> {
    let dir = std::fs::read_dir("/proc").ok()?;
    Some(dir.flatten().filter_map(|e| read(e.file_name().to_str()?.parse().ok()?)).collect())
}

fn read(pid: libc::pid_t) -> Option<Proc> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // Dopo il nome tra parentesi: stato, padre, poi l'istante di avvio, ventesimo campo da lì (`starttime`).
    let f: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    Some(Proc { pid, ppid: f.get(1)?.parse().ok()?, zombie: *f.first()? == "Z", start: f.get(19)?.parse().ok()? })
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

/// Il guardiano va provato in un processo a sé, perché cambia gruppo e gestori dei segnali.
#[test]
fn normal_exit_and_external_sigterm() {
    use std::io::{BufRead, BufReader};
    const MODE: &str = "FANTINO_TEST_BUILD_GUARD";
    if let Ok(mode) = std::env::var(MODE) {
        let script = match mode.as_str() {
            "exit" => "(sleep 0.3; echo vivo >&2) & exit 42",
            "term" => "(trap '' TERM; echo pronto >&2; sleep 6; echo vivo >&2) & wait",
            // Un discendente uscito dal gruppo con setsid e rimasto orfano, che ignora SIGTERM.
            "setsid" => "(setsid sh -c \"trap '' TERM; echo pronto >&2; sleep 6; echo vivo >&2\" &); sleep 30",
            _ => panic!("Modalità di prova sconosciuta"),
        };
        // SAFETY: nessun parametro.
        let parent = unsafe { libc::getppid() };
        std::process::exit(guard(parent, "sh".into(), vec!["-c".into(), script.into()]));
    }

    for mode in ["exit", "term", "setsid"] {
        let (link, stdin) = UnixStream::pair().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "process::guard::normal_exit_and_external_sigterm"])
            .env(MODE, mode)
            .stdin(std::os::fd::OwnedFd::from(stdin))
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn().unwrap();
        let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
        if mode != "exit" {
            assert_eq!(lines.next().unwrap().unwrap(), "pronto");
            // SAFETY: segnale al solo guardiano appena avviato, ancora in attesa del comando.
            assert_eq!(unsafe { libc::kill(child.id() as i32, libc::SIGTERM) }, 0);
            assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGKILL));
            assert!(lines.next().is_none(), "Il discendente ha ignorato l'arresto");
        } else {
            assert_eq!(child.wait().unwrap().code(), Some(42));
            assert!(started(&link).is_some_and(|pid| pid != child.id()));
            assert_eq!(outcome(&link).unwrap().code(), Some(42));
            assert_eq!(lines.next().unwrap().unwrap(), "vivo");
        }
    }
}

/// L'arresto già chiesto ha la precedenza sull'uscita normale: si vede dalla fine dello stdin, anche se un altro thread
/// l'ha già letta.
#[test]
fn a_stop_already_asked_is_seen() {
    let (link, fantino) = UnixStream::pair().unwrap();
    // SAFETY: nessun parametro.
    let parent = unsafe { libc::getppid() };
    assert!(!stop_pending(&link, parent));
    assert!(stop_pending(&link, parent + 1), "padre cambiato");
    fantino.shutdown(std::net::Shutdown::Write).unwrap();
    assert!(stop_pending(&link, parent));
    let mut rest = Vec::new();
    (&link).read_to_end(&mut rest).unwrap();
    assert!(stop_pending(&link, parent), "la fine resta visibile dopo la lettura");
}

/// I discendenti si trovano anche fuori dal gruppo e si riconoscono dall'istante di avvio.
#[test]
fn finds_descendants_with_their_start() {
    let mut child = Command::new("sh").args(["-c", "sleep 5"]).spawn().unwrap();
    let me = read(std::process::id() as libc::pid_t).unwrap();
    let found = descendants().unwrap();
    let kid = found.iter().find(|p| p.pid as u32 == child.id()).expect("figlio non trovato");
    assert!(kid.start >= me.start && !kid.zombie);
    let _ = child.kill();
    let _ = child.wait();
}
