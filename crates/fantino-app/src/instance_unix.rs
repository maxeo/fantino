//! Canale tra i lanci su Linux: un socket Unix in una cartella solo dell'utente. È nei due sensi: i comandi degli
//! agenti ricevono una risposta (REQ-373). Le due parti controllano chi c'è all'altro capo prima di scambiare dati.
use super::{Asked, Message, Ticket};
use fantino_core::agents::{peer, wire};
use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};

pub type Name = PathBuf;

/// Chi non scrive entro questo tempo viene lasciato.
const WAIT: Duration = Duration::from_secs(2);

/// In XDG_RUNTIME_DIR, che è solo dell'utente, come nelle versioni precedenti; altrimenti in una cartella privata
/// dentro la cartella dei dati.
pub fn name(data: &Path, key: &str) -> Name {
    let file = format!("fantino-{key}.sock");
    match dirs::runtime_dir() {
        Some(dir) => dir.join(file),
        None => data.join("canale").join(file),
    }
}

/// Socket con una scadenza assoluta, che non si rinnova a ogni lettura.
struct Timed {
    s: UnixStream,
    at: Instant,
    _ticket: Option<Ticket>,
}

impl Timed {
    fn left(&self) -> io::Result<Duration> {
        let left = self.at.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(io::ErrorKind::TimedOut.into()) } else { Ok(left) }
    }
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.left()?;
        self.s.set_read_timeout(Some(left))?;
        self.s.read(buf)
    }
}

impl Write for Timed {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let left = self.left()?;
        self.s.set_write_timeout(Some(left))?;
        self.s.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.s.flush()
    }
}

impl super::Conn for Timed {
    fn deadline(&mut self, at: Instant) {
        self.at = at;
    }
}

/// Chi chiama tiene il lucchetto. Un socket rimasto da una chiusura improvvisa si toglie solo se è dell'utente e nessuno
/// lo ascolta; all'uscita normale Fantino toglie il suo.
pub fn listen(name: &Name, tx: Sender<Message>) {
    let Ok(listener) = peer::bind(name) else { return };
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // Solo lo stesso utente, e non più di qualche collegamento insieme.
            let Some(ticket) = Ticket::take() else { continue };
            if !peer::client_is_me(&stream) {
                continue;
            }
            let tx = tx.clone();
            thread::spawn(move || super::receive(Timed { s: stream, at: Instant::now() + WAIT, _ticket: Some(ticket) }, &tx));
        }
    });
}

/// Consegna il percorso di un lancio successivo, solo a un Fantino dello stesso utente.
pub fn send(name: &Name, message: &[u8]) -> io::Result<()> {
    let s = peer::connect(name)?;
    let mut t = Timed { s, at: Instant::now() + WAIT, _ticket: None };
    t.write_all(message)?;
    t.s.shutdown(std::net::Shutdown::Write)
}

/// Manda una richiesta di un agente e ne legge la risposta, solo se chi ascolta è un Fantino dello stesso utente (REQ-374).
pub fn exchange(name: &Name, request: &[u8]) -> Asked {
    let s = match peer::connect(name) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Asked::OtherUser,
        Err(_) => return Asked::Closed,
    };
    let mut t = Timed { s, at: Instant::now() + super::CLIENT_WAIT, _ticket: None };
    if let Err(e) = t.write_all(request) {
        return if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) { Asked::Late } else { Asked::Old };
    }
    // Un Fantino che non conosce i comandi legge fino alla fine e chiude senza rispondere.
    let _ = t.s.shutdown(std::net::Shutdown::Write);
    Asked::from(wire::read_reply(&mut t))
}
