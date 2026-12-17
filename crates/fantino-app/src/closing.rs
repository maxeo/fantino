//! Richieste di chiusura arrivate alla finestra di servizio di Tao, che per Windows è la principale quando Fantino è ridotto
//! a icona: distruggendola Fantino resterebbe aperto e non si potrebbe più chiudere. Si girano alla finestra vera (REQ-31).
use std::ffi::c_void;
use tauri::WebviewWindow;

type Handle = *mut c_void;

const WM_CLOSE: u32 = 0x10;
const SERVICE_CLASS: &str = "Tao Thread Event Target";

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumThreadWindows(thread: u32, each: unsafe extern "system" fn(Handle, isize) -> i32, data: isize) -> i32;
    fn GetClassNameW(window: Handle, name: *mut u16, length: i32) -> i32;
    fn PostMessageW(window: Handle, message: u32, w: usize, l: isize) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThreadId() -> u32;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(window: Handle, procedure: Procedure, id: usize, data: usize) -> i32;
    fn DefSubclassProc(window: Handle, message: u32, w: usize, l: isize) -> isize;
}

type Procedure = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;

/// Da chiamare sul thread dell'interfaccia, a cui appartiene la finestra di servizio.
pub fn forward_requests(window: &WebviewWindow) {
    if let Ok(w) = window.hwnd() {
        // SAFETY: `watch` ha la firma richiesta e riceve come dato la finestra vera.
        unsafe { EnumThreadWindows(GetCurrentThreadId(), watch, w.0 as isize) };
    }
}

unsafe extern "system" fn watch(window: Handle, main: isize) -> i32 {
    let mut name = [0u16; 64];
    // SAFETY: `name` è lungo quanto dichiarato; `forward` resta valida per tutta la vita del programma.
    unsafe {
        let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
        if String::from_utf16_lossy(&name[..length]) == SERVICE_CLASS {
            SetWindowSubclass(window, forward, 1, main as usize);
        }
    }
    1
}

unsafe extern "system" fn forward(window: Handle, message: u32, w: usize, l: isize, _: usize, main: usize) -> isize {
    // SAFETY: gli altri messaggi proseguono invariati; un handle non più valido fa solo fallire l'invio.
    unsafe {
        if message == WM_CLOSE {
            PostMessageW(main as Handle, WM_CLOSE, 0, 0);
            return 0;
        }
        DefSubclassProc(window, message, w, l)
    }
}
