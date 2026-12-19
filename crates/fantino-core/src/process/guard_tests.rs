// Prove del guardiano, ognuna in un processo a sé quando cambia gruppo e gestori dei segnali.
use super::*;

/// Esito del comando accettato come fine normale, come fa Fantino senza processi tenuti.
fn outcome(link: &Link) -> Option<ExitStatus> {
    let s = status(link);
    accept(link);
    s
}

/// Il guardiano va provato in un processo a sé, perché cambia gruppo e gestori dei segnali.
#[test]
fn normal_exit_and_external_sigterm() {
    use std::io::{BufRead, BufReader};
    const MODE: &str = "FANTINO_TEST_BUILD_GUARD";
    if let Ok(mode) = std::env::var(MODE) {
        let script = match mode.as_str() {
            "exit" | "late-stop" => "(sleep 0.3; echo vivo >&2) & exit 42",
            "term" => "(trap '' TERM; echo pronto >&2; sleep 6; echo vivo >&2) & wait",
            // Un discendente uscito dal gruppo con setsid e rimasto orfano, che ignora SIGTERM.
            "setsid" => "(setsid sh -c \"trap '' TERM; echo pronto >&2; sleep 6; echo vivo >&2\" &); sleep 30",
            _ => panic!("Modalità di prova sconosciuta"),
        };
        // SAFETY: nessun parametro.
        let parent = unsafe { libc::getppid() };
        std::process::exit(guard(parent, "sh".into(), vec!["-c".into(), script.into()], false));
    }

    for mode in ["exit", "late-stop", "term", "setsid"] {
        let (link, stdin) = UnixStream::pair().unwrap();
        let link = Link::new(link);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "process::guard::tests::normal_exit_and_external_sigterm"])
            .env(MODE, mode)
            .stdin(std::os::fd::OwnedFd::from(stdin))
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn().unwrap();
        let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
        if mode == "late-stop" {
            // «Ferma» subito dopo che il guardiano ha dato l'esito, prima che Fantino lo accetti: si ferma tutto.
            assert!(started(&link).is_some());
            let mut status = [0; 4];
            (&link.socket).read_exact(&mut status).unwrap();
            link.stop();
            assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGKILL));
            assert!(lines.next().is_none(), "Il discendente è rimasto vivo dopo «Ferma»");
        } else if mode != "exit" {
            assert_eq!(lines.next().unwrap().unwrap(), "pronto");
            // SAFETY: segnale al solo guardiano appena avviato, ancora in attesa del comando.
            assert_eq!(unsafe { libc::kill(child.id() as i32, libc::SIGTERM) }, 0);
            assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGKILL));
            assert!(lines.next().is_none(), "Il discendente ha ignorato l'arresto");
        } else {
            assert!(started(&link).is_some_and(|pid| pid != child.id()));
            assert_eq!(outcome(&link).unwrap().code(), Some(42));
            // Dopo la fine accettata «Ferma» non vale più: il guardiano esce senza fermare nulla.
            link.stop();
            assert_eq!(child.wait().unwrap().code(), Some(42));
            assert_eq!(lines.next().unwrap().unwrap(), "vivo");
        }
    }
}

