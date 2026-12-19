use super::{launch, projects::{self, ExeProject}, start, store, *};
use std::{collections::HashMap, path::PathBuf};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fantino-avvio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const EXE: &str = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>"#;

/// Definizione di «progetto .NET eseguibile» nell'introduzione della fase 3.
#[test]
fn recognizes_executable_projects() {
    let p = projects::parse("src/App/App.csproj", EXE).unwrap();
    assert_eq!((p.name.as_str(), p.frameworks.clone(), p.windows, p.classic), ("App", vec!["net10.0".to_string()], false, false));
    let win = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>WinExe</OutputType><TargetFrameworks>net10.0-windows;net48</TargetFrameworks><UseWindowsForms>true</UseWindowsForms></PropertyGroup></Project>"#;
    let w = projects::parse("W.csproj", win).unwrap();
    assert_eq!((w.frameworks.len(), w.windows), (2, true));
    assert!(projects::parse("Web.csproj", r#"<Project Sdk="Microsoft.NET.Sdk.Web"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>"#).is_some());
    assert!(projects::parse("Web.csproj", r#"<Project><Sdk Name="Microsoft.NET.Sdk.Web" /></Project>"#).is_some());
    // Librerie e progetti di test non si avviano.
    assert!(projects::parse("Lib.csproj", r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>"#).is_none());
    let test = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup><ItemGroup><PackageReference Include="Microsoft.NET.Test.Sdk" Version="17.0.0" /></ItemGroup></Project>"#;
    assert!(projects::parse("T.csproj", test).is_none());
    assert!(projects::parse("T.csproj", &EXE.replace("<OutputType>", "<IsTestProject>true</IsTestProject><OutputType>")).is_none());
    let classic = r#"<Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003"><PropertyGroup><OutputType>WinExe</OutputType><TargetFrameworkVersion>v4.8</TargetFrameworkVersion></PropertyGroup></Project>"#;
    assert!(projects::parse("C.csproj", classic).unwrap().classic);
}

/// REQ-363, REQ-364: cosa non parte su Linux.
#[test]
fn windows_only_apps_on_linux() {
    let p = |frameworks: &[&str], windows, classic| ExeProject { name: "A".into(), file: "A.csproj".into(), frameworks: frameworks.iter().map(|s| s.to_string()).collect(), windows, classic, x86: false };
    assert_eq!(projects::linux_block(&p(&["net10.0"], false, false), ""), None);
    assert_eq!(projects::linux_block(&p(&["net10.0-windows"], false, false), ""), Some("Questa app funziona solo su Windows"));
    assert_eq!(projects::linux_block(&p(&["net10.0"], true, false), ""), Some("Questa app funziona solo su Windows"));
    assert_eq!(projects::linux_block(&p(&["net10.0", "net48"], false, false), "net48"), Some("Le app .NET Framework si avviano solo su Windows"));
    assert_eq!(projects::linux_block(&p(&[], false, true), ""), Some("Le app .NET Framework si avviano solo su Windows"));
    assert!(projects::is_net_framework("net472") && !projects::is_net_framework("net10.0") && !projects::is_net_framework("netstandard2.0"));
}

/// REQ-342, REQ-344: solo i profili `Project`, con commenti e virgole finali come li accetta `dotnet run`.
#[test]
fn reads_launch_settings() {
    let text = r#"{
  // Profili di prova
  "profiles": {
    "http": { "commandName": "Project", "launchBrowser": true, "launchUrl": "swagger",
      "applicationUrl": "http://localhost:5100", "environmentVariables": { "ASPNETCORE_ENVIRONMENT": "Development", }, },
    /* IIS Express non compare */
    "IIS Express": { "commandName": "IISExpress" },
    "con argomenti": { "commandName": "Project", "commandLineArgs": "--porta 1 \"due parole\"", "workingDirectory": "dati", "note": "a // b" },
  },
}"#;
    let profiles = launch::parse(text).unwrap();
    assert_eq!(profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["con argomenti", "http"]);
    let http = &profiles[1];
    assert_eq!((http.browser, http.launch_url.as_str(), http.application_url.as_str()), (true, "swagger", "http://localhost:5100"));
    assert_eq!(http.env, [("ASPNETCORE_ENVIRONMENT".to_string(), "Development".to_string())]);
    assert_eq!((profiles[0].args.as_str(), profiles[0].workdir.as_str()), ("--porta 1 \"due parole\"", "dati"));
    assert_eq!(launch::parse("{ \"profiles\": { ").unwrap_err(), "riga 1, colonna 16: JSON non valido");
    assert!(launch::parse(r#"{ "profiles": [] }"#).is_err());
}

/// REQ-342 - REQ-344, REQ-345, REQ-350, REQ-322: configurazioni automatiche e mie, in ordine, con la scelta.
#[test]
fn builds_the_configurations() {
    let root = temp("configurazioni");
    write(&root, "Web/Web.csproj", &EXE.replace("Microsoft.NET.Sdk\"", "Microsoft.NET.Sdk.Web\""));
    write(&root, "Web/Properties/launchSettings.json", r#"{ "profiles": {
        "https": { "commandName": "Project", "applicationUrl": "https://localhost:7001;http://localhost:5001" },
        "fisso": { "commandName": "Project", "applicationUrl": "http://localhost:1", "environmentVariables": { "ASPNETCORE_URLS": "http://localhost:2" } } } }"#);
    write(&root, "console/Console.csproj", EXE);
    write(&root, "Rotto/Rotto.csproj", EXE);
    write(&root, "Rotto/Properties/launchSettings.json", "{ nonvalido");
    write(&root, "Lib/Lib.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
    let files: Vec<String> = ["Web/Web.csproj", "console/Console.csproj", "Rotto/Rotto.csproj", "Lib/Lib.csproj"].map(String::from).to_vec();
    let mine = |name: &str, project: &str| Config { name: name.into(), project: project.into(), ..Config::default() };
    let saved = store::Saved { mine: vec![mine("zeta", "console/Console.csproj"), mine("Alfa", "Vecchio/Vecchio.csproj")], ..store::Saved::default() };
    let c = load(&root, &files, &saved);
    let names = |l: &[Entry]| l.iter().map(|e| e.config.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&c.auto), ["Console", "Rotto", "Web: fisso", "Web: https"]);
    assert_eq!(names(&c.mine), ["Alfa", "zeta"]);
    assert_eq!(c.selected.as_deref(), Some("Console"));
    assert_eq!(c.projects.len(), 3);
    assert_eq!(c.warnings.len(), 1);
    assert!(c.warnings[0].starts_with("launchSettings.json di Rotto non è valido: riga 1"), "{}", c.warnings[0]);
    let https = &c.auto[3];
    assert_eq!(https.source.as_deref(), Some("Web/Properties/launchSettings.json"));
    assert_eq!(https.config.vars, [Var { name: "ASPNETCORE_URLS".into(), value: "https://localhost:7001;http://localhost:5001".into(), ask: false }]);
    assert_eq!(c.auto[2].config.vars.len(), 1, "ASPNETCORE_URLS già presente non si aggiunge");
    assert_eq!(c.auto[0].source.as_deref(), Some("console/Console.csproj"));
    assert_eq!(c.mine[0].blocked.as_deref(), Some("Il progetto Vecchio non è più nella soluzione"));
    assert_eq!(c.mine[1].blocked, None);
    let chosen = load(&root, &files, &store::Saved { selected: Some("zeta".into()), ..saved.clone() });
    assert_eq!(chosen.selected.as_deref(), Some("zeta"));
    let gone = load(&root, &files, &store::Saved { selected: Some("tolta".into()), ..saved });
    assert_eq!(gone.selected.as_deref(), Some("Console"));
    std::fs::remove_dir_all(&root).unwrap();
}

/// REQ-350: le mie configurazioni e la scelta restano nei dati di Fantino.
#[test]
fn saves_the_configurations() {
    let data = temp("dati");
    let project = PathBuf::from("/progetti/Officina.slnx");
    assert_eq!(store::read(&data, &project), store::Saved::default());
    let saved = store::Saved { selected: Some("Mia".into()), mine: vec![Config { name: "Mia".into(), vars: vec![Var { name: "CHIAVE".into(), value: String::new(), ask: true }], ..Config::default() }], ..store::Saved::default() };
    store::write(&data, &project, &saved).unwrap();
    let read = store::read(&data, &project);
    assert_eq!((read.selected, read.mine, read.project), (saved.selected, saved.mine, project.clone()));
    assert_ne!(store::file(&data, &project), store::file(&data, Path::new("/progetti/Altra.slnx")));
    std::fs::remove_dir_all(&data).unwrap();
}

/// REQ-349: argomenti come in una riga di comando; cartella di lavoro assoluta o relativa.
#[test]
fn splits_arguments_and_finds_the_folder() {
    assert_eq!(start::split_args(r#"--porta 80  "due parole" "" fine"x y"z"#), ["--porta", "80", "due parole", "", "finex yz"]);
    assert_eq!(start::split_args(r#"exec "C:\app\App.dll" "a \"b\"""#), ["exec", r"C:\app\App.dll", r#"a "b""#]);
    assert!(start::split_args("   ").is_empty());
    // Separano solo spazio e tabulazione: gli altri spazi Unicode e gli a capo restano nell'argomento.
    assert_eq!(start::split_args("a\u{a0}b\tc \u{2003}d e\nf"), ["a\u{a0}b", "c", "\u{2003}d", "e\nf"]);
    assert!(start::split_args(" \t ").is_empty());
    // Regole di Windows per le barre inverse prima delle virgolette.
    assert_eq!(start::split_args(r#""C:\cartella\" dopo"#), [r#"C:\cartella" dopo"#]);
    assert_eq!(start::split_args(r#""C:\cartella\\" dopo"#), [r"C:\cartella\", "dopo"]);
    assert_eq!(start::split_args(r#"a\\\"b c\\\\"d e" f"#), [r#"a\"b"#, r"c\\d e", "f"]);
    assert_eq!(start::split_args(r"\\server\share\ C:\a\\b"), [r"\\server\share\", r"C:\a\\b"]);
    assert_eq!(start::split_args(r#""a""b" "x"""#), [r#"a"b"#, r#"x""#]);
    let dir = Path::new("/p/App");
    assert_eq!(start::workdir(dir, ""), dir);
    assert_eq!(start::workdir(dir, "dati"), dir.join("dati"));
    let absolute = std::env::temp_dir();
    assert_eq!(start::workdir(dir, &absolute.to_string_lossy()), absolute);
}

/// REQ-353: il framework della configurazione, o il primo del progetto .NET, uguale per compilazione e avvio.
#[test]
fn chooses_the_framework_once() {
    let many = projects::parse("M.csproj", r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFrameworks>net10.0;net8.0</TargetFrameworks></PropertyGroup></Project>"#).unwrap();
    assert_eq!(start::framework("", Some(&many)), "net10.0");
    assert_eq!(start::framework("net8.0", Some(&many)), "net8.0");
    assert_eq!(start::framework("", projects::parse("A.csproj", EXE).as_ref()), "net10.0");
    assert_eq!(start::framework("", None), "");
}

/// REQ-351, REQ-352, REQ-356: valori chiesti, caselle vuote, cartella di WebView2.
#[test]
fn prepares_the_environment() {
    let config = Config {
        vars: vec![
            Var { name: "FISSA".into(), value: "1".into(), ask: false },
            Var { name: "CHIESTA".into(), value: String::new(), ask: true },
            Var { name: "VUOTA".into(), value: String::new(), ask: true },
        ],
        ..Config::default()
    };
    let values = HashMap::from([("CHIESTA".to_string(), "segreto".to_string()), ("VUOTA".to_string(), String::new())]);
    let env = start::environment(&config, &values, Some(Path::new("/dati/wv")));
    assert_eq!(env, [("FISSA".into(), "1".into()), ("CHIESTA".into(), "segreto".into()), ("WEBVIEW2_USER_DATA_FOLDER".into(), "/dati/wv".into())]);
    let own = Config { vars: vec![Var { name: "WEBVIEW2_USER_DATA_FOLDER".into(), value: "mia".into(), ask: false }], ..Config::default() };
    assert_eq!(start::environment(&own, &HashMap::new(), Some(Path::new("/x"))), [("WEBVIEW2_USER_DATA_FOLDER".into(), "mia".into())]);
    let data = Path::new("/dati");
    let a = start::webview_folder(data, Path::new("/p"), "App/App.csproj");
    assert_eq!(a, start::webview_folder(data, Path::new("/p"), "App/App.csproj"));
    assert!(a.starts_with(data.join("webview2")) && a.file_name().unwrap().to_string_lossy().starts_with("App-"));
    assert_ne!(a, start::webview_folder(data, Path::new("/q"), "App/App.csproj"));
}

/// REQ-355: indirizzo da aprire nel browser.
#[test]
fn chooses_the_browser_address() {
    assert_eq!(start::listening("      Now listening on: http://localhost:5100"), Some("http://localhost:5100"));
    assert_eq!(start::listening("info: Microsoft.Hosting.Lifetime[14]"), None);
    let urls = |value: &str, url: &str| Config { url: url.into(), vars: vec![Var { name: "ASPNETCORE_URLS".into(), value: value.into(), ask: false }], ..Config::default() };
    assert_eq!(start::browser_url(&urls("https://localhost:7001;http://localhost:5001", "swagger"), "http://localhost:5001"), "https://localhost:7001/swagger");
    assert_eq!(start::browser_url(&urls("", "https://esempio.it/a"), "http://localhost:1"), "https://esempio.it/a");
    assert_eq!(start::browser_url(&urls("", ""), "http://[::]:5000"), "http://localhost:5000");
    assert_eq!(start::browser_url(&urls("http://*:8080", "/stato"), "http://[::]:8080"), "http://localhost:8080/stato");
    assert_eq!(start::browser_url(&Config::default(), "http://0.0.0.0:80/"), "http://localhost:80/");
    // Un url relativo segue l'indirizzo del profilo anche se ASPNETCORE_URLS è diverso.
    let both = Config { base: "https://localhost:7001;http://localhost:5001".into(), ..urls("http://localhost:6000", "swagger") };
    assert_eq!(start::browser_url(&both, "http://localhost:6000"), "https://localhost:7001/swagger");
    let profiles = r#"{"profiles":{"web":{"commandName":"Project","launchBrowser":true,"launchUrl":"swagger","applicationUrl":"http://localhost:5100","environmentVariables":{"ASPNETCORE_URLS":"http://localhost:6100"}}}}"#;
    let dir = temp("base");
    write(&dir, "Web/Web.csproj", EXE);
    write(&dir, "Web/Properties/launchSettings.json", profiles);
    let web = projects::read(&dir, "Web/Web.csproj").unwrap();
    let (configs, _) = automatic(&dir, &web);
    let config = &configs[0].0;
    assert_eq!((config.base.as_str(), config.vars[0].value.as_str()), ("http://localhost:5100", "http://localhost:6100"));
    assert_eq!(start::browser_url(config, "http://localhost:6100"), "http://localhost:5100/swagger");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-353, REQ-362: proprietà di MSBuild e codici dell'host di .NET.
#[test]
fn reads_msbuild_properties() {
    let out = "\n{\n  \"Properties\": {\n    \"RunCommand\": \"C:\\\\app\\\\App.exe\",\n    \"RunArguments\": \"\",\n    \"TargetPath\": \"C:\\\\app\\\\App.dll\"\n  }\n}\n";
    let p = start::properties(out).unwrap();
    assert_eq!((p["RunCommand"].as_str(), p["RunArguments"].as_str()), (r"C:\app\App.exe", ""));
    assert!(start::properties("MSBUILD : error MSB1009").is_none());
    assert_eq!(start::host_failure(0x8000_8083_u32 as i32), cfg!(windows));
    assert!(!start::host_failure(1) && !start::host_failure(-1));
}
