//! Cestino del sistema: un file o una cartella ci finisce intero o resta dov'era. Se il sistema lo eliminerebbe per
//! sempre, per esempio in una cartella di rete, non succede niente e si risponde `Unavailable` (REQ-285).
use std::path::Path;

#[derive(Debug, PartialEq)]
pub enum TrashError {
    Unavailable,
    Failed(String),
}

#[cfg(windows)]
pub fn trash(path: &Path) -> Result<(), TrashError> {
    // La shell vuole un thread con il proprio modello COM.
    let path = path.to_path_buf();
    std::thread::spawn(move || shell::trash(&path)).join().unwrap_or_else(|_| Err(TrashError::Failed("errore del sistema".into())))
}

#[cfg(windows)]
mod shell {
    use super::TrashError;
    use std::{cell::Cell, path::Path, rc::Rc};
    use windows::{
        Win32::{
            Foundation::{E_ABORT, E_ACCESSDENIED},
            System::Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
            UI::Shell::*,
        },
        core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement},
    };

    /// Cosa è successo all'elemento, detto dalla shell mentre lavora.
    #[derive(Default)]
    struct Outcome {
        nuked: Cell<bool>,
        code: Cell<Option<HRESULT>>,
    }

    #[implement(IFileOperationProgressSink)]
    struct Sink(Rc<Outcome>);

    impl IFileOperationProgressSink_Impl for Sink_Impl {
        fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
            // Senza questo segno l'elemento verrebbe eliminato per sempre: ci si ferma prima.
            if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
                self.0.nuked.set(true);
                return Err(E_ABORT.into());
            }
            Ok(())
        }
        fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, code: HRESULT, _: Ref<IShellItem>) -> Result<()> {
            self.0.code.set(Some(code));
            Ok(())
        }
        fn StartOperations(&self) -> Result<()> { Ok(()) }
        fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
        fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
        fn ResetTimer(&self) -> Result<()> { Ok(()) }
        fn PauseTimer(&self) -> Result<()> { Ok(()) }
        fn ResumeTimer(&self) -> Result<()> { Ok(()) }
    }

    pub fn trash(path: &Path) -> std::result::Result<(), TrashError> {
        // SAFETY: il thread è nuovo e solo suo; ogni inizializzazione riuscita di COM ha la sua chiusura.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(|e| reason(e.code()))?;
            let outcome = Rc::new(Outcome::default());
            let done = run(path, outcome.clone());
            CoUninitialize();
            if outcome.nuked.get() {
                return Err(TrashError::Unavailable);
            }
            match outcome.code.get() {
                Some(c) if c.is_err() => return Err(reason(c)),
                _ => done.map_err(|e| reason(e.code()))?,
            }
        }
        // La shell può rispondere «fatto» anche dopo aver saltato l'elemento.
        if std::fs::symlink_metadata(path).is_ok() { Err(TrashError::Failed("il file è rimasto al suo posto".into())) } else { Ok(()) }
    }

    unsafe fn run(path: &Path, outcome: Rc<Outcome>) -> Result<()> {
        unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(FOF_NO_UI | FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
            // I nomi della shell hanno solo barre rovesciate.
            let name = HSTRING::from(path.to_string_lossy().replace('/', "\\"));
            let item: IShellItem = SHCreateItemFromParsingName(&name, None)?;
            let sink: IFileOperationProgressSink = Sink(outcome).into();
            op.DeleteItem(&item, &sink)?;
            op.PerformOperations()
        }
    }

    fn reason(code: HRESULT) -> TrashError {
        TrashError::Failed(match code {
            COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => "file bloccato da un altro programma".into(),
            COPYENGINE_E_ACCESS_DENIED_SRC | COPYENGINE_E_ACCESS_DENIED_DEST | COPYENGINE_E_ACCESSDENIED_READONLY | E_ACCESSDENIED => "permessi mancanti".into(),
            // I codici di Win32 hanno già un testo in italiano.
            c if (c.0 as u32) >> 16 == 0x8007 => crate::document::message(&std::io::Error::from_raw_os_error(c.0 & 0xffff)),
            c => format!("errore del sistema {:#x}", c.0),
        })
    }
}

