//! Finché la pagina non arriva, WebView2 copre la finestra con un riquadro quasi nero (#121212) che non segue il colore
//! di sfondo; con il PC carico resta per secondi. La WebView si tiene nascosta fino al caricamento della pagina: intanto
//! la finestra mostra il colore del tema.
use tauri::{WebviewWindow, webview::PageLoadEvent};

/// Da chiamare subito dopo aver creato la finestra, sul thread dell'interfaccia.
pub fn hide_until_loaded(window: &WebviewWindow) {
    set_visible(window, false);
}

/// Per `on_page_load`: a pagina caricata la WebView torna visibile, anche se il caricamento è fallito.
pub fn on_page_load(window: WebviewWindow, event: PageLoadEvent) {
    if event == PageLoadEvent::Finished {
        set_visible(&window, true);
    }
}

#[cfg(windows)]
fn set_visible(window: &WebviewWindow, visible: bool) {
    let _ = window.with_webview(move |w| {
        // SAFETY: chiamata COM sul thread dell'interfaccia, dove with_webview esegue la funzione.
        let _ = unsafe { w.controller().SetIsVisible(visible) };
    });
}

#[cfg(not(windows))]
fn set_visible(_: &WebviewWindow, _: bool) {}
