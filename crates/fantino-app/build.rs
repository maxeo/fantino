// REQ-184: l'eseguibile mostra icon.ico, con la parte bassa chiara; la finestra aperta sceglie secondo la barra, e quella
// con la parte bassa scura è aggiunta come seconda risorsa che icon.rs carica come Tauri carica la prima. Il numero più alto lascia icon.ico
// come icona del file.
const WINDOW_ICON: u16 = 32513;

fn main() {
    stamp();
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("icons").join("finestra.ico");
    println!("cargo:rerun-if-changed=icons/finestra.ico");
    let rc = format!("{WINDOW_ICON} ICON \"{}\"", icon.display().to_string().replace('\\', "\\\\"));
    let windows = tauri_build::WindowsAttributes::new().append_rc_content(rc);
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)) {
        println!("{e:#}");
        std::process::exit(1);
    }
}

/// Commit da cui si compila e se c'erano modifiche non committate, per «Informazioni su Fantino» (REQ-690). La CI passa
/// anche il nome della versione e se la pubblica.
fn stamp() {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).output().ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let commit = std::env::var("FANTINO_COMMIT").ok().filter(|c| !c.is_empty()).or_else(|| git(&["rev-parse", "HEAD"])).unwrap_or_default();
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    println!("cargo:rustc-env=FANTINO_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=FANTINO_BUILD_DIRTY={dirty}");
    for var in ["FANTINO_COMMIT", "FANTINO_VERSION", "FANTINO_PUBLISHED"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    // Si ricalcola a ogni commit e a ogni modifica dei sorgenti.
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
        println!("cargo:rerun-if-changed={dir}/index");
        if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed={dir}/{head}");
        }
    }
    for path in ["src", "../fantino-core/src", "../../ui"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
