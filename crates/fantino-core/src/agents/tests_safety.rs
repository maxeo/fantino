use super::queue::{MAX_WAITING, Queue};
use super::wire::{MAX_FRAME, Missing, Reply, Request, encode_reply, read_frame, read_reply};
use super::{confine, diff, peer, read, tour};
use crate::recent::Recent;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fantino-confini-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Cartella collegata a `target`: junction su Windows, che non chiede diritti, collegamento simbolico su Linux.
fn link_dir(link: &Path, target: &Path) {
    #[cfg(windows)]
    {
        let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap().status.success();
        assert!(ok, "junction non creata");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// REQ-377, REQ-378: `..` sul canale, junction e collegamenti che escono dal progetto non si aprono né si leggono.
#[test]
fn paths_stay_in_the_project() {
    let base = temp("progetto");
    let project = base.join("Officina");
    let secret = base.join("Segreti");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::create_dir_all(&secret).unwrap();
    std::fs::write(project.join("src/A.cs"), "class A {}\n").unwrap();
    std::fs::write(secret.join("chiave.txt"), "segreto\n").unwrap();
    link_dir(&project.join("fuori"), &secret);

    let dotdot = project.join("src").join("..").join("..").join("Segreti").join("chiave.txt");
    assert!(confine::plain(&dotdot).is_err());
    assert!(read::from_disk(&project, &dotdot, None, None).unwrap_err().starts_with("Percorso non valido"));
    assert!(confine::plain(Path::new("relativo/a.cs")).is_err());

    let through = project.join("fuori").join("chiave.txt");
    assert!(read::from_disk(&project, &through, None, None).unwrap_err().ends_with("porta fuori dal progetto"));
    assert!(read::check_text(&project, &through).unwrap_err().ends_with("porta fuori dal progetto"));
    assert!(read::whole(&project, &through).unwrap_err().ends_with("porta fuori dal progetto"));
    // Un file nuovo vale per la sua cartella esistente.
    assert!(confine::target(&project, &project.join("fuori").join("nuovo.cs")).unwrap_err().ends_with("porta fuori dal progetto"));
    assert!(confine::target(&project, &project.join("src").join("nuova").join("b.cs")).is_ok());
    assert_eq!(read::whole(&project, &project.join("src").join("nuovo.cs")).unwrap(), None);
    assert_eq!(read::from_disk(&project, &project.join("src/A.cs"), None, None).unwrap().testo, "class A {}");
    // Una scheda aperta da un agente rilegge il file solo dentro il progetto; l'utente apre i collegamenti come prima.
    assert!(crate::document::read_with(&project, "fuori/chiave.txt", false, true).is_err());
    assert_eq!(crate::document::read_with(&project, "fuori/chiave.txt", false, false).unwrap().text, "segreto\n");
    let doc = crate::document::read_with(&project, "src/A.cs", false, true).unwrap();
    assert_eq!(doc.real, std::fs::canonicalize(project.join("src/A.cs")).unwrap());
    // Una cartella non è un file.
    assert!(read::check_text(&project, &project.join("src")).unwrap_err().ends_with("non è un file"));
    // Proposte e tappe hanno gli stessi confini.
    let rel = "fuori/chiave.txt";
    assert!(diff::proposal(&project, rel).unwrap_err().ends_with("porta fuori dal progetto"));
    let t = super::args::Tour { titolo: "T".into(), tappe: vec![super::args::Stop { file: rel.into(), riga: 1, fine: None, nota: String::new() }], cartella: project.to_string_lossy().into_owned() };
    assert!(tour::plan(&[Recent::new(project.clone())], &t).unwrap_err().starts_with("Tappa 1: "));
    #[cfg(windows)]
    std::fs::remove_dir(project.join("fuori")).unwrap();
    std::fs::remove_dir_all(&base).unwrap();
}

/// REQ-393: una coda FIFO non blocca la lettura.
#[cfg(unix)]
#[test]
fn a_fifo_is_not_read() {
    let d = temp("fifo");
    let fifo = d.join("coda");
    let name = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: percorso valido terminato da zero.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(read::from_disk(&d, &fifo, None, None).unwrap_err().ends_with("non è un file"));
    // La ricerca salta la coda invece di restare ferma.
    std::fs::write(d.join("a.txt"), "Totale\n").unwrap();
    let found = super::find::find(&d, &super::args::Search { testo: "Totale".into(), fuori_indice: true, ..Default::default() }).unwrap();
    assert_eq!(found.risultati.len(), 1);
    std::fs::remove_dir_all(&d).unwrap();
}

/// REQ-380: coda limitata; un comando scaduto non si consegna e la sua risposta non trova più nessuno.
#[test]
fn waiting_commands_expire() {
    let mut q: Queue<&str> = Queue::default();
    let now = Instant::now();
    let r = || Request::new("stato", json!({}));
    let a = q.push(r(), "primo", now, Duration::from_secs(1)).unwrap();
    let b = q.push(r(), "secondo", now, Duration::from_secs(60)).unwrap();
    let later = now + Duration::from_secs(2);
    let taken = q.take(later);
    assert_eq!(taken.iter().map(|i| i.id).collect::<Vec<_>>(), [b]);
    assert_eq!(q.answer(a), None);
    assert_eq!(q.answer(b), Some("secondo"));
    for i in 0..MAX_WAITING {
        assert!(q.push(r(), "pieno", now, Duration::from_secs(60)).is_some(), "{i}");
    }
    assert!(q.push(r(), "oltre", now, Duration::from_secs(60)).is_none());
    let c = q.take(now)[0].id;
    q.forget(c);
    assert_eq!(q.len(), MAX_WAITING - 1);
    // Chi ha smesso di aspettare esce dalla coda senza che il comando si esegua.
    let mut q: Queue<bool> = Queue::default();
    let alive = q.push(r(), true, now, Duration::from_secs(60)).unwrap();
    let dead = q.push(r(), false, now, Duration::from_secs(60)).unwrap();
    let taken = q.take_alive(now, |a| *a);
    assert_eq!(taken.iter().map(|i| i.id).collect::<Vec<_>>(), [alive]);
    assert_eq!((q.answer(dead), taken[0].deadline), (None, now + Duration::from_secs(60)));
}

/// REQ-373: la memoria segue i dati arrivati; risposte troppo grandi, chiuse, in ritardo o rovinate si distinguono.
#[test]
fn frames_and_missing_replies() {
    let mut short = (1000u32).to_le_bytes().to_vec();
    short.extend([b'x'; 10]);
    assert!(read_frame(&short[..]).is_err());
    let huge = Reply::done("x".repeat(MAX_FRAME), json!(null));
    let encoded = encode_reply(&huge);
    assert!(encoded.len() < 1024);
    assert!(read_reply(&encoded[..]).unwrap().testo.starts_with("La risposta supera 24 MB"));
    assert_eq!(read_reply(&[][..]), Err(Missing::Closed));
    assert_eq!(read_reply(&[3, 0, 0, 0, b'n', b'o', b'!'][..]), Err(Missing::Malformed));
    struct Slow;
    impl std::io::Read for Slow {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::TimedOut.into())
        }
    }
    assert_eq!(read_reply(Slow), Err(Missing::Late));
}

