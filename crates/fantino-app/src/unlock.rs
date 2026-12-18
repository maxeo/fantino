//! Tornando dallo schermo bloccato, o dalla memoria ridotta, la pagina può restare nera finché non si ridimensiona la
//! finestra: la si nasconde e la si mostra di nuovo, che la ridisegna allo stesso modo.
use std::{ffi::c_void, sync::OnceLock};
use tauri::WebviewWindow;

type Handle = *mut c_void;

const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const WTS_SESSION_UNLOCK: usize = 0x8;
const NOTIFY_FOR_THIS_SESSION: u32 = 0;

static WINDOW: OnceLock<WebviewWindow> = OnceLock::new();

#[link(name = "wtsapi32")]
unsafe extern "system" {
    fn WTSRegisterSessionNotification(window: Handle, flags: u32) -> i32;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(window: Handle, procedure: Procedure, id: usize, data: usize) -> i32;
    fn DefSubclassProc(window: Handle, message: u32, w: usize, l: isize) -> isize;
}

type Procedure = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;

/// Da chiamare sul thread dell'interfaccia, a cui appartiene la finestra.
pub fn redraw_on_unlock(window: &WebviewWindow) {
    if let (Ok(w), Ok(())) = (window.hwnd(), WINDOW.set(window.clone())) {
        // SAFETY: la finestra è viva; `watch` resta valida per tutta la vita del programma.
        unsafe {
            WTSRegisterSessionNotification(w.0, NOTIFY_FOR_THIS_SESSION);
            SetWindowSubclass(w.0, watch, 2, 0);
        }
    }
}

unsafe extern "system" fn watch(window: Handle, message: u32, w: usize, l: isize, _: usize, _: usize) -> isize {
    if message == WM_WTSSESSION_CHANGE && w == WTS_SESSION_UNLOCK {
        if let Some(main) = WINDOW.get() {
            redraw(main);
        }
    }
    // SAFETY: il messaggio prosegue invariato.
    unsafe { DefSubclassProc(window, message, w, l) }
}

pub fn redraw(window: &WebviewWindow) {
    let _ = window.with_webview(|w| {
        let c = w.controller();
        // SAFETY: chiamate COM sul thread dell'interfaccia, dove with_webview esegue la funzione.
        let _ = unsafe { c.SetIsVisible(false).and_then(|_| c.SetIsVisible(true)) };
    });
}
