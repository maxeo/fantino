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
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ReadError {
    Binary,
    Large { size: u64 },
    Io { message: String },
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

/// Versione di un contenuto: lunghezza e impronta di tutti i byte.
pub fn version_of(bytes: &[u8]) -> String {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    h.write(bytes);
    format!("{:x}-{:016x}", bytes.len(), h.finish())
}

pub fn read(root: &Path, rel: &str, large: bool) -> Result<Doc, ReadError> {
    let io = |e: io::Error| ReadError::Io { message: message(&e) };
    let path = resolve(root, rel).map_err(io)?;
    let meta = fs::metadata(&path).map_err(io)?;
    if meta.len() > LARGE && !large {
        return Err(ReadError::Large { size: meta.len() });
    }
    let bytes = fs::read(&path).map_err(io)?;
    let Decoded::Text { text, format, lossless } = text::decode(&bytes) else { return Err(ReadError::Binary) };
    let note = if !lossless {
        Some("il file contiene byte non validi per la sua codifica".to_string())
    } else if meta.len() > LARGE {
        Some("file molto grande".to_string())
    } else {
        None
    };
    let readonly = note.is_some() || is_readonly(&path, &meta);
    Ok(Doc { text, version: version_of(&bytes), format, readonly, note })
}

/// Versione attuale su disco, `None` se il file non esiste più.
pub fn version(root: &Path, rel: &str) -> io::Result<Option<String>> {
    match fs::read(resolve(root, rel)?) {
        Ok(b) => Ok(Some(version_of(&b))),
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

/// Salva `text` (righe separate da `\n`) al posto della versione `base`.
/// Con `base` assente il file deve non esistere: serve a ricrearlo. `format` vale solo in quel caso,
/// altrimenti codifica e fine riga si prendono dal file su disco.
pub fn save(root: &Path, rel: &str, text: &str, base: Option<&str>, format: &Format) -> Result<Saved, String> {
    let path = resolve(root, rel).map_err(|e| message(&e))?;
    let Some(base) = base else { return create(&path, text, format) };
    let path = real_path(&path).map_err(|e| message(&e))?;
    let disk = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Saved::Deleted),
        Err(e) => return Err(message(&e)),
    };
    let now = version_of(&disk);
    if now != base {
        return Ok(Saved::Changed { version: now });
    }
    let Decoded::Text { text: old, format, lossless: true } = text::decode(&disk) else {
        return Err("il file su disco non si può riscrivere senza perdere caratteri".into());
    };
    let bytes = text::encode(&text::apply_eol(text, Some(&old), &format.eol), &format)?;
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
    let result = (|| {
        write_new(&tmp, &bytes)?;
        #[cfg(unix)]
        fs::set_permissions(&tmp, meta.permissions())?;
        // Un altro programma, per esempio git o l'antivirus, può tenere aperto il file per un attimo: si riprova per poco.
        let mut attempt = 1;
        loop {
            // Ultimo controllo subito prima della sostituzione, dopo la parte lenta; si ripete a ogni tentativo.
            let done = match fs::read(&path) {
                Ok(b) if version_of(&b) == base => replace(&path, &tmp),
                Ok(b) => return Ok(Saved::Changed { version: version_of(&b) }),
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Saved::Deleted),
                Err(e) => Err(e),
            };
            match done {
                Ok(()) => return Ok(Saved::Saved { version: version_of(&bytes) }),
                Err(e) if busy(&e) && attempt < ATTEMPTS => std::thread::sleep(PAUSE),
                Err(e) => return Err(e),
            }
            attempt += 1;
        }
    })();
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
    match write_new(path, &bytes) {
        Ok(()) => Ok(Saved::Saved { version: version_of(&bytes) }),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let now = fs::read(path).map(|b| version_of(&b)).map_err(|e| message(&e))?;
            Ok(Saved::Changed { version: now })
        }
        Err(e) => Err(message(&e)),
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Un collegamento simbolico resta tale: si scrive il file a cui punta.
fn real_path(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => fs::canonicalize(path),
        _ => Ok(path.to_path_buf()),
    }
}

/// File temporaneo nella stessa cartella, così la sostituzione non attraversa dischi diversi.
fn temp_path(path: &Path) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{}-{}.fantino", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

#[cfg(windows)]
fn replace(path: &Path, tmp: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ReplaceFileW(replaced: *const u16, replacement: *const u16, backup: *const u16, flags: u32, x: *mut u8, y: *mut u8) -> i32;
    }
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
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
        // 1176: il vecchio file è già stato tolto e il nuovo è ancora col nome temporaneo.
        Some(1 | 50 | 87 | 1176) => fs::rename(tmp, path),
        _ => Err(e),
    }
}

#[cfg(not(windows))]
fn replace(path: &Path, tmp: &Path) -> io::Result<()> {
    fs::rename(tmp, path)
}

/// Motivo dell'errore in italiano, per la barra della scheda.
pub fn message(e: &io::Error) -> String {
    use io::ErrorKind::*;
    match (e.raw_os_error(), e.kind()) {
        (Some(32 | 33), _) => "file bloccato da un altro programma".into(),
        (Some(39 | 112), _) | (_, StorageFull) => "disco pieno".into(),
        (_, NotFound) => "file o cartella non trovati".into(),
        (_, PermissionDenied) => "permessi mancanti".into(),
        (_, ReadOnlyFilesystem) => "disco in sola lettura".into(),
        _ => e.to_string(),
    }
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
