//! Confini dei percorsi chiesti dagli agenti (REQ-377, REQ-378): un percorso vale solo se la sua destinazione effettiva,
//! dopo collegamenti simbolici e junction, sta nella cartella del progetto. I file si aprono una volta e si controlla
//! il percorso del file aperto, così tra controllo e lettura non può cambiare nulla.
use std::{
    fs::{File, Metadata},
    io,
    path::{Component, Path, PathBuf},
};

/// Percorso assoluto senza `.` e `..`: sul canale arrivano solo percorsi già risolti da chi manda il comando.
pub fn plain(path: &Path) -> Result<(), String> {
    let ok = path.is_absolute()
        && path.components().all(|c| matches!(c, Component::Prefix(_) | Component::RootDir | Component::Normal(_)))
        && !path.as_os_str().as_encoded_bytes().contains(&0);
    if ok { Ok(()) } else { Err(format!("Percorso non valido: {}", path.display())) }
}

fn outside(path: &Path) -> String {
    format!("{} porta fuori dal progetto", path.display())
}

/// Vero se `inner`, già canonico, sta in `root`, già canonica, o è la root stessa.
fn within(root: &Path, inner: &Path) -> bool {
    let (r, i) = (root.components().collect::<Vec<_>>(), inner.components().collect::<Vec<_>>());
    if i.len() < r.len() {
        return false;
    }
    r.iter().zip(&i).all(|(a, b)| if cfg!(windows) { a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) } else { a == b })
}

fn canonical_root(root: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(root).map_err(|e| format!("{}: {}", root.display(), crate::document::message(&e)))
}

/// Destinazione effettiva di `path`, che può anche non esistere ancora (un file nuovo proposto o una tappa): allora
/// conta la sua cartella esistente più vicina, e i nomi che mancano non possono uscire.
pub fn target(root: &Path, path: &Path) -> Result<PathBuf, String> {
    plain(path)?;
    let root = canonical_root(root)?;
    let mut existing = path.to_path_buf();
    let mut rest = Vec::new();
    loop {
        match std::fs::canonicalize(&existing) {
            Ok(c) => {
                let full = rest.iter().rev().fold(c, |p: PathBuf, n: &std::ffi::OsString| p.join(n));
                return if within(&root, &full) { Ok(full) } else { Err(outside(path)) };
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let Some(name) = existing.file_name().map(|n| n.to_os_string()) else { return Err(outside(path)) };
                rest.push(name);
                if !existing.pop() {
                    return Err(outside(path));
                }
            }
            Err(e) => return Err(format!("{}: {}", path.display(), crate::document::message(&e))),
        }
    }
}

/// Apre un file del progetto in lettura: solo file normali, mai cartelle, code FIFO o dispositivi, e solo se il file
/// aperto sta davvero nel progetto.
pub fn open(root: &Path, path: &Path) -> Result<(File, Metadata), String> {
    open_real(root, path).map(|(f, m, _)| (f, m))
}

/// Come `open`, con il percorso reale del file aperto.
pub fn open_real(root: &Path, path: &Path) -> Result<(File, Metadata, PathBuf), String> {
    plain(path)?;
    let root = canonical_root(root)?;
    let missing = |e: io::Error| match e.kind() {
        io::ErrorKind::NotFound => format!("File non trovato: {}", path.display()),
        _ => format!("{} non si può aprire come testo: {}", path.display(), crate::document::message(&e)),
    };
    // Prima di aprire: una coda FIFO bloccherebbe la lettura.
    if !std::fs::metadata(path).map_err(missing)?.is_file() {
        return Err(format!("{} non è un file", path.display()));
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let file = options.open(path).map_err(missing)?;
    let meta = file.metadata().map_err(missing)?;
    if !meta.is_file() {
        return Err(format!("{} non è un file", path.display()));
    }
    let real = opened_path(&file).map_err(missing)?;
    if !within(&root, &real) {
        return Err(outside(path));
    }
    Ok((file, meta, real))
}

/// Percorso del file aperto, come lo vede il sistema.
#[cfg(windows)]
fn opened_path(file: &File) -> io::Result<PathBuf> {
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut buf = vec![0u16; 1024];
    loop {
        // SAFETY: maniglia valida del file e buffer lungo `buf.len()`.
        let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0) } as usize;
        if n == 0 {
            return Err(io::Error::last_os_error());
        }
        if n < buf.len() {
            return Ok(std::ffi::OsString::from_wide(&buf[..n]).into());
        }
        buf.resize(n + 1, 0);
    }
}

#[cfg(unix)]
fn opened_path(file: &File) -> io::Result<PathBuf> {
    use std::os::fd::AsRawFd;
    std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
}
