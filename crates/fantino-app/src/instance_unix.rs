//! Canale tra i lanci su Linux: un socket Unix nella cartella dell'utente, leggibile e scrivibile solo da lui. È nei due
//! sensi: i comandi degli agenti ricevono una risposta (REQ-373).
use super::{Asked, Message};
use fantino_core::agents::wire;
use std::{
    io::{self, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

pub type Name = PathBuf;

/// Chi non scrive o non legge entro questo tempo viene lasciato.
const WAIT: Duration = Duration::from_secs(2);

/// In XDG_RUNTIME_DIR, che è solo dell'utente; altrimenti nella cartella dei dati.
pub fn name(data: &Path, key: &str) -> Name {
    dirs::runtime_dir().unwrap_or_else(|| data.to_path_buf()).join(format!("fantino-{key}.sock"))
}

impl super::Conn for UnixStream {
    fn patience(&mut self, wait: Duration) {
        let _ = self.set_read_timeout(Some(wait));
    }
}

/// Chi chiama tiene il lucchetto: un socket rimasto da una chiusura improvvisa si può togliere.
pub fn listen(name: &Name, tx: Sender<Message>) {
    let _ = std::fs::remove_file(name);
    let Ok(listener) = UnixListener::bind(name) else { return };
    if std::fs::set_permissions(name, std::fs::Permissions::from_mode(0o600)).is_err() {
        return;
    }
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            thread::spawn(move || {
                if stream.set_read_timeout(Some(WAIT)).is_ok() && stream.set_write_timeout(Some(Duration::from_secs(30))).is_ok() {
                    super::receive(stream, &tx);
                }
            });
        }
    });
}

pub fn send(name: &Name, message: &[u8]) -> io::Result<()> {
    let mut s = UnixStream::connect(name)?;
    s.set_write_timeout(Some(WAIT))?;
    s.write_all(message)?;
    s.shutdown(std::net::Shutdown::Write)
}

/// Manda una richiesta di un agente e ne legge la risposta, solo se il socket è dell'utente (REQ-374).
pub fn exchange(name: &Name, request: &[u8]) -> Asked {
    let Ok(meta) = std::fs::symlink_metadata(name) else { return Asked::Closed };
    // SAFETY: geteuid non ha precondizioni.
    if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return Asked::OtherUser;
    }
    let Ok(mut s) = UnixStream::connect(name) else { return Asked::Closed };
    if s.set_write_timeout(Some(Duration::from_secs(30))).is_err() || s.write_all(request).is_err() {
        return Asked::Old;
    }
    // Un Fantino che non conosce i comandi legge fino alla fine e chiude senza rispondere.
    let _ = s.shutdown(std::net::Shutdown::Write);
    match wire::read_frame(&mut s).ok().and_then(|b| wire::decode_reply(&b)) {
        Some(r) => Asked::Reply(r),
        None => Asked::Old,
    }
}
