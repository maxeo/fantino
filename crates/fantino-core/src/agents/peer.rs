//! Chi c'è all'altro capo del canale locale (REQ-373, REQ-374): lo stesso utente e, per chi manda un comando, un
//! Fantino. Su Linux anche la cartella privata del socket e la sua pulizia.
use std::path::Path;

/// Vero se l'eseguibile è un Fantino, dal nome del file: «fantino» su Linux, «fantino.exe» su Windows.
pub fn is_fantino(exe: &Path) -> bool {
    let Some(name) = exe.file_name().map(|n| n.to_string_lossy().into_owned()) else { return false };
    // Linux scrive « (deleted)» dopo il nome di un eseguibile sostituito da un aggiornamento.
    let name = name.strip_suffix(" (deleted)").unwrap_or(&name);
    if cfg!(windows) { name.eq_ignore_ascii_case("fantino.exe") } else { name == "fantino" }
}

#[cfg(unix)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use std::{
        fs::DirBuilder,
        io,
        os::unix::{
            fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
            io::AsRawFd,
            net::{UnixListener, UnixStream},
        },
        path::{Path, PathBuf},
        sync::Mutex,
    };

    fn me() -> u32 {
        // SAFETY: geteuid non ha precondizioni.
        unsafe { libc::geteuid() }
    }

    /// Processo e utente all'altro capo del socket, dati dal sistema (SO_PEERCRED).
    pub fn peer(s: &UnixStream) -> io::Result<(i32, u32)> {
        let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: struttura e lunghezza valide per SO_PEERCRED.
        let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) };
        if r != 0 { Err(io::Error::last_os_error()) } else { Ok((cred.pid, cred.uid)) }
    }

    /// Chi si collega a Fantino è dello stesso utente.
    pub fn client_is_me(s: &UnixStream) -> bool {
        peer(s).is_ok_and(|(_, uid)| uid == me())
    }

    /// Chi ascolta è un Fantino dello stesso utente (REQ-374).
    pub fn server_is_fantino(s: &UnixStream) -> bool {
        peer(s).is_ok_and(|(pid, uid)| uid == me() && std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| super::is_fantino(&exe)))
    }

    /// Cartella solo dell'utente: si crea con permessi 700 e si controlla che non sia un collegamento, che sia sua e
    /// che nessun altro possa entrarci.
    pub fn private_dir(dir: &Path) -> io::Result<()> {
        match DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let meta = std::fs::symlink_metadata(dir)?;
        if !meta.is_dir() || meta.uid() != me() || meta.mode() & 0o077 != 0 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "cartella del canale non privata"));
        }
        Ok(())
    }

    /// Chi si è collegato ha chiuso: una lettura senza attesa trova la fine (i client non chiudono prima la scrittura).
    pub fn hung_up(s: &UnixStream) -> bool {
        let mut byte = 0u8;
        // SAFETY: buffer di un byte valido; MSG_PEEK non consuma i dati.
        let n = unsafe { libc::recv(s.as_raw_fd(), (&raw mut byte).cast(), 1, libc::MSG_PEEK | libc::MSG_DONTWAIT) };
        n == 0 || (n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::WouldBlock)
    }

    /// Socket da togliere all'uscita normale di Fantino, con dispositivo e inode di quando è stato creato.
    static BOUND: Mutex<Option<(PathBuf, u64, u64)>> = Mutex::new(None);

    extern "C" fn remove_bound() {
        if let Ok(Some((p, dev, ino))) = BOUND.lock().map(|b| b.clone()) {
            // Solo se è ancora il socket creato da questo Fantino.
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.dev() == dev && m.ino() == ino) {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    /// Ascolta su `name`, in una cartella privata. Un socket rimasto da una chiusura improvvisa si toglie solo se è
    /// dell'utente e nessuno lo ascolta; se qualcuno lo ascolta non si tocca.
    pub fn bind(name: &Path) -> io::Result<UnixListener> {
        private_dir(name.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        if let Ok(meta) = std::fs::symlink_metadata(name) {
            let refused = matches!(UnixStream::connect(name), Err(e) if e.kind() == io::ErrorKind::ConnectionRefused);
            if meta.uid() != me() || !meta.file_type().is_socket() || !refused {
                return Err(io::Error::new(io::ErrorKind::AddrInUse, "canale occupato"));
            }
            std::fs::remove_file(name)?;
        }
        let listener = UnixListener::bind(name)?;
        std::fs::set_permissions(name, std::fs::Permissions::from_mode(0o600))?;
        let meta = std::fs::symlink_metadata(name)?;
        let first = BOUND.lock().map(|mut b| b.replace((name.to_path_buf(), meta.dev(), meta.ino())).is_none()).unwrap_or(false);
        if first {
            // SAFETY: la funzione non prende parametri e non torna mai indietro con un errore.
            unsafe { libc::atexit(remove_bound) };
        }
        Ok(listener)
    }

    /// Prima di scambiare dati: il socket è un file dell'utente, non accessibile ad altri, e chi ascolta è un Fantino.
    pub fn connect(name: &Path) -> io::Result<UnixStream> {
        let meta = std::fs::symlink_metadata(name)?;
        if meta.uid() != me() || meta.mode() & 0o077 != 0 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "canale di un altro utente"));
        }
        let s = UnixStream::connect(name)?;
        if !server_is_fantino(&s) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "canale di un altro programma"));
        }
        Ok(s)
    }
}
