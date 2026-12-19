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
    // Una XDG_RUNTIME_DIR che non è privata non si usa: si passa alla riserva.
    match dirs::runtime_dir().filter(|d| peer::private_dir(d).is_ok()) {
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
    fn release(&mut self) {
        self._ticket = None;
    }
    fn gone(&self) -> bool {
        peer::hung_up(&self.s)
    }
}

/// Chi chiama tiene il lucchetto. Un socket rimasto da una chiusura improvvisa si toglie solo se è dell'utente e nessuno
/// lo ascolta; all'uscita normale Fantino toglie il suo.
pub fn listen(name: &Name, tx: Sender<Message>) {
    let Ok(listener) = peer::bind(name) else { return };
    thread::spawn(move || {
        for stream in listener.incoming() {
            // Con troppi file aperti accept fallisce subito: una pausa evita di girare a vuoto.
            let Ok(stream) = stream else {
                thread::sleep(Duration::from_millis(100));
                continue;
            };
            // Solo lo stesso utente; oltre i collegamenti ammessi chi manda un comando riceve «Fantino è occupato».
            if !peer::client_is_me(&stream) {
                continue;
            }
            let ticket = Ticket::take();
            let crowded = ticket.is_none();
            let tx = tx.clone();
            thread::spawn(move || super::receive(Timed { s: stream, at: Instant::now() + WAIT, _ticket: ticket }, &tx, crowded));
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
pub fn exchange(name: &Name, request: &[u8], wait: Duration, cancel: &super::Cancel) -> Asked {
    let s = match peer::connect(name) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Asked::OtherUser,
        Err(_) => return Asked::Closed,
    };
    if let Ok(other) = s.try_clone() {
        cancel.arm(Box::new(move || {
            let _ = other.shutdown(std::net::Shutdown::Both);
        }));
    }
    let mut t = Timed { s, at: Instant::now() + wait, _ticket: None };
    if let Err(e) = t.write_all(request) {
        return if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) { Asked::Late } else { Asked::Old };
    }
    // La scrittura resta aperta: chiuderla direbbe a Fantino che chi aspetta se n'è andato. Un Fantino che non conosce
    // i comandi chiude da solo dopo due secondi senza rispondere.
    Asked::from(wire::read_reply(&mut t))
}
