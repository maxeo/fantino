//! A finestra ridotta a icona, o in secondo piano da un po', WebView2 libera la memoria che può ricreare. Al ritorno la
//! pagina si ridisegna.
use std::{
    sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}},
    time::Duration,
};
use tauri::{WebviewWindow, WindowEvent};

/// Tempo in secondo piano dopo cui si libera la memoria.
const UNUSED: Duration = Duration::from_secs(120);

#[derive(Default)]
struct State {
    low: AtomicBool,
    /// Cambia a ogni evento: un'attesa iniziata prima non vale più.
    turn: AtomicU32,
}

pub fn release_when_unused(window: &WebviewWindow) {
    let (w, state) = (window.clone(), Arc::new(State::default()));
    update(&w, &state);
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::Resized(_) | WindowEvent::Focused(_)) {
            update(&w, &state);
        }
    });
}

fn update(window: &WebviewWindow, state: &Arc<State>) {
    let turn = state.turn.fetch_add(1, Ordering::SeqCst) + 1;
    let minimized = window.is_minimized().unwrap_or(false);
    set(window, state, minimized);
    if !cfg!(windows) || minimized {
        return;
    }
    let (window, state) = (window.clone(), state.clone());
    std::thread::spawn(move || {
        std::thread::sleep(UNUSED);
        // Si guarda adesso e non all'evento, che arriva anche quando la tastiera passa dalla finestra all'editor.
        if state.turn.load(Ordering::SeqCst) == turn && !in_foreground(&window) {
            set(&window, &state, true);
        }
    });
}

fn set(window: &WebviewWindow, state: &State, low: bool) {
    if state.low.swap(low, Ordering::SeqCst) != low {
        set_low(window, low);
    }
}

/// `is_focused` di Tauri è falso quando la tastiera è nella pagina: si chiede al sistema.
#[cfg(windows)]
fn in_foreground(window: &WebviewWindow) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
    }
    // SAFETY: nessun parametro; il risultato si confronta soltanto.
    window.hwnd().is_ok_and(|w| w.0 == unsafe { GetForegroundWindow() })
}

#[cfg(not(windows))]
fn in_foreground(_: &WebviewWindow) -> bool {
    true
}

#[cfg(windows)]
fn set_low(window: &WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW as LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL as NORMAL, ICoreWebView2_19,
    };
    use windows_core::Interface;
    let _ = window.with_webview(move |w| {
        // SAFETY: chiamate COM sul thread dell'interfaccia, dove with_webview esegue la funzione.
        let _ = unsafe {
            w.controller()
                .CoreWebView2()
                .and_then(|c| c.cast::<ICoreWebView2_19>())
                .and_then(|c| c.SetMemoryUsageTargetLevel(if low { LOW } else { NORMAL }))
        };
    });
    if !low {
        crate::unlock::redraw(window);
    }
}

#[cfg(not(windows))]
fn set_low(_: &WebviewWindow, _: bool) {}
