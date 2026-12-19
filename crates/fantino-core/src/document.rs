//! Lettura e salvataggio dei file aperti nelle schede, senza mai sovrascrivere una versione mai letta.
use crate::files::resolve;
use crate::text::{self, Decoded, Format};
use serde::Serialize;
use std::{
    fs, io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

/// Oltre questa dimensione il file si apre solo dopo una conferma, in sola lettura.
pub const LARGE: u64 = 10 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Doc {
    pub text: String,
    /// Identifica il contenuto letto: il salvataggio riesce solo se il disco ha ancora questa versione.
    pub version: String,
    pub format: Format,
    pub readonly: bool,
    /// Motivo della sola lettura, quando non dipende dal file su disco.
    pub note: Option<String>,
    /// Percorso reale del file letto, dopo collegamenti e junction (REQ-393).
    pub real: PathBuf,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ReadError {
    Binary,
    Large { size: u64 },
    Io { message: String },
    /// Il file c'è ma non si riesce a leggerlo, per esempio per l'accesso negato (REQ-103).
    Unreadable { message: String },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Saved {
    Saved { version: String },
    /// Il file su disco non è più quello letto: niente è stato scritto.
    Changed { version: String },
    /// Il file non c'è più: niente è stato scritto.
    Deleted,
}

/// Anche un collegamento reindirizzato a un file identico cambia versione.
pub(crate) fn version_of(path: &Path, bytes: &[u8]) -> String {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    std::hash::Hash::hash(path, &mut h);
    h.write(bytes);
    format!("{:x}-{:016x}", bytes.len(), h.finish())
}

pub fn read(root: &Path, rel: &str, large: bool) -> Result<Doc, ReadError> {
    read_with(root, rel, large, false)
}

/// Come `read`; con `confined` il file si apre solo se, dopo collegamenti e junction, sta nel progetto, e si legge da
/// quello stesso file aperto: vale per le schede aperte da un agente o da una tappa (REQ-387, REQ-396).
pub fn read_with(root: &Path, rel: &str, large: bool, confined: bool) -> Result<Doc, ReadError> {
    let io = |e: io::Error| ReadError::Io { message: message(&e) };
    let unreadable = |e: io::Error| ReadError::Unreadable { message: message(&e) };
    let (path, mut file, meta) = if confined {
        let (file, meta, real) = crate::agents::confine::open_real(root, &resolve(root, rel).map_err(io)?).map_err(|message| ReadError::Io { message })?;
        (real, file, meta)
    } else {
        let path = fs::canonicalize(resolve(root, rel).map_err(io)?).map_err(io)?;
        let meta = fs::metadata(&path).map_err(io)?;
        let file = fs::File::open(&path).map_err(unreadable)?;
        (path, file, meta)
    };
    if meta.len() > LARGE && !large {
        // Un file binario non si apre come testo a qualunque dimensione: non serve chiedere (REQ-103).
        let mut head = Vec::new();
        io::Read::read_to_end(&mut io::Read::take(&mut file, 8192), &mut head).map_err(unreadable)?;
        if !matches!(text::decode(&head), Decoded::Text { .. }) {
            return Err(ReadError::Binary);
        }
        return Err(ReadError::Large { size: meta.len() });
    }
    let mut bytes = Vec::new();
    io::Read::read_to_end(&mut file, &mut bytes).map_err(unreadable)?;
    if bytes.len() as u64 > LARGE && !large {
        return Err(ReadError::Large { size: bytes.len() as u64 });
    }
    let Decoded::Text { text, format, lossless } = text::decode(&bytes) else { return Err(ReadError::Binary) };
    let note = if !lossless {
        Some("il file contiene byte non validi per la sua codifica".to_string())
    } else if bytes.len() as u64 > LARGE {
        Some("file molto grande".to_string())
    } else {
        None
    };
    let readonly = note.is_some() || is_readonly(&path, &meta);
    Ok(Doc { text, version: version_of(&path, &bytes), format, readonly, note, real: path })
}

/// Versione attuale su disco, `None` se il file non esiste più.
pub fn version(root: &Path, rel: &str) -> io::Result<Option<String>> {
    match fs::canonicalize(resolve(root, rel)?).and_then(|p| fs::read(&p).map(|b| version_of(&p, &b))) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn is_readonly(path: &Path, meta: &fs::Metadata) -> bool {
    if meta.permissions().readonly() {
        return true;
    }
    // Su Linux i permessi dipendono anche da proprietario e gruppo: si prova ad aprirlo in scrittura, senza toccarlo.
    cfg!(unix) && fs::OpenOptions::new().write(true).open(path).is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
}

/// Il pull attende i salvataggi già partiti. Quelli successivi controlleranno la versione dopo il pull.
/// Progetti diversi nella stessa cartella di lavoro condividono il blocco.
pub(crate) fn writes(top: &Path) -> std::sync::Arc<std::sync::RwLock<()>> {
    use std::{collections::HashMap, sync::{Arc, LazyLock, Mutex, RwLock, Weak}};
    static LOCKS: LazyLock<Mutex<HashMap<PathBuf, Weak<RwLock<()>>>>> = LazyLock::new(Default::default);
    let mut locks = LOCKS.lock().unwrap();
    if let Some(lock) = locks.get(top).and_then(Weak::upgrade) { return lock; }
    locks.retain(|_, v| v.strong_count() > 0);
    let lock = Arc::new(RwLock::new(()));
    locks.insert(top.to_owned(), Arc::downgrade(&lock));
    lock
}

/// Salva `text` (righe separate da `\n`) al posto della versione `base`.
/// Con `base` assente il file deve non esistere: serve a ricrearlo. `format` vale solo in quel caso,
/// altrimenti codifica e fine riga si prendono dal file su disco.
pub fn save(root: &Path, rel: &str, text: &str, base: Option<&str>, format: &Format) -> Result<Saved, String> {
    let lock = crate::repo::locate(root).map_or_else(|| writes(root), |p| writes(&p.top));
    let _saving = lock.read().unwrap();
    let path = resolve(root, rel).map_err(|e| message(&e))?;
    let Some(base) = base else { return create(&path, text, format) };
    let path = match fs::canonicalize(&path) {
        Ok(p) => p,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Saved::Deleted),
        Err(e) => return Err(message(&e)),
    };
    let disk = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Saved::Deleted),
        Err(e) => return Err(message(&e)),
    };
    let now = version_of(&path, &disk);
    if now != base {
        return Ok(Saved::Changed { version: now });
    }
    let Decoded::Text { text: old, format: mut current, lossless: true } = text::decode(&disk) else {
        return Err("il file su disco non si può riscrivere senza perdere caratteri".into());
    };
    // Dopo aver tolto l'ultimo accento, il solo ASCII non identifica più la codifica.
    if disk.is_ascii() && format.encoding == "windows-1252" {
        current.encoding = format.encoding.clone();
    }
    let bytes = text::encode(&text::apply_eol(text, Some(&old), &current.eol), &current)?;
    // Testo uguale a quello su disco: il file non si riscrive.
    if bytes == disk {
        return Ok(Saved::Saved { version: now });
    }
    let meta = fs::metadata(&path).map_err(|e| message(&e))?;
    // Su Linux la sostituzione chiede solo i permessi della cartella: si controllano quelli del file.
    if is_readonly(&path, &meta) {
        return Err("il file è in sola lettura".into());
    }
    let tmp = temp_path(&path);
    write_new(&tmp, &bytes, true).map_err(|e| message(&e))?;
    let result = (|| {
        #[cfg(unix)]
        fs::set_permissions(&tmp, meta.permissions())?;
        // Un altro programma, per esempio git o l'antivirus, può tenere aperto il file per un attimo: si riprova per poco.
        let mut attempt = 1;
        loop {
            // Ultimo controllo subito prima della sostituzione, dopo la parte lenta; si ripete a ogni tentativo.
            // Due progetti possono avere aperto lo stesso file.
            static COMMIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let guard = COMMIT.lock().unwrap();
            let done = match version(root, rel) {
                Ok(Some(v)) if v == base => replace(&path, &tmp),
                Ok(Some(version)) => return Ok(Saved::Changed { version }),
                Ok(None) => return Ok(Saved::Deleted),
                Err(e) => Err(e),
            };
            drop(guard);
            match done {
                Ok(()) => return Ok(Saved::Saved { version: version_of(&path, &bytes) }),
                Err(e) if busy(&e) && attempt < ATTEMPTS => std::thread::sleep(PAUSE),
                Err(e) => return Err(e),
            }
            attempt += 1;
        }
    })();
    if let Err(e) = &result {
        if cfg!(windows) && matches!(e.raw_os_error(), Some(1176 | 1177)) {
            return recover(&path, &tmp, &bytes);
        }
    }
    if !matches!(result, Ok(Saved::Saved { .. })) {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(|e| message(&e))
}

const ATTEMPTS: u32 = 20;
const PAUSE: std::time::Duration = std::time::Duration::from_millis(25);

/// File aperto in quel momento da un altro programma senza permettere la sostituzione.
fn busy(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 1175))
}

