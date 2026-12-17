// REQ-184: l'eseguibile mostra icon.ico, con la parte bassa chiara; la finestra aperta sceglie secondo la barra, e quella
// con la parte bassa scura è aggiunta come seconda risorsa che icon.rs carica come Tauri carica la prima. Il numero più alto lascia icon.ico
// come icona del file.
const WINDOW_ICON: u16 = 32513;

fn main() {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("finestra.ico");
    println!("cargo:rerun-if-changed=icons/finestra.ico");
    let rc = format!("{WINDOW_ICON} ICON \"{}\"", icon.display().to_string().replace('\\', "\\\\"));
    let windows = tauri_build::WindowsAttributes::new().append_rc_content(rc);
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)) {
        println!("{e:#}");
        std::process::exit(1);
    }
}
