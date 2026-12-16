//! Anteprima Markdown: immagini lette solo dentro il progetto e indirizzi che si possono aprire nel browser.
mod dimensions;
use crate::files::resolve;
use serde::Serialize;
use std::{fs, io::Read, path::{Path, PathBuf}};

/// Le immagini più grandi non si mostrano.
pub const IMAGE_LIMIT: u64 = 10 * 1024 * 1024;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum ImageError {
    /// Il file non esiste.
    Missing,
    /// Il file c'è ma non si mostra, con il motivo.
    Refused(String),
}

/// Tipo dell'immagine dai primi byte; `None` se non è un'immagine riconosciuta.
pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    let starts = |p: &[u8]| bytes.starts_with(p);
    if starts(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if starts(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        Some("image/gif")
    } else if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if starts(b"BM") {
        Some("image/bmp")
    } else if starts(b"\0\0\x01\0") {
        Some("image/x-icon")
    } else {
        // SVG: testo che contiene l'elemento svg. Mostrato come immagine non esegue nulla e non carica nulla.
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).trim_start_matches('\u{feff}').trim_start().to_string();
        (head.starts_with('<') && head.contains("<svg")).then_some("image/svg+xml")
    }
}

/// Controllo comune ai collegamenti e alle immagini. Su Windows non seguire punti
/// di analisi: anche la sola risoluzione potrebbe contattare una risorsa di rete.
pub fn project_file(root: &Path, rel: &str) -> Result<PathBuf, ImageError> {
    let outside = || ImageError::Refused("percorso fuori dal progetto".into());
    let io = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => ImageError::Missing,
        _ => ImageError::Refused(crate::document::message(&e)),
    };
    let path = resolve(root, rel).map_err(|_| outside())?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if rel.contains(':') { return Err(outside()); }
        let mut part = root.to_path_buf();
        for c in Path::new(rel).components() {
            part.push(c);
            if fs::symlink_metadata(&part).map_err(io)?.file_attributes() & 0x400 != 0 {
                return Err(outside());
            }
        }
    }
    let base = fs::canonicalize(root).map_err(io)?;
    let real = fs::canonicalize(path).map_err(io)?;
    if !real.starts_with(base) { return Err(outside()); }
    if !real.is_file() { return Err(ImageError::Missing); }
    Ok(real)
}