/// REQ-374: chi ascolta deve essere un Fantino.
#[test]
fn recognizes_fantino() {
    let exe = if cfg!(windows) { r"C:\Programmi\Fantino\FANTINO.EXE" } else { "/usr/bin/fantino" };
    assert!(peer::is_fantino(Path::new(exe)));
    assert!(peer::is_fantino(Path::new(if cfg!(windows) { r"C:\x\fantino.exe" } else { "/opt/fantino (deleted)" })));
    assert!(!peer::is_fantino(Path::new(if cfg!(windows) { r"C:\x\falso.exe" } else { "/usr/bin/python3" })));
}

/// REQ-374: su Linux la cartella del canale è privata, il socket rimasto si toglie solo se nessuno ascolta.
#[cfg(unix)]
#[test]
fn private_channel_folder() {
    use std::os::unix::fs::PermissionsExt;
    let d = temp("canale");
    let dir = d.join("privata");
    peer::private_dir(&dir).unwrap();
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(peer::private_dir(&dir).is_err());
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let name = dir.join("prova.sock");
    let first = peer::bind(&name).unwrap();
    assert_eq!(std::fs::metadata(&name).unwrap().permissions().mode() & 0o777, 0o600);
    // Qualcuno ascolta: non si toglie.
    assert!(peer::bind(&name).is_err());
    drop(first);
    // Nessuno ascolta più: il socket rimasto si toglie e si ascolta di nuovo. Un processo appena nato da un altro
    // test può tenere il socket finché non fa `exec`: si riprova per poco.
    let mut tries = 0;
    let again = loop {
        match peer::bind(&name) {
            Ok(l) => break l,
            Err(_) if tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => panic!("{e}"),
        }
    };
    // Chi si collega e chiude si riconosce senza aspettare.
    let client = std::os::unix::net::UnixStream::connect(&name).unwrap();
    let (server, _) = again.accept().unwrap();
    assert!(!peer::hung_up(&server));
    drop(client);
    assert!(peer::hung_up(&server));
    // Un file che non è un socket non si toglie mai.
    let plain = dir.join("file.sock");
    std::fs::write(&plain, "dati").unwrap();
    assert!(peer::bind(&plain).is_err());
    assert_eq!(std::fs::read_to_string(&plain).unwrap(), "dati");
    std::fs::remove_dir_all(&d).unwrap();
}