/// Con l'ingresso il comando legge ciò che Fantino scrive mentre lavora, fino alla chiusura del canale (il debugger).
#[test]
fn the_command_reads_the_input() {
    use std::io::{BufRead, BufReader};
    const MODE: &str = "FANTINO_GUARD_INPUT";
    if std::env::var_os(MODE).is_some() {
        // SAFETY: nessun parametro.
        let parent = unsafe { libc::getppid() };
        let script = "while read l; do echo \"letto $l\" >&2; done; echo fine >&2";
        std::process::exit(guard(parent, "sh".into(), vec!["-c".into(), script.into()], true));
    }
    let (link, stdin) = UnixStream::pair().unwrap();
    let link = Link::new(link);
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", "process::guard::tests::the_command_reads_the_input"]).env(MODE, "1");
    let mut writer = pass_input(&mut c).unwrap();
    let mut child = c.stdin(std::os::fd::OwnedFd::from(stdin)).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    assert!(started(&link).is_some());
    writer.write_all(b"uno\n").unwrap();
    assert_eq!(lines.next().unwrap().unwrap(), "letto uno");
    writer.write_all(b"due\n").unwrap();
    assert_eq!(lines.next().unwrap().unwrap(), "letto due");
    drop(writer);
    assert_eq!(lines.next().unwrap().unwrap(), "fine");
    assert_eq!(outcome(&link).unwrap().code(), Some(0));
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

/// La scelta fra fine normale e arresto si fa una volta sola: «Ferma» prima di accettare l'esito chiude lo stdin del
/// guardiano senza la risposta di fine normale; dopo non cambia più nulla.
#[test]
fn stop_and_normal_end_are_decided_once() {
    let status = ExitStatus::from_raw(42 << 8).into_raw().to_ne_bytes();
    let (socket, mut guard_side) = UnixStream::pair().unwrap();
    let link = Link::new(socket);
    guard_side.write_all(&status).unwrap();
    link.stop();
    assert_eq!(outcome(&link).unwrap().code(), Some(42));
    let mut rest = Vec::new();
    guard_side.read_to_end(&mut rest).unwrap();
    assert!(rest.is_empty(), "risposta di fine normale dopo «Ferma»");

    let (socket, mut guard_side) = UnixStream::pair().unwrap();
    let link = Link::new(socket);
    guard_side.write_all(&status).unwrap();
    assert_eq!(outcome(&link).unwrap().code(), Some(42));
    link.stop();
    let mut answer = [0; 1];
    guard_side.read_exact(&mut answer).unwrap();
    assert_eq!(answer[0], FINISHED);
    guard_side.set_nonblocking(true).unwrap();
    assert_eq!(guard_side.read(&mut answer).unwrap_err().kind(), io::ErrorKind::WouldBlock, "lo stdin non deve chiudersi");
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

/// Il canale dell'ingresso non passa ai programmi avviati oltre che come stdin, e il guardiano non ne tiene una copia:
/// se il comando smette di leggere e termina, chi scrive riceve un errore invece di restare fermo su un canale pieno.
#[test]
fn an_input_closed_early_is_seen_by_the_writer() {
    use std::io::{BufRead, BufReader};
    const MODE: &str = "FANTINO_GUARD_INPUT_CLOSED";
    if std::env::var_os(MODE).is_some() {
        // SAFETY: nessun parametro.
        let parent = unsafe { libc::getppid() };
        let script = "[ -e /proc/$$/fd/3 ] && echo fd3 >&2; read l; echo \"letto $l\" >&2";
        std::process::exit(guard(parent, "sh".into(), vec!["-c".into(), script.into()], true));
    }
    let (link, stdin) = UnixStream::pair().unwrap();
    let link = Link::new(link);
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", "process::guard::tests::an_input_closed_early_is_seen_by_the_writer"]).env(MODE, "1");
    let mut writer = pass_input(&mut c).unwrap();
    let mut child = c.stdin(std::os::fd::OwnedFd::from(stdin)).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
    // Il lato per leggere sta nel comando di Fantino finché non lo si lascia, come in `drive`.
    drop(c);
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    assert!(started(&link).is_some());
    writer.write_all(b"uno\n").unwrap();
    assert_eq!(lines.next().unwrap().unwrap(), "letto uno", "il comando ha ricevuto il descrittore 3");
    assert_eq!(status(&link).unwrap().code(), Some(0));
    // Più di quanto contiene il canale: con il lettore chiuso la scrittura deve fallire, non restare ferma.
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(writer.write_all(&vec![b'x'; 4 << 20]));
    });
    let written = rx.recv_timeout(Duration::from_secs(5)).expect("scrittura ferma su un canale che nessuno legge");
    assert!(written.is_err());
    accept(&link);
    assert_eq!(child.wait().unwrap().code(), Some(0));
}
