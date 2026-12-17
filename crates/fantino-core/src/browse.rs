//! Finestra «Apri»: posti dell'utente, dischi, contenuto delle cartelle (REQ-16) e repository Git vicini (REQ-17).
use crate::{document::message, files::skipped, repo, solution};
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    hash::Hash,
    io,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

/// Cartella da cui parte l'albero: un posto dell'utente o un disco.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    pub disk: bool,
    /// Byte liberi e totali di un disco, se si riescono a leggere.
    pub space: Option<(u64, u64)>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Item {
    pub name: String,
    pub dir: bool,
    pub hidden: bool,
    /// Il nome vero non è Unicode: quello mostrato può essere di un altro file, quindi non si apre.
    pub odd: bool,
}

/// Cartella scritta dall'utente; `name` è l'elemento da scegliere, se il percorso è di un file.
#[derive(Debug, PartialEq, Serialize)]
pub struct Target {
    pub dir: PathBuf,
    pub name: Option<String>,
}

/// Repository Git attorno a una cartella (REQ-17).
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Around {
    /// Radice della repository che contiene la cartella, se non è la cartella stessa.
    pub above: Option<PathBuf>,
    /// Repository nelle sottocartelle, se la cartella non è in nessuna.
    pub below: Vec<PathBuf>,
}

/// Livelli di sottocartelle in cui si cercano repository, e quanto può durare la ricerca.
const LEVELS: usize = 3;
pub const LIMIT: Duration = Duration::from_millis(500);

/// Risposte di `work` arrivate in tempo: un disco di rete che non risponde non ferma gli altri.
fn timed<K: Clone + Eq + Hash + Send + 'static, T: Send + 'static>(keys: &[K], work: fn(&K) -> T) -> HashMap<K, T> {
    let (tx, rx) = mpsc::channel();
    for k in keys.iter().cloned() {
        let tx = tx.clone();
        thread::spawn(move || {
            let v = work(&k);
            let _ = tx.send((k, v));
        });
    }
    drop(tx);
    let end = Instant::now() + LIMIT;
    std::iter::from_fn(|| rx.recv_timeout(end.saturating_duration_since(Instant::now())).ok()).collect()
}

/// Posti dell'utente che esistono, nell'ordine dato e senza ripetizioni: su Linux una cartella che manca vale la personale.
/// Uno in rete che non risponde compare lo stesso.
pub fn places(list: impl IntoIterator<Item = (String, Option<PathBuf>)>) -> Vec<Place> {
    let list: Vec<_> = list.into_iter().filter_map(|(name, path)| Some((name, path?))).collect();
    let there = timed(&list.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(), |p| p.is_dir());
    let mut out: Vec<Place> = vec![];
    for (name, path) in list {
        if there.get(&path) != Some(&false) && !out.iter().any(|p| p.path == path) {
            out.push(Place { name, path, disk: false, space: None });
        }
    }
    out
}

/// Contenuto di una cartella, senza un ordine; l'errore è il motivo da mostrare al suo posto.
pub fn list(dir: &Path) -> Result<Vec<Item>, String> {
    let read = std::fs::read_dir(dir).map_err(|e| reason(&e))?;
    Ok(read.flatten().map(|e| {
        let file_name = e.file_name();
        let odd = file_name.to_str().is_none();
        let name = file_name.to_string_lossy().into_owned();
        let kind = e.file_type().ok();
        // Solo per i collegamenti serve un'altra lettura: su 10.000 elementi conta.
        let dir = kind.is_some_and(|k| k.is_dir() || (!k.is_file() && e.path().is_dir()));
        Item { hidden: hidden(&e, &name), name, dir, odd }
    }).collect())
}

#[cfg(windows)]
fn hidden(e: &std::fs::DirEntry, _: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    /// FILE_ATTRIBUTE_HIDDEN.
    const HIDDEN: u32 = 2;
    e.metadata().is_ok_and(|m| m.file_attributes() & HIDDEN != 0)
}

#[cfg(not(windows))]
fn hidden(_: &std::fs::DirEntry, name: &str) -> bool {
    name.starts_with('.')
}

fn reason(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => "Accesso negato".into(),
        io::ErrorKind::NotFound => "La cartella non esiste più".into(),
        _ => {
            let text = message(e);
            let mut c = text.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        }
    }
}

