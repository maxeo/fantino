//! A finestra ridotta a icona WebView2 libera la memoria che può ricreare.
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{WebviewWindow, WindowEvent};

pub fn release_when_minimized(window: &WebviewWindow) {
    let (w, low) = (window.clone(), AtomicBool::new(false));
    window.on_window_event(move |e| {
        if !matches!(e, WindowEvent::Resized(_) | WindowEvent::Focused(_)) {
            return;
        }
        let minimized = w.is_minimized().unwrap_or(false);
        if low.swap(minimized, Ordering::Relaxed) != minimized {
            set_low(&w, minimized);
        }
    });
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
}

#[cfg(not(windows))]
fn set_low(_: &WebviewWindow, _: bool) {}
