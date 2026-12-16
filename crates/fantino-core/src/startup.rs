//! Avvio da riga di comando e richieste di un secondo lancio (REQ-33 - REQ-39).
use crate::solution::is_solution;
use std::path::{Component, Path, PathBuf};

/// Intestazione dei messaggi tra due lanci: il resto è il percorso, o niente.
const MAGIC: &[u8] = b"FANTINO 1\n";
/// Lunghezza massima del percorso in byte: oltre, il messaggio si scarta.
pub const MAX_PATH_BYTES: usize = 65_536;
/// Lunghezza massima di un messaggio intero.
pub const MAX_MESSAGE: usize = MAGIC.len() + MAX_PATH_BYTES;

/// Percorso assoluto rispetto a `cwd`, senza `.` e `..`: `fantino .` mostra il nome vero della cartella (REQ-34).
pub fn absolute(cwd: &Path, path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in cwd.join(path).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Se il percorso si può aprire come progetto; altrimenti il messaggio della barra di stato (REQ-37, REQ-38).
pub fn check(path: &Path) -> Result<(), String> {
    match std::fs::metadata(path) {
        Err(_) => Err(format!("Il percorso {} non esiste", path.display())),
        Ok(m) if m.is_dir() || (m.is_file() && is_solution(path)) => Ok(()),
        Ok(_) => Err(format!("{} non è una soluzione né una cartella", path.display())),
    }
}

/// Nome del canale tra i lanci: uno per cartella dei dati e per utente (REQ-39).
pub fn instance_key(data: &Path, user: &str) -> String {
    let mut text = format!("{}\n{user}", data.display());
    if cfg!(windows) {
        text = text.to_lowercase();
    }
    // FNV-1a: stabile tra versioni diverse di Fantino.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Messaggio del secondo lancio: il percorso già assoluto, o niente per portare solo in primo piano.
pub fn encode(path: Option<&Path>) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    if let Some(p) = path {
        out.extend(to_bytes(p));
    }
    out
}

/// Legge un messaggio ricevuto, che non è affidabile: `None` se va scartato.
pub fn decode(bytes: &[u8]) -> Option<Option<PathBuf>> {
    let rest = bytes.strip_prefix(MAGIC)?;
    if rest.is_empty() {
        return Some(None);
    }
    if rest.len() > MAX_PATH_BYTES {
        return None;
    }
    let path = from_bytes(rest)?;
    let plain = path.components().all(|c| !matches!(c, Component::CurDir | Component::ParentDir));
    let nul = path.as_os_str().as_encoded_bytes().contains(&0);
    (path.is_absolute() && plain && !nul).then_some(Some(path))
}

#[cfg(windows)]
fn to_bytes(p: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect()
}

#[cfg(windows)]
fn from_bytes(b: &[u8]) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let (pairs, rest) = b.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let wide: Vec<u16> = pairs.iter().map(|&c| u16::from_le_bytes(c)).collect();
    Some(std::ffi::OsString::from_wide(&wide).into())
}

#[cfg(unix)]
fn to_bytes(p: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    p.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
fn from_bytes(b: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Some(std::ffi::OsStr::from_bytes(b).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(if cfg!(windows) { r"C:\lavoro" } else { "/lavoro" })
    }

    /// REQ-34: un percorso relativo vale rispetto alla cartella da cui si lancia, con il nome vero.
    #[test]
    fn rende_assoluti_i_percorsi_relativi() {
        let cwd = root().join("Officina");
        assert_eq!(absolute(&cwd, Path::new(".")), cwd);
        assert_eq!(absolute(&cwd, Path::new(".")).file_name().unwrap(), "Officina");
        assert_eq!(absolute(&cwd, Path::new("..")), root());
        assert_eq!(absolute(&cwd, Path::new("src/../App.sln")), cwd.join("App.sln"));
        let other = root().join("Altro");
        assert_eq!(absolute(&cwd, &other), other);
        // Oltre la radice non si sale.
        let top = absolute(&cwd, Path::new("../../../.."));
        assert!(top.is_absolute() && top.parent().is_none());
    }

    /// REQ-37, REQ-38: percorso che non esiste e file che non è una soluzione.
    #[test]
    fn controlla_il_percorso_indicato() {
        let dir = std::env::temp_dir().join(format!("fantino-avvio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("App.sln"), "").unwrap();
        std::fs::write(dir.join("note.txt"), "").unwrap();
        assert!(check(&dir).is_ok());
        assert!(check(&dir.join("App.sln")).is_ok());
        let missing = dir.join("manca");
        assert_eq!(check(&missing), Err(format!("Il percorso {} non esiste", missing.display())));
        let note = dir.join("note.txt");
        assert_eq!(check(&note), Err(format!("{} non è una soluzione né una cartella", note.display())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// REQ-39: il messaggio porta il percorso intatto; ciò che non torna si scarta.
    #[test]
    fn messaggio_tra_due_lanci() {
        let p = root().join("Città").join("Negozio.slnx");
        assert_eq!(decode(&encode(Some(&p))), Some(Some(p.clone())));
        assert_eq!(decode(&encode(None)), Some(None));
        assert_eq!(decode(b"altro\n"), None);
        // Solo percorsi assoluti, senza `..`, senza caratteri nulli e non troppo lunghi.
        assert_eq!(decode(&encode(Some(Path::new("relativo")))), None);
        assert_eq!(decode(&encode(Some(&root().join("..").join("x")))), None);
        let mut nul = encode(Some(&root()));
        nul.extend(to_bytes(Path::new("a\0b")));
        assert_eq!(decode(&nul), None);
        let long = root().join("x".repeat(MAX_PATH_BYTES));
        assert_eq!(decode(&encode(Some(&long))), None);
    }

    #[cfg(windows)]
    #[test]
    fn conserva_unc_e_percorsi_lunghi() {
        let unc = Path::new(r"\\server\documenti\Città nuova\");
        let dir = absolute(&root(), unc);
        assert_eq!(dir, unc);
        let long = dir.join("cartella\\".repeat(500)).join("App.sln");
        assert_eq!(decode(&encode(Some(&long))), Some(Some(long)));
    }

    /// REQ-39: un Fantino per cartella dei dati e per utente.
    #[test]
    fn un_canale_per_cartella_dei_dati() {
        let a = instance_key(&root().join("dati"), "anna");
        assert_eq!(a, instance_key(&root().join("dati"), "anna"));
        assert_ne!(a, instance_key(&root().join("prove"), "anna"));
        assert_ne!(a, instance_key(&root().join("dati"), "bruno"));
        assert_eq!(a.len(), 16);
    }
}
