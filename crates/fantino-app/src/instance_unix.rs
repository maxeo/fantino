//! Canale tra i lanci su Linux: un socket Unix nella cartella dell'utente, leggibile e scrivibile solo da lui.
use std::{
    io::{self, Write},
    os::unix::{
        fs::PermissionsExt,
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

/// Chi chiama tiene il lucchetto: un socket rimasto da una chiusura improvvisa si può togliere.
pub fn listen(name: &Name, tx: Sender<Option<PathBuf>>) {
    let _ = std::fs::remove_file(name);
    let Ok(listener) = UnixListener::bind(name) else { return };
    if std::fs::set_permissions(name, std::fs::Permissions::from_mode(0o600)).is_err() {
        return;
    }
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            thread::spawn(move || {
                if stream.set_read_timeout(Some(WAIT)).is_ok() {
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
