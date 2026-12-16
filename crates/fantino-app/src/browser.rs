//! Apertura di un sito nel browser predefinito del sistema, senza passare da una shell.
use fantino_core::preview::check_url;

/// Apre solo `http`, `https` e `mailto` (REQ-126); qualsiasi altro indirizzo viene rifiutato.
pub fn open(url: &str) -> Result<(), String> {
    check_url(url)?;
    system_open(url)
}

#[cfg(windows)]
fn system_open(url: &str) -> Result<(), String> {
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
        if r > 32 { Ok(()) } else { Err(format!("il browser non si è aperto (codice {r})")) }
    })
    .join()
    .map_err(|_| "il browser non si è aperto".to_string())?
}

#[cfg(not(windows))]
fn system_open(url: &str) -> Result<(), String> {
    let mut child = std::process::Command::new("xdg-open").arg(url).spawn().map_err(|e| format!("il browser non si è aperto: {}", fantino_core::document::message(&e)))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}