/// Ricrea un file eliminato; se intanto è ricomparso non lo tocca.
fn create(path: &Path, text: &str, format: &Format) -> Result<Saved, String> {
    let bytes = text::encode(&text::apply_eol(text, None, &format.eol), format)?;
    let parent = fs::canonicalize(path.parent().ok_or("percorso non valido")?).map_err(|e| message(&e))?;
    let target = parent.join(path.file_name().ok_or("nome non valido")?);
    let path = target.as_path();
    let tmp = temp_path(path);
    write_new(&tmp, &bytes, false).map_err(|e| message(&e))?;
    let result = publish(&tmp, path);
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    match result {
        Ok(()) => Ok(Saved::Saved { version: version_of(&path, &bytes) }),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let now = fs::canonicalize(path).and_then(|p| fs::read(&p).map(|b| version_of(&p, &b))).map_err(|e| message(&e))?;
            Ok(Saved::Changed { version: now })
        }
        Err(e) => Err(message(&e)),
    }
}

/// `private`: leggibile solo dal proprietario, finché non riceve i permessi del file che sostituisce.
#[cfg_attr(not(unix), allow(unused_variables))]
fn write_new(path: &Path, bytes: &[u8], private: bool) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.write(true).create_new(true).open(path)?;
    let result = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    if result.is_err() { let _ = fs::remove_file(path); }
    result
}

