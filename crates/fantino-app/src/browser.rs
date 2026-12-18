//! Apertura di un sito nel browser predefinito del sistema, o di un file con il suo programma, senza passare da una shell.
use fantino_core::preview::check_url;

/// Apre solo `http`, `https` e `mailto` (REQ-126); qualsiasi altro indirizzo viene rifiutato.
pub fn open(url: &str) -> Result<(), String> {
    check_url(url)?;
    system_open(url, "il browser non si è aperto", false)
}

/// Apre un file con il programma predefinito per il suo tipo (REQ-189).
pub fn open_file(path: &std::path::Path) -> Result<(), String> {
    system_open(&path.to_string_lossy(), "il file non si è aperto", true)
}

#[cfg(windows)]
fn system_open(url: &str, fail: &'static str, _wait: bool) -> Result<(), String> {
    use std::ffi::c_void;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: *mut c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, model: u32) -> i32;
        fn CoUninitialize();
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (op, file) = (wide("open"), wide(url));
    // In un thread a parte con COM inizializzato, come chiede ShellExecute.
    std::thread::spawn(move || {
        // COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE
        let com = unsafe { CoInitializeEx(std::ptr::null(), 0x2 | 0x4) };
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
        if com >= 0 {
            unsafe { CoUninitialize() };
        }
        if r > 32 { Ok(()) } else { Err(format!("{fail} (codice {r})")) }
    })
    .join()
    .map_err(|_| fail.to_string())?
}

#[cfg(not(windows))]
fn system_open(url: &str, fail: &str, wait: bool) -> Result<(), String> {
    let mut child = std::process::Command::new("xdg-open").arg(url).spawn().map_err(|e| format!("{fail}: {}", fantino_core::document::message(&e)))?;
    // Per un file xdg-open esce subito dopo averlo passato al suo programma: se esce con un errore, nessuno lo ha aperto.
    // Per un sito può restare aperto quanto il browser, quindi non si aspetta.
    if !wait {
        std::thread::spawn(move || child.wait());
        return Ok(());
    }
    match child.wait() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{fail}: nessun programma associato (codice {})", s.code().unwrap_or(-1))),
        Err(e) => Err(format!("{fail}: {}", fantino_core::document::message(&e))),
    }
}