/// Quali cartelle di `dir`, tra quelle indicate, contengono una soluzione.
pub fn with_solution(dir: &Path, names: Vec<String>) -> Vec<String> {
    names.into_iter().filter(|n| solution::find(&dir.join(n)).is_some()).collect()
}

/// Percorso scritto o incollato, anche fra virgolette come lo copia Windows.
pub fn target(text: &str) -> Result<Target, String> {
    // Su Linux spazi e virgolette possono far parte del nome: il percorso che esiste vale com'è.
    let exists = |t: &str| cfg!(unix) && Path::new(t).is_absolute() && Path::new(t).exists();
    let trimmed = text.trim();
    let text = if exists(text) { text } else if exists(trimmed) { trimmed } else {
        trimmed.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(trimmed)
    };
    // «C:» da solo vale rispetto alla cartella corrente: qui si intende il disco.
    let path = if text.len() == 2 && text.ends_with(':') { PathBuf::from(format!("{text}\\")) } else { PathBuf::from(text) };
    if !path.is_absolute() {
        return Err("Scrivi un percorso completo".into());
    }
    // Su Linux `..` dopo un collegamento risale dalla cartella vera.
    let up = cfg!(unix) && path.components().any(|c| c == Component::ParentDir);
    let real = if up { path.canonicalize().ok() } else { None };
    let path = real.unwrap_or_else(|| crate::startup::absolute(Path::new(""), &path));
    match std::fs::metadata(&path) {
        Ok(m) if m.is_dir() => Ok(Target { dir: path, name: None }),
        Ok(_) => Ok(Target {
            dir: path.parent().unwrap_or(&path).to_path_buf(),
            name: path.file_name().map(|n| n.to_string_lossy().into_owned()),
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(format!("{} non esiste", path.display())),
        Err(e) => Err(reason(&e)),
    }
}

/// Repository che contiene la cartella o, se non c'è, quelle nelle sue sottocartelle entro `limit`.
pub fn around(dir: &Path, limit: Duration) -> Around {
    let found = Arc::new(Mutex::new(Around::default()));
    let (tx, rx) = mpsc::channel::<()>();
    let (shared, dir, end) = (found.clone(), dir.to_path_buf(), Instant::now() + limit);
    // Anche una sola cartella in rete può non rispondere: scaduto il tempo vale quello che si è trovato.
    thread::spawn(move || {
        look_around(&dir, end, &shared);
        drop(tx);
    });
    let _ = rx.recv_timeout(limit);
    let mut a = std::mem::take(&mut *found.lock().unwrap());
    a.below.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
    a
}

fn look_around(dir: &Path, end: Instant, found: &Mutex<Around>) {
    let valid = |p: &repo::Place| p.git_dir.join("HEAD").is_file();
    if let Some(p) = repo::locate(dir).filter(valid) {
        found.lock().unwrap().above = (p.top != dir).then_some(p.top);
        return;
    }
    let mut queue = VecDeque::from([(dir.to_path_buf(), 0)]);
    while let Some((at, level)) = queue.pop_front() {
        if Instant::now() >= end {
            return;
        }
        let Ok(read) = std::fs::read_dir(&at) else { continue };
        for e in read.flatten() {
            if Instant::now() >= end {
                return;
            }
            // I collegamenti non si seguono: potrebbero girare in tondo.
            if !e.file_type().is_ok_and(|t| t.is_dir()) || skipped(&e.file_name()) {
                continue;
            }
            let path = e.path();
            // Una cartella .git qualsiasi non basta.
            if path.join(".git").exists() && repo::locate(&path).is_some_and(|p| p.top == path && valid(&p)) {
                found.lock().unwrap().below.push(path);
            } else if level + 1 < LEVELS {
                queue.push_back((path, level + 1));
            }
        }
    }
}

/// Dischi con nome, lettera e spazio libero. Un disco di rete che non risponde compare lo stesso, senza spazio.
#[cfg(windows)]
pub fn disks() -> Vec<Place> {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
    // SAFETY: senza argomenti.
    let mask = unsafe { GetLogicalDrives() };
    let letters: Vec<char> = ('A'..='Z').enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, c)| c).collect();
    let mut found = timed(&letters, |c| volume(*c));
    letters.into_iter().map(|c| {
        let (label, space) = found.remove(&c).unwrap_or_else(|| ("Disco".into(), None));
        Place { name: format!("{label} ({c}:)"), path: PathBuf::from(format!("{c}:\\")), disk: true, space }
    }).collect()
}