// Dopo 1176 o 1177 il nome originale può essere libero. Non cancellare l'unica copia.
fn recover(path: &Path, tmp: &Path, bytes: &[u8]) -> Result<Saved, String> {
    publish(tmp, path).map_err(|e| format!("{} - testo conservato in {}", message(&e), tmp.display()))?;
    Ok(Saved::Saved { version: version_of(path, bytes) })
}

/// Rinomina o sposta senza mai sostituire la destinazione.
#[cfg(not(windows))]
pub(crate) fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let (a, b) = (CString::new(from.as_os_str().as_bytes())?, CString::new(to.as_os_str().as_bytes())?);
        // SAFETY: due percorsi terminati da zero e vivi fino al ritorno.
        if unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) } == 0 {
            return Ok(());
        }
        // Senza RENAME_NOREPLACE una verifica separata lascerebbe una finestra di sovrascrittura.
        Err(io::Error::last_os_error())
    }
    #[cfg(not(target_os = "linux"))]
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(not(windows))]
fn publish(tmp: &Path, path: &Path) -> io::Result<()> {
    fs::hard_link(tmp, path)?;
    let _ = fs::remove_file(tmp);
    Ok(())
}

#[cfg(windows)]
fn wide(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}

#[cfg(windows)]
use move_new as publish;

