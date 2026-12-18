//! Informazioni su un file che non si mostra come testo (REQ-189): tipo e, secondo il tipo, versione e icona di un
//! programma, dimensioni di un'immagine, dati di un certificato, contenuto di un archivio o nome di un carattere.
//! Si leggono solo le parti che servono, sia dal disco sia da una versione di un commit.
use serde::Serialize;
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

mod cert;
mod font;
mod image;
mod pe;
mod zip;

/// Una riga della scheda: etichetta e valore già scritti.
#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub label: String,
    pub value: String,
}

/// Quello che si sa del contenuto; le date e gli attributi del file li aggiunge chi lo legge dal disco.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// Tipo, per esempio «Immagine PNG».
    pub kind: String,
    pub size: u64,
    /// Date in millisecondi e sola lettura: solo per il file su disco.
    pub created: Option<u64>,
    pub modified: Option<u64>,
    pub readonly: bool,
    pub rows: Vec<Row>,
    /// Tipo MIME dell'immagine da mostrare: l'immagine stessa o l'icona del programma.
    pub picture: Option<String>,
}

pub trait Source: Read + Seek {}
impl<T: Read + Seek> Source for T {}

/// Fino a `len` byte da `offset`: meno se il file finisce prima.
pub(crate) fn at(src: &mut dyn Source, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    src.seek(SeekFrom::Start(offset))?;
    let mut buf = Vec::with_capacity(len.min(1 << 20));
    src.take(len as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

pub(crate) fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

pub(crate) fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

pub(crate) fn u64le(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

pub(crate) fn u16be(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

pub(crate) fn u32be(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

pub(crate) fn row(label: &str, value: impl Into<String>) -> Row {
    Row { label: label.into(), value: value.into() }
}

/// Dimensione come la scrive Esplora risorse: «2,4 MB».
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} byte");
    }
    let (mut v, mut u) = (bytes as f64 / 1024.0, 0);
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{v:.1} {}", UNITS[u]).replace('.', ",")
}

/// Numero con i punti delle migliaia: «2.517.248».
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

fn extension(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    base.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

fn kind_of(ext: &str) -> String {
    let known = match ext {
        "exe" => "Programma",
        "dll" => "Libreria",
        "png" => "Immagine PNG",
        "jpg" | "jpeg" => "Immagine JPEG",
        "gif" => "Immagine GIF",
        "bmp" => "Immagine BMP",
        "webp" => "Immagine WebP",
        "ico" => "Icona",
        "cer" | "crt" => "Certificato",
        "pfx" | "p12" => "Certificato con chiave privata",
        "zip" => "Archivio ZIP",
        "nupkg" => "Pacchetto NuGet",
        "vsix" => "Estensione di Visual Studio",
        "ttf" => "Carattere TrueType",
        "otf" => "Carattere OpenType",
        "ttc" => "Raccolta di caratteri",
        "woff" => "Carattere web",
        "pdf" => "Documento PDF",
        "" => return "File".into(),
        _ => return format!("File {}", ext.to_ascii_uppercase()),
    };
    known.into()
}

/// Informazioni sul contenuto di `name` (basta il nome, per l'estensione) lungo `size` byte. Le parti che non si
/// riescono a leggere restano fuori.
pub fn describe(src: &mut dyn Source, name: &str, size: u64) -> Info {
    let ext = extension(name);
    let mut info = Info { kind: kind_of(&ext), size, ..Info::default() };
    match ext.as_str() {
        "exe" | "dll" => {
            if let Some(p) = pe::read(src) {
                info.picture = pe::icon(src, &p).map(|(_, mime)| mime.into());
                info.rows = pe::rows(src, &p);
            }
        }
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" => {
            info.rows = image::rows(src, &ext);
            if !info.rows.is_empty() {
                info.picture = Some(image::mime(&ext).into());
            }
        }
        "cer" | "crt" => info.rows = cert::rows(src),
        "pfx" | "p12" => info.rows = vec![row("Chiavi", "protette da password")],
        "zip" | "nupkg" | "vsix" => info.rows = zip::rows(src, size, ext == "nupkg"),
        "ttf" | "otf" | "ttc" | "woff" => info.rows = font::rows(src),
        _ => {}
    }
    info
}

/// Immagine da mostrare per `name`: il file stesso per un'immagine, l'icona per un programma.
pub fn picture(src: &mut dyn Source, name: &str, size: u64) -> Option<Vec<u8>> {
    /// Oltre questa dimensione un'immagine non si mostra.
    const MAX: u64 = 64 * 1024 * 1024;
    match extension(name).as_str() {
        "exe" | "dll" => pe::read(src).and_then(|p| pe::icon(src, &p)).map(|(bytes, _)| bytes),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" if size <= MAX => at(src, 0, size as usize).ok(),
        _ => None,
    }
}

/// Oltre questa dimensione la versione di un commit non si legge.
const MAX_BLOB: u64 = 64 * 1024 * 1024;

/// Versione di cui si chiedono le informazioni: il file su disco o quella di un commit.
fn open(root: &Path, rel: &str, rev: Option<&str>) -> Result<(Box<dyn Source>, u64, Option<fs::Metadata>), String> {
    let path = crate::files::resolve(root, rel).map_err(|e| crate::document::message(&e))?;
    match rev {
        None => {
            let file = fs::File::open(&path).map_err(|e| crate::document::message(&e))?;
            let meta = file.metadata().map_err(|e| crate::document::message(&e))?;
            Ok((Box::new(io::BufReader::new(file)), meta.len(), Some(meta)))
        }
        Some(rev) => {
            // Anche la versione prima di un commit, con «^».
            if rev != "HEAD" {
                crate::blame::checked(rev.strip_suffix('^').unwrap_or(rev))?;
            }
            let object = format!("{rev}:./{rel}");
            let size = crate::git::git(root, &["cat-file", "-s", &object]).map_err(String::from)?;
            let size: u64 = String::from_utf8_lossy(&size).trim().parse().map_err(|_| "dimensione non valida".to_string())?;
            // Una versione di un commit si legge tutta in memoria: oltre il limite restano tipo e dimensione.
            if size > MAX_BLOB {
                return Ok((Box::new(io::Cursor::new(Vec::new())), size, None));
            }
            let bytes = crate::git::git(root, &["show", "--no-textconv", &object]).map_err(String::from)?;
            let size = bytes.len() as u64;
            Ok((Box::new(io::Cursor::new(bytes)), size, None))
        }
    }
}

fn millis(t: io::Result<SystemTime>) -> Option<u64> {
    Some(t.ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
}

/// Informazioni sul file `rel`, su disco o nella versione `rev` (REQ-189, REQ-165).
pub fn of(root: &Path, rel: &str, rev: Option<&str>) -> Result<Info, String> {
    let (mut info, meta) = match open(root, rel, rev) {
        Ok((mut src, size, meta)) => (describe(src.as_mut(), rel, size), meta),
        Err(e) if rev.is_some() => return Err(e),
        // Un file che c'è ma non si apre, per esempio bloccato, ha comunque tipo, dimensione e date.
        Err(e) => {
            let path = crate::files::resolve(root, rel).map_err(|e| crate::document::message(&e))?;
            let meta = fs::metadata(path).map_err(|_| e)?;
            (Info { kind: kind_of(&extension(rel)), size: meta.len(), ..Info::default() }, Some(meta))
        }
    };
    if let Some(m) = meta {
        (info.created, info.modified, info.readonly) = (millis(m.created()), millis(m.modified()), m.permissions().readonly());
    }
    Ok(info)
}

/// Dimensione e data di modifica: bastano ad accorgersi che un file binario è cambiato, senza leggerlo tutto. `None` se
/// il file non c'è più.
pub fn stamp(root: &Path, rel: &str) -> Result<Option<String>, String> {
    let path = crate::files::resolve(root, rel).map_err(|e| crate::document::message(&e))?;
    match fs::metadata(path) {
        Ok(m) => Ok(Some(format!("{}-{}", m.len(), millis(m.modified()).unwrap_or(0)))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(crate::document::message(&e)),
    }
}

/// Immagine da mostrare per il file `rel`, su disco o nella versione `rev`.
pub fn picture_of(root: &Path, rel: &str, rev: Option<&str>) -> Result<Option<Vec<u8>>, String> {
    let (mut src, size, _) = open(root, rel, rev)?;
    Ok(picture(src.as_mut(), rel, size))
}

#[cfg(test)]
#[path = "../info_tests.rs"]
mod tests;
