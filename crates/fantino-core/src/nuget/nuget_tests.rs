use super::*;
use std::time::{Duration, SystemTime};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fantino-nuget-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// REQ-431: le funzioni NuGet chiedono il .NET SDK 8.0.200 o successivo.
#[test]
fn compares_sdk_versions() {
    assert!(numbers("8.0.200") >= MIN_SDK);
    assert!(numbers("10.0.100-preview.1.25120.13") >= MIN_SDK);
    assert!(numbers("8.0.101") < MIN_SDK);
    assert!(numbers("7.0.410") < MIN_SDK);
}

/// REQ-445: i progetti .NET della soluzione, o della cartella senza soluzione, in ordine alfabetico.
#[test]
fn lists_dotnet_projects() {
    let dir = folder("progetti");
    write(&dir, "App.slnx", r#"<Solution><Project Path="src/Zeta/Zeta.csproj" /><Project Path="src/alfa/Alfa.fsproj" /><Project Path="db/Db.sqlproj" /><Project Path="manca/Manca.csproj" /></Solution>"#);
    write(&dir, "src/Zeta/Zeta.csproj", "<Project />");
    write(&dir, "src/alfa/Alfa.fsproj", "<Project />");
    write(&dir, "db/Db.sqlproj", "<Project />");
    write(&dir, "altro/Fuori.csproj", "<Project />");
    assert_eq!(projects(&dir, &dir.join("App.slnx")), ["src/alfa/Alfa.fsproj", "src/Zeta/Zeta.csproj"]);
    assert_eq!(projects(&dir, &dir), ["altro/Fuori.csproj", "src/alfa/Alfa.fsproj", "src/Zeta/Zeta.csproj"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn touch(path: &Path, at: SystemTime) {
    std::fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
}

/// REQ-449: il restore serve se i suoi risultati mancano o sono più vecchi dei file di progetto.
#[test]
fn restore_is_needed_when_results_are_old() {
    let dir = folder("vecchio");
    write(&dir, "App/App.csproj", "<Project />");
    write(&dir, "Classico/Classico.csproj", "<Project />");
    write(&dir, "Classico/packages.config", "<packages />");
    let ctx = Context { exe: PathBuf::new(), root: dir.clone(), dir: dir.clone(), targets: vec![], files: vec!["App/App.csproj".into(), "Classico/Classico.csproj".into()] };
    assert!(ops::stale(&ctx));
    let now = SystemTime::now();
    write(&dir, "App/obj/project.assets.json", "{}");
    touch(&dir.join("App/App.csproj"), now - Duration::from_secs(60));
    touch(&dir.join("App/obj/project.assets.json"), now - Duration::from_secs(30));
    assert!(!ops::stale(&ctx));
    write(&dir, "Directory.Packages.props", "<Project />");
    touch(&dir.join("Directory.Packages.props"), now);
    assert!(ops::stale(&ctx));
    std::fs::remove_dir_all(&dir).unwrap();
}
