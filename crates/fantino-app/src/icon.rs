//! Icona della finestra secondo la barra del sistema: se è scura, la parte bassa della F è chiara.
//! L'icona dell'eseguibile ha sempre la parte bassa chiara (REQ-184).
use tauri::{Manager, WebviewWindow, WindowEvent, image::Image, include_image};
use std::sync::atomic::{AtomicU8, Ordering};

const ON_DARK: Image<'_> = include_image!("icons/icon-scuro.png");

/// Icona su barra chiara: su Windows quella con la parte bassa scura, aggiunta da build.rs, alla misura che Tauri sceglie per
/// l'icona predefinita; altrove l'icona predefinita, icons/icon.png.
#[cfg(windows)]
fn light(window: &WebviewWindow) -> Option<Image<'_>> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
    }
    const ICON_WIDTH: i32 = 11;
    const ICON_HEIGHT: i32 = 12;
    // SAFETY: nessun argomento da tenere vivo; 0 vuol dire errore.
    let size = |index| match unsafe { GetSystemMetrics(index) } {
        n if n > 0 => n as u32,
        _ => 32,
    };
    Image::from_icon_resource(32513, size(ICON_WIDTH), size(ICON_HEIGHT)).ok().or_else(|| window.app_handle().default_window_icon().cloned())
}

#[cfg(not(windows))]
fn light(window: &WebviewWindow) -> Option<Image<'_>> {
    window.app_handle().default_window_icon().cloned()
}

pub fn follow_theme(window: &WebviewWindow) {
    // 2: ancora nessuna scelta, perché la finestra nasce con l'icona dell'eseguibile.
    let (w, shown_dark) = (window.clone(), AtomicU8::new(2));
    let update = move || {
        let dark = dark_bar();
        if shown_dark.swap(dark.into(), Ordering::SeqCst) != u8::from(dark) {
            let icon = if dark { Some(ON_DARK) } else { light(&w) };
            if let Some(icon) = icon {
                let _ = w.set_icon(icon);
                set_big(&w);
            }
        }
    };
    update();
    // Il tema si cambia da un'altra finestra: tornando a Fantino si ricontrolla.
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::Focused(_)) {
            update();
        }
    });
}

/// Tauri imposta solo l'icona piccola: la barra e Alt+Tab usano quella grande.
#[cfg(windows)]
fn set_big(window: &WebviewWindow) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageW(window: *mut c_void, message: u32, kind: usize, icon: isize) -> isize;
    }
    const GET_ICON: u32 = 0x7F;
    const SET_ICON: u32 = 0x80;
    const SMALL: usize = 0;
    const BIG: usize = 1;
    if let Ok(w) = window.hwnd() {
        // SAFETY: la finestra esiste; l'icona piccola è di Tauri e resta valida finché non la si cambia, e allora si ripassa da qui.
        unsafe { SendMessageW(w.0, SET_ICON, BIG, SendMessageW(w.0, GET_ICON, SMALL, 0)) };
    }
}

#[cfg(not(windows))]
fn set_big(_: &WebviewWindow) {}

/// Tema della barra delle applicazioni, distinto da quello dei programmi.
#[cfg(windows)]
fn dark_bar() -> bool {
    use std::{ffi::c_void, ptr::null_mut};
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: *mut c_void, path: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u32, size: *mut u32) -> i32;
    }
    const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const DWORD_ONLY: u32 = 0x10;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("SystemUsesLightTheme");
    let (mut light, mut size) = (1u32, 4u32);
    // SAFETY: stringhe terminate da zero e spazio per un solo valore da 4 byte, vive per tutta la chiamata.
    let result = unsafe { RegGetValueW(CURRENT_USER as *mut c_void, path.as_ptr(), name.as_ptr(), DWORD_ONLY, null_mut(), &mut light, &mut size) };
    result == 0 && light == 0
}

/// Su Linux non c'è un modo comune per saperlo: la barra di Ubuntu e quella di XFCE sono scure.
#[cfg(not(windows))]
fn dark_bar() -> bool {
    true
}
