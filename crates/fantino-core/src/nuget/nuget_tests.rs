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
    let ctx = Context { exe: PathBuf::new(), root: dir.clone(), dir: dir.clone(), targets: vec![], sdk: (10, 0, 300), files: vec!["App/App.csproj".into(), "Classico/Classico.csproj".into()] };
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

/// REQ-449: un restore che ha lasciato errori nei risultati va rifatto, anche se i risultati sono più recenti dei file.
#[test]
fn restore_is_needed_after_errors() {
    let dir = folder("errori");
    write(&dir, "App/App.csproj", "<Project />");
    let ctx = Context { exe: PathBuf::new(), root: dir.clone(), dir: dir.clone(), targets: vec![], sdk: (10, 0, 300), files: vec!["App/App.csproj".into()] };
    let now = SystemTime::now();
    write(&dir, "App/obj/project.assets.json", r#"{ "version": 3, "logs": [ { "code": "NU1301", "level": "Error", "message": "manca" } ] }"#);
    touch(&dir.join("App/App.csproj"), now - Duration::from_secs(60));
    touch(&dir.join("App/obj/project.assets.json"), now - Duration::from_secs(30));
    assert!(ops::stale(&ctx));
    write(&dir, "App/obj/project.assets.json", r#"{ "version": 3, "logs": [ { "code": "NU1603", "level": "Warning" } ] }"#);
    touch(&dir.join("App/obj/project.assets.json"), now - Duration::from_secs(30));
    assert!(!ops::stale(&ctx));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-460: una cartella di un feed che non esiste resta fuori dal restore: si passano solo gli altri feed attivi.
#[test]
fn missing_folders_are_left_out() {
    let feed = |name: &str, source: &str, enabled, folder: Option<&str>| feeds::Feed { name: name.into(), source: source.into(), enabled, config: None, line: 0, folder: folder.map(PathBuf::from) };
    let all = [feed("web", "https://example.org/v3/index.json", true, None), feed("assente", "../non-esiste", true, Some("/prova/non-esiste")), feed("spento", "https://spento.example.org/", false, None)];
    let args: Vec<String> = ops::only(&all, &["assente".into()]).iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(args, ["--source", "https://example.org/v3/index.json"]);
    assert!(ops::only(&all, &[]).is_empty());
    assert!(ops::only(&all, &["web".into(), "assente".into()]).is_empty());
}

/// REQ-441: con il .NET SDK 10.0.1xx un progetto con un framework di piattaforma e riferimenti con condizioni su
/// `TargetFramework` non si elenca: il caso si riconosce dalla versione e dal progetto, non dal testo.
#[test]
fn recognizes_projects_the_sdk_cannot_list() {
    let dir = folder("piattaforma");
    write(&dir, "App/App.csproj", r#"<Project><PropertyGroup><TargetFrameworks>net10.0;net10.0-browser</TargetFrameworks></PropertyGroup><ItemGroup Condition="'$(TargetFramework)' == 'net10.0-browser'"><PackageReference Include="Gamma" Version="1.2.0" /></ItemGroup></Project>"#);
    write(&dir, "Lib/Lib.csproj", r#"<Project><PropertyGroup><TargetFrameworks>net10.0;net9.0</TargetFrameworks></PropertyGroup><ItemGroup Condition="'$(TargetFramework)' == 'net9.0'"><PackageReference Include="Gamma" Version="1.2.0" /></ItemGroup></Project>"#);
    write(&dir, "Uno/Uno.csproj", r#"<Project><PropertyGroup><TargetFrameworks>net10.0;net10.0-browser</TargetFrameworks></PropertyGroup><ItemGroup><PackageReference Include="Gamma" Version="1.2.0" /></ItemGroup></Project>"#);
    let ctx = |sdk| Context { exe: PathBuf::new(), root: dir.clone(), dir: dir.clone(), targets: vec![], sdk, files: vec![] };
    assert!(ops::sdk_cannot_list(&ctx((10, 0, 115)), "App/App.csproj"));
    assert!(!ops::sdk_cannot_list(&ctx((10, 0, 300)), "App/App.csproj"));
    assert!(!ops::sdk_cannot_list(&ctx((10, 0, 115)), "Lib/Lib.csproj"));
    assert!(!ops::sdk_cannot_list(&ctx((10, 0, 115)), "Uno/Uno.csproj"));
    std::fs::remove_dir_all(&dir).unwrap();
}