/// Nome del disco, o il suo tipo se non ne ha uno, e spazio libero e totale.
#[cfg(windows)]
fn volume(letter: char) -> (String, Option<(u64, u64)>) {
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW},
        System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode},
    };
    let root: Vec<u16> = format!("{letter}:\\\0").encode_utf16().collect();
    let mut label = [0u16; 261];
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: `root` finisce con zero, `label` è lungo quanto dichiarato e gli altri puntatori sono validi o nulli.
    let (named, sized, kind) = unsafe {
        // Un lettore vuoto non deve far comparire una finestra di Windows.
        SetThreadErrorMode(SEM_FAILCRITICALERRORS, null_mut());
        (
            GetVolumeInformationW(root.as_ptr(), label.as_mut_ptr(), label.len() as u32, null_mut(), null_mut(), null_mut(), null_mut(), 0) != 0,
            GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, null_mut()) != 0,
            GetDriveTypeW(root.as_ptr()),
        )
    };
    let end = label.iter().position(|&c| c == 0).unwrap_or(0);
    let name = if named && end > 0 { String::from_utf16_lossy(&label[..end]) } else {
        match kind { 2 => "Disco rimovibile", 4 => "Disco di rete", 5 => "Unità CD", _ => "Disco locale" }.into()
    };
    (name, sized.then_some((free, total)))
}

/// La radice e i dischi montati.
#[cfg(unix)]
pub fn disks() -> Vec<Place> {
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let paths: Vec<_> = std::iter::once(PathBuf::from("/")).chain(mounted(&mounts)).collect();
    let spaces = timed(&paths, |p| space(p));
    paths.into_iter().map(|path| {
        let name = if path == Path::new("/") { "/".into() } else {
            path.file_name().unwrap_or_default().to_string_lossy().into_owned()
        };
        Place { name, space: spaces.get(&path).copied().flatten(), path, disk: true }
    }).collect()
}

/// Dischi che l'utente riconosce in `/proc/self/mounts`: niente file system del sistema, pacchetti snap e partizioni di avvio.
#[cfg(any(unix, test))]
fn mounted(mounts: &str) -> Vec<PathBuf> {
    const REMOTE: [&str; 6] = ["nfs", "nfs4", "cifs", "smb3", "fuse.sshfs", "9p"];
    const USER: [&str; 3] = ["/media/", "/run/media/", "/mnt/"];
    const SYSTEM: [&str; 7] = ["/boot", "/snap", "/var", "/etc", "/usr", "/run", "/init"];
    let mut out = vec![];
    for line in mounts.lines() {
        let mut f = line.split(' ');
        let (Some(device), Some(at), Some(kind)) = (f.next(), f.next(), f.next()) else { continue };
        let at = unescape(at);
        let user = USER.iter().any(|u| at.starts_with(u));
        let real = (device.starts_with("/dev/") && !device.starts_with("/dev/loop")) || REMOTE.contains(&kind) || kind == "fuseblk";
        if at == "/" || !real || (!user && SYSTEM.iter().any(|s| at.starts_with(s))) {
            continue;
        }
        let path = PathBuf::from(at);
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// Spazi e altri caratteri nei percorsi sono scritti in ottale, per esempio `\040`.
#[cfg(any(unix, test))]
fn unescape(text: &str) -> String {
    let mut out = vec![];
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let code = (b[i] == b'\\').then(|| text.get(i + 1..i + 4)).flatten().and_then(|o| u8::from_str_radix(o, 8).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 4 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(unix)]
fn space(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: il percorso finisce con zero e la struttura si legge solo se la chiamata riesce.
    let s = unsafe {
        if libc::statvfs(c.as_ptr(), s.as_mut_ptr()) != 0 {
            return None;
        }
        s.assume_init()
    };
    let block = s.f_frsize as u64;
    Some((s.f_bavail as u64 * block, s.f_blocks as u64 * block))
}

#[cfg(test)]
#[path = "browse_tests.rs"]
mod tests;
