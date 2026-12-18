//! A finestra ridotta a icona WebView2 libera la memoria che può ricreare. Al ritorno la pagina si ridisegna.
//! Solo a icona: con il livello basso WebView2 butta anche l'immagine della pagina, e una finestra visibile ma senza
//! fuoco (su un altro schermo, o dietro una finestra più piccola) resterebbe nera.
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use tauri::{WebviewWindow, WindowEvent};

pub fn release_when_unused(window: &WebviewWindow) {
    let (w, low) = (window.clone(), Arc::new(AtomicBool::new(false)));
    update(&w, &low);
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::Resized(_) | WindowEvent::Focused(_)) {
            update(&w, &low);
        }
    });
}

fn update(window: &WebviewWindow, low: &AtomicBool) {
    let minimized = window.is_minimized().unwrap_or(false);
    if low.swap(minimized, Ordering::SeqCst) != minimized {
        set_low(window, minimized);
    }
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