/// Legge un'immagine del progetto, al massimo 10 MB.
pub fn read_image(root: &Path, rel: &str) -> Result<Vec<u8>, ImageError> {
    let refused = |m: &str| ImageError::Refused(m.to_string());
    let real = project_file(root, rel)?;
    let meta = fs::metadata(&real).map_err(|e| ImageError::Refused(crate::document::message(&e)))?;
    if meta.len() > IMAGE_LIMIT {
        return Err(refused("immagine più grande di 10 MB"));
    }
    let mut bytes = vec![];
    fs::File::open(&real)
        .and_then(|f| f.take(IMAGE_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| ImageError::Refused(crate::document::message(&e)))?;
    if bytes.len() as u64 > IMAGE_LIMIT {
        return Err(refused("immagine più grande di 10 MB"));
    }
    if image_type(&bytes).is_none() {
        return Err(refused("il file non è un'immagine"));
    }
    if !dimensions::allowed(&bytes) {
        return Err(refused("dimensioni eccessive o non valide"));
    }
    Ok(bytes)
}

/// Solo siti (`http`, `https`) e posta (`mailto`), senza spazi né caratteri che un programma potrebbe leggere
/// come altro: l'indirizzo va al sistema così com'è.
pub fn check_url(url: &str) -> Result<(), String> {
    let refuse = || Err(format!("indirizzo non apribile: {url}"));
    if url.is_empty() || url.len() > 4096 || !url.bytes().all(|b| b.is_ascii_graphic() && !b"\"<>\\^`{|}".contains(&b)) {
        return refuse();
    }
    let lower = url.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        r
    } else if let Some(r) = lower.strip_prefix("mailto:") {
        r
    } else {
        return refuse();
    };
    // Dopo lo schema serve un sito o un destinatario.
    if rest.is_empty() || rest.starts_with('/') {
        return refuse();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, remove_dir_all, write};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";

    /// REQ-123: immagini del progetto sì, fuori dal progetto no, file non immagine no.
    #[test]
    fn legge_solo_le_immagini_del_progetto() {
        let base = std::env::temp_dir().join(format!("fantino-immagini-{}", std::process::id()));
        let _ = remove_dir_all(&base);
        let root = base.join("Progetto");
        create_dir_all(root.join("doc/img")).unwrap();
        write(root.join("doc/img/logo.png"), PNG).unwrap();
        write(root.join("doc/img/finta.png"), "non sono un'immagine").unwrap();
        write(root.join("doc/img/disegno.svg"), "\u{feff}<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
        assert!(project_file(&root, "doc/img/finta.png").is_ok());
        assert!(project_file(&root, "../segreto.png").is_err());
        assert!(project_file(&root, "doc").is_err());
        let mut huge = PNG.to_vec();
        huge[16..24].fill(255);
        write(root.join("enorme.png"), huge).unwrap();
        assert!(matches!(read_image(&root, "enorme.png"), Err(ImageError::Refused(_))));
        write(base.join("segreto.png"), PNG).unwrap();
        write(root.join("grande.png"), [PNG, &vec![0; IMAGE_LIMIT as usize]].concat()).unwrap();

        assert_eq!(read_image(&root, "doc/img/logo.png").unwrap(), PNG);
        assert!(read_image(&root, "doc/img/disegno.svg").is_ok());
        assert_eq!(read_image(&root, "doc/img/manca.png"), Err(ImageError::Missing));
        assert_eq!(read_image(&root, "doc/img"), Err(ImageError::Missing));
        assert_eq!(read_image(&root, "doc/img/finta.png"), Err(ImageError::Refused("il file non è un'immagine".into())));
        assert!(matches!(read_image(&root, "../segreto.png"), Err(ImageError::Refused(_))));
        assert!(matches!(read_image(&root, "doc/../../segreto.png"), Err(ImageError::Refused(_))));
        assert!(matches!(read_image(&root, "grande.png"), Err(ImageError::Refused(_))));
        // Un collegamento simbolico che porta fuori dal progetto non si segue (dove il sistema permette di crearlo).
        #[cfg(unix)]
        let link = std::os::unix::fs::symlink(base.join("segreto.png"), root.join("via.png"));
        #[cfg(windows)]
        let link = std::os::windows::fs::symlink_file(base.join("segreto.png"), root.join("via.png"));
        if link.is_ok() {
            assert_eq!(read_image(&root, "via.png"), Err(ImageError::Refused("percorso fuori dal progetto".into())));
        }
        let _ = remove_dir_all(&base);
    }

    #[test]
    fn riconosce_i_tipi_di_immagine() {
        assert_eq!(image_type(PNG), Some("image/png"));
        assert_eq!(image_type(b"\xff\xd8\xff\xe0"), Some("image/jpeg"));
        assert_eq!(image_type(b"GIF89a"), Some("image/gif"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8"), Some("image/webp"));
        assert_eq!(image_type(b"<html><script>"), None);
        assert_eq!(image_type(b"MZ\x90\0"), None);
    }

    /// REQ-126: si aprono nel browser solo siti e posta.
    #[test]
    fn accetta_solo_siti_e_posta() {
        for ok in ["https://example.com", "http://example.com/a?b=1#c", "HTTPS://Example.com/x%20y", "mailto:qualcuno@example.com"] {
            assert!(check_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "javascript:alert(1)", "file:///C:/Windows/win.ini", "data:text/html,x", "C:\\Windows\\notepad.exe", "ftp://example.com",
            "https://", "https:///etc/passwd", "https://example.com/a b", "https://example.com/\"&calc", "https://example.com/\n", "mailto:",
            "-https://example.com", "vbscript:x", "ms-settings:", "\\\\server\\share", "https://example.com/<x>", "",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }
}