#[cfg(windows)]
pub(crate) fn move_new(tmp: &Path, path: &Path) -> io::Result<()> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileW(from: *const u16, to: *const u16) -> i32;
    }
    // SAFETY: nomi terminati da zero e validi fino al ritorno. Non sostituisce file esistenti.
    if unsafe { MoveFileW(wide(tmp).as_ptr(), wide(path).as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// File temporaneo nella stessa cartella, così la sostituzione non attraversa dischi diversi.
pub(crate) fn temp_path(path: &Path) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{}-{}.fantino", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

#[cfg(windows)]
fn replace(path: &Path, tmp: &Path) -> io::Result<()> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ReplaceFileW(replaced: *const u16, replacement: *const u16, backup: *const u16, flags: u32, x: *mut u8, y: *mut u8) -> i32;
    }
    const IGNORE_MERGE_ERRORS: u32 = 2;
    // ReplaceFileW conserva attributi, permessi e data di creazione del file sostituito.
    // SAFETY: stringhe terminate da zero che restano vive per tutta la chiamata; gli altri puntatori sono nulli.
    let ok = unsafe { ReplaceFileW(wide(path).as_ptr(), wide(tmp).as_ptr(), std::ptr::null(), IGNORE_MERGE_ERRORS, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok != 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    match e.raw_os_error() {
        // File system che non conoscono ReplaceFileW: si sostituisce con un semplice rinomina.
        Some(1 | 50 | 87) => fs::rename(tmp, path),
        _ => Err(e),
    }
}

#[cfg(not(windows))]
fn replace(path: &Path, tmp: &Path) -> io::Result<()> {
    fs::rename(tmp, path)
}

/// Motivo dell'errore in italiano, per la barra della scheda e per ogni errore di sistema mostrato (REQ-6).
/// I messaggi scritti da Fantino restano com'erano; quelli del sistema, in inglese su Linux, diventano italiani.
pub fn message(e: &io::Error) -> String {
    use io::ErrorKind::*;
    match (e.raw_os_error(), e.kind()) {
        (None, _) if e.get_ref().is_some() => e.to_string(),
        #[cfg(windows)]
        (Some(32 | 33), _) => "file bloccato da un altro programma".into(),
        #[cfg(windows)]
        (Some(39 | 112), _) => "disco pieno".into(),
        (_, StorageFull) => "disco pieno".into(),
        (_, QuotaExceeded) => "quota di spazio esaurita".into(),
        (_, NetworkUnreachable | NetworkDown) => "rete non raggiungibile".into(),
        (_, HostUnreachable) => "computer non raggiungibile".into(),
        (_, BrokenPipe) => "comunicazione interrotta".into(),
        (_, DirectoryNotEmpty) => "cartella non vuota".into(),
        (_, NotFound) => "file o cartella non trovati".into(),
        (_, PermissionDenied) => "permessi mancanti".into(),
        (_, ReadOnlyFilesystem) => "disco in sola lettura".into(),
        (_, IsADirectory) => "è una cartella".into(),
        (_, NotADirectory) => "un elemento del percorso non è una cartella".into(),
        (_, AlreadyExists) => "esiste già".into(),
        (_, InvalidFilename) => "nome non valido".into(),
        (_, FileTooLarge) => "file troppo grande".into(),
        (_, ResourceBusy | ExecutableFileBusy) => "file in uso da un altro programma".into(),
        (_, TimedOut) => "tempo scaduto".into(),
        (_, OutOfMemory) => "memoria esaurita".into(),
        (_, UnexpectedEof) => "file interrotto prima della fine".into(),
        (Some(code), _) => format!("errore del sistema {code}"),
        _ => "errore del sistema".into(),
    }
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