/// Regole di freedesktop.org: il Cestino della cartella personale, o quello del disco su cui sta l'elemento.
#[cfg(unix)]
pub fn trash(path: &Path) -> Result<(), TrashError> {
    use std::{env::var_os, os::unix::fs::MetadataExt, path::PathBuf};
    let failed = |e: std::io::Error| TrashError::Failed(crate::document::message(&e));
    let parent = path.parent().and_then(|p| p.canonicalize().ok()).ok_or(TrashError::Unavailable)?;
    let full = parent.join(path.file_name().ok_or(TrashError::Unavailable)?);
    let device = std::fs::symlink_metadata(&full).map_err(failed)?.dev();
    let data = var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(var_os("HOME")?).join(".local/share")));
    if let Some(home) = data.map(|d| d.join("Trash")) {
        if private(&home).is_ok() && std::fs::metadata(&home).is_ok_and(|m| m.dev() == device) {
            return freedesktop::put(&home, &full, &full).map_err(failed);
        }
    }
    // Altro disco: `.Trash-<utente>` nella sua prima cartella, con il percorso relativo a quella.
    let top = parent.ancestors().take_while(|a| std::fs::metadata(a).is_ok_and(|m| m.dev() == device)).last().ok_or(TrashError::Unavailable)?;
    // Il proprietario della cartella personale dà l'identificativo dell'utente senza altre librerie.
    let uid = var_os("HOME").and_then(|h| std::fs::metadata(h).ok()).map(|m| m.uid()).ok_or(TrashError::Unavailable)?;
    let dir = top.join(format!(".Trash-{uid}"));
    private(&dir).map_err(|_| TrashError::Unavailable)?;
    freedesktop::put(&dir, &full, full.strip_prefix(top).unwrap_or(&full)).map_err(failed)
}

#[cfg(all(unix, test))]
pub(crate) fn put_in(dir: &Path, full: &Path) -> std::io::Result<()> {
    freedesktop::put(dir, full, full)
}

/// Cartella leggibile solo dall'utente; un collegamento simbolico al suo posto non vale.
#[cfg(unix)]
fn private(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    if std::fs::symlink_metadata(dir)?.is_dir() { Ok(()) } else { Err(std::io::ErrorKind::NotADirectory.into()) }
}

#[cfg(unix)]
mod freedesktop {
    use std::{fs, io::{self, Write}, os::unix::ffi::OsStrExt, path::Path, time::{SystemTime, UNIX_EPOCH}};

    /// Mette `full` nel Cestino `dir`; `shown` è il percorso scritto per ripristinarlo.
    pub fn put(dir: &Path, full: &Path, shown: &Path) -> io::Result<()> {
        let (files, info) = (dir.join("files"), dir.join("info"));
        super::private(&files)?;
        super::private(&info)?;
        let name = full.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        for n in 1.. {
            let free = if n == 1 { name.clone() } else { format!("{name}.{n}") };
            let note = info.join(format!("{free}.trashinfo"));
            // La nota creata in esclusiva riserva il nome anche contro altri programmi.
            let mut f = match fs::OpenOptions::new().write(true).create_new(true).open(&note) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                f => f?,
            };
            let to = files.join(&free);
            if fs::symlink_metadata(&to).is_ok() {
                let _ = fs::remove_file(&note);
                continue;
            }
            let done = f.write_all(format!("[Trash Info]\nPath={}\nDeletionDate={}\n", encode(shown), date(secs)).as_bytes())
                .and_then(|()| fs::rename(full, &to));
            if done.is_err() {
                let _ = fs::remove_file(&note);
            }
            return done;
        }
        unreachable!()
    }

    fn encode(p: &Path) -> String {
        p.as_os_str().as_bytes().iter().map(|b| match b {
            b'/' | b'-' | b'_' | b'.' | b'~' => (*b as char).to_string(),
            b if b.is_ascii_alphanumeric() => (*b as char).to_string(),
            b => format!("%{b:02X}"),
        }).collect()
    }

    /// Data UTC nel formato `2026-12-17T05:30:00`.
    pub fn date(secs: u64) -> String {
        let (days, s) = (secs / 86400, secs % 86400);
        // Giorni dal primo marzo dell'anno 0, così il giorno in più cade alla fine dell'anno.
        let z = days + 719_468;
        let era = z / 146_097;
        let doe = z % 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
        let y = yoe + era * 400 + u64::from(m <= 2);
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }

    #[cfg(test)]
    #[test]
    fn scrive_data_e_percorso() {
        assert_eq!(date(0), "1970-01-01T00:00:00");
        assert_eq!(date(951_782_399), "2000-02-28T23:59:59");
        assert_eq!(date(951_782_400), "2000-02-29T00:00:00");
        assert_eq!(encode(Path::new("/a b/è.cs")), "/a%20b/%C3%A8.cs");
    }
}
