use super::*;

const BASE: &str = r#"{
  "version": 1,
  "parameters": "--include-transitive",
  "projects": [
    {
      "path": "C:/Prove/app/App.csproj",
      "frameworks": [
        {
          "framework": "net10.0",
          "topLevelPackages": [
            { "id": "Alfa", "requestedVersion": "1.0.0", "resolvedVersion": "1.0.0" },
            { "id": "Beta", "requestedVersion": "1.*", "resolvedVersion": "1.0.0" },
            { "id": "NETStandard.Library", "requestedVersion": "[2.0.3, )", "resolvedVersion": "2.0.3", "autoReferenced": "true" }
          ],
          "transitivePackages": [ { "id": "Gamma", "resolvedVersion": "1.0.0" } ]
        }
      ]
    }
  ]
}"#;

fn root() -> &'static Path {
    Path::new(if cfg!(windows) { "C:\\Prove" } else { "C:/Prove" })
}

/// REQ-448, REQ-453: versioni risolte e transitivi; i riferimenti impliciti dell'SDK restano fuori.
#[test]
fn reads_resolved_and_transitive_packages() {
    let l = parse(BASE, root()).unwrap();
    assert_eq!(l.projects[0].file, "app/App.csproj");
    let f = &l.projects[0].frameworks[0];
    assert_eq!(f.name, "net10.0");
    assert_eq!(f.top.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["Alfa", "Beta"]);
    assert_eq!((f.top[1].requested.as_deref(), f.top[1].resolved.as_deref()), (Some("1.*"), Some("1.0.0")));
    assert_eq!(f.transitive[0].id, "Gamma");
}

/// REQ-450 - REQ-452: i tre comandi si aggiungono all'elenco di base.
#[test]
fn merges_outdated_vulnerable_and_deprecated() {
    let mut l = parse(BASE, root()).unwrap();
    let outdated = r#"{"version":1,"projects":[{"path":"C:/Prove/app/App.csproj","frameworks":[{"framework":"net10.0","topLevelPackages":[
        {"id":"alfa","requestedVersion":"1.0.0","resolvedVersion":"1.0.0","latestVersion":"1.1.0"},
        {"id":"Beta","requestedVersion":"1.*","resolvedVersion":"1.0.0","latestVersion":"Non trovato nelle origini"}]}]}]}"#;
    let vulnerable = r#"{"version":1,"projects":[{"path":"C:/Prove/app/App.csproj","frameworks":[{"framework":"net10.0","transitivePackages":[
        {"id":"Gamma","resolvedVersion":"1.0.0","vulnerabilities":[{"severity":"Moderate","advisoryurl":"https://example.org/a"}]}]}]}]}"#;
    let deprecated = r#"{"version":1,"projects":[{"path":"C:/Prove/app/App.csproj","frameworks":[{"framework":"net10.0","topLevelPackages":[
        {"id":"Alfa","resolvedVersion":"1.0.0","deprecationReasons":["Legacy"],"alternativePackage":{"id":"Gamma","versionRange":">= 0.0.0"}}]}]}]}"#;
    merge(&mut l, parse(outdated, root()).unwrap(), Kind::Outdated);
    merge(&mut l, parse(vulnerable, root()).unwrap(), Kind::Vulnerable);
    merge(&mut l, parse(deprecated, root()).unwrap(), Kind::Deprecated);
    let f = &l.projects[0].frameworks[0];
    assert_eq!(f.top[0].latest.as_deref(), Some("1.1.0"));
    // Un testo al posto della versione non è una versione nuova.
    assert_eq!(f.top[1].latest, None);
    assert_eq!(f.transitive[0].vulnerabilities, [Vulnerability { severity: "Moderate".into(), url: "https://example.org/a".into(), id: identity("https://example.org/a") }]);
    assert_eq!(f.top[0].deprecation, Some(Deprecation { reasons: vec!["Legacy".into()], alternative: Some("Gamma".into()) }));
    assert_eq!(f.top[1].deprecation, None);
}

/// REQ-441: un problema di livello `error` è il motivo; un testo che non è JSON resta com'è.
#[test]
fn errors_come_from_problems_or_plain_text() {
    let failed = r#"{ "version": 1, "problems": [ { "text": "Ripristino non riuscito.", "level": "error" } ] }"#;
    assert_eq!(parse(failed, root()), Err("Ripristino non riuscito.".into()));
    assert_eq!(parse("error: Non è possibile caricare l'indice\n", root()), Err("error: Non è possibile caricare l'indice".into()));
    let warning = r#"{ "version": 1, "problems": [ { "text": "avviso", "level": "warning" } ], "projects": [] }"#;
    assert_eq!(parse(warning, root()), Ok(Listing::default()));
    // Un progetto con packages.config dà un errore solo suo: gli altri restano.
    let classic = r#"{ "version": 1, "problems": [ { "project": "C:/Prove/Classico/Classico.csproj", "text": "usa packages.config", "level": "error" } ],
        "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [] } ] }"#;
    assert_eq!(parse(classic, root()).map(|l| l.projects.len()), Ok(1));
}

/// REQ-441: l'errore di un solo progetto resta nell'elenco, con il file relativo, e si unisce agli altri comandi.
#[test]
fn keeps_errors_of_single_projects() {
    let text = r#"{ "version": 1, "problems": [ { "project": "C:/Prove/lib/Lib.csproj", "text": "Restore mancante", "level": "error" }, { "project": "C:/Prove/app/App.csproj", "text": "avviso", "level": "warning" } ],
        "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [] } ] }"#;
    let l = parse(text, root()).unwrap();
    assert_eq!(l.problems, [ProjectProblem { file: "lib/Lib.csproj".into(), text: "Restore mancante".into() }]);
    let mut base = Listing { projects: l.projects.clone(), problems: vec![] };
    merge(&mut base, l.clone(), Kind::Outdated);
    merge(&mut base, l, Kind::Vulnerable);
    assert_eq!(base.problems.len(), 1);
}

/// REQ-447: senza «Pre-release» una pre-release proposta da `--outdated` non conta.
#[test]
fn drops_prerelease_updates() {
    let outdated = r#"{ "version": 1, "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [ { "framework": "net10.0", "topLevelPackages": [
        { "id": "Alfa", "requestedVersion": "1.0.0-beta", "resolvedVersion": "1.0.0-beta", "latestVersion": "2.0.0-beta.1" },
        { "id": "Beta", "requestedVersion": "1.*", "resolvedVersion": "1.0.0", "latestVersion": "1.1.0" } ] } ] } ] }"#;
    let mut l = parse(outdated, root()).unwrap();
    let top = &l.projects[0].frameworks[0].top;
    assert_eq!((top[0].latest.as_deref(), top[1].latest.as_deref()), (Some("2.0.0-beta.1"), Some("1.1.0")));
    stable_only(&mut l);
    let top = &l.projects[0].frameworks[0].top;
    assert_eq!((top[0].latest.as_deref(), top[1].latest.as_deref()), (None, Some("1.1.0")));
}

/// REQ-447: confronto delle versioni come NuGet; un `-` nei metadati di build non fa una pre-release.
#[test]
fn compares_versions() {
    use std::cmp::Ordering::*;
    assert_eq!(compare("1.5.0", "1.0.0-beta"), Greater);
    assert_eq!(compare("1.0", "1.0.0.0"), Equal);
    assert_eq!(compare("1.0.0-beta.2", "1.0.0-beta.10"), Less);
    assert_eq!(compare("1.0.0-alpha", "1.0.0-alpha.1"), Less);
    assert_eq!(compare("1.0.0-rc2", "1.0.0-rc10"), Greater);
    assert_eq!(compare("1.0.0-1", "1.0.0-alpha"), Less);
    assert_eq!(compare("1.0.0+build-1", "1.0.0"), Equal);
    assert_eq!(compare("2.0.0-rc", "1.9.9"), Greater);
    assert!(!is_prerelease("1.0.0+build-1") && is_prerelease("1.0.0-rc+meta"));
}

/// REQ-447: senza «Pre-release», con installata 1.0-beta e proposta 2.0-beta, la pre-release non è un aggiornamento ma
/// resta nota; una stabile con metadati che contengono `-` resta un aggiornamento; una versione più vecchia no.
#[test]
fn keeps_prerelease_only_updates() {
    let outdated = r#"{ "version": 1, "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [ { "framework": "net10.0", "topLevelPackages": [
        { "id": "Alfa", "requestedVersion": "1.0-beta", "resolvedVersion": "1.0.0-beta", "latestVersion": "2.0.0-beta" },
        { "id": "Beta", "requestedVersion": "1.0.0", "resolvedVersion": "1.0.0", "latestVersion": "1.1.0+build-7" },
        { "id": "Gamma", "requestedVersion": "2.0.0", "resolvedVersion": "2.0.0", "latestVersion": "1.9.0" } ] } ] } ] }"#;
    let mut l = parse(outdated, root()).unwrap();
    stable_only(&mut l);
    let top = &l.projects[0].frameworks[0].top;
    assert_eq!((top[0].latest.as_deref(), top[0].prerelease_only.as_deref()), (None, Some("2.0.0-beta")));
    assert_eq!((top[1].latest.as_deref(), top[1].prerelease_only.as_deref()), (Some("1.1.0+build-7"), None));
    assert_eq!(top[2].latest, None);
}

/// REQ-441: se non riesce nessun progetto restano gli errori di tutti; l'indirizzo dell'avviso perde i segreti.
#[test]
fn keeps_all_project_errors() {
    let text = r#"{ "version": 1, "problems": [ { "project": "C:/Prove/app/App.csproj", "text": "primo", "level": "error" }, { "project": "C:/Prove/lib/Lib.csproj", "text": "secondo", "level": "error" } ], "projects": [] }"#;
    let l = parse(text, root()).unwrap();
    assert_eq!(l.problems.iter().map(|p| (p.file.as_str(), p.text.as_str())).collect::<Vec<_>>(), [("app/App.csproj", "primo"), ("lib/Lib.csproj", "secondo")]);
    let vulnerable = r#"{ "version": 1, "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [ { "framework": "net10.0", "topLevelPackages": [
        { "id": "Alfa", "resolvedVersion": "1.0.0", "vulnerabilities": [ { "severity": "High", "advisoryurl": "https://u:p@example.org/avviso/1?sig=riservato&id=1" } ] } ] } ] } ] }"#;
    let l = parse(vulnerable, root()).unwrap();
    assert_eq!(l.projects[0].frameworks[0].top[0].vulnerabilities[0].url, "https://example.org/avviso/1?id=1");
}

/// REQ-451: due avvisi i cui indirizzi differiscono solo per un parametro segreto restano distinti.
#[test]
fn advisories_keep_their_identity() {
    let text = r#"{ "version": 1, "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [ { "framework": "net10.0", "topLevelPackages": [
        { "id": "Alfa", "resolvedVersion": "1.0.0", "vulnerabilities": [ { "severity": "Low", "advisoryurl": "https://example.org/a?key=A" }, { "severity": "Critical", "advisoryurl": "https://example.org/a?key=B" } ] } ] } ] } ] }"#;
    let v = &parse(text, root()).unwrap().projects[0].frameworks[0].top[0].vulnerabilities;
    assert_eq!((v[0].url.as_str(), v[1].url.as_str()), ("https://example.org/a", "https://example.org/a"));
    assert_ne!(v[0].id, v[1].id);
    let json = serde_json::to_string(v).unwrap();
    assert!(!json.contains("key=") && json.contains("\"id\""), "{json}");
}

/// REQ-456: il .NET SDK 10.0.115 su Linux aggiunge al framework la versione della piattaforma; vale il nome scritto
/// nel progetto, se lo scrive senza versione.
#[test]
fn frameworks_keep_the_name_of_the_project() {
    let text = r#"{ "version": 1, "parameters": "--include-transitive", "projects": [ { "path": "C:/Prove/app/App.csproj", "frameworks": [
        { "framework": "net10.0-browser1.0", "topLevelPackages": [ { "id": "Gamma", "requestedVersion": "1.2.0", "resolvedVersion": "1.2.0" } ] },
        { "framework": "net10.0-windows7.0", "topLevelPackages": [] },
        { "framework": "net9.0-android34.0", "topLevelPackages": [] },
        { "framework": "net10.0", "topLevelPackages": [] } ] } ] }"#;
    let mut l = parse(text, root()).unwrap();
    let declared = |file: &str| {
        assert_eq!(file, "app/App.csproj");
        vec!["net10.0-browser".to_string(), "NET10.0-Windows".to_string(), "net9.0-android34.0".to_string(), "net10.0".to_string()]
    };
    written_frameworks(&mut l, declared);
    let names: Vec<&str> = l.projects[0].frameworks.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["net10.0-browser", "NET10.0-Windows", "net9.0-android34.0", "net10.0"]);
    // Senza lo stesso framework nel progetto il nome resta quello dell'SDK; la versione scritta nel progetto conta.
    let none: [String; 0] = [];
    assert_eq!(as_written("net10.0-browser1.0", &none), "net10.0-browser1.0");
    assert_eq!(as_written("net10.0-browser1.0", &["net9.0-browser".into()]), "net10.0-browser1.0");
    assert_eq!(as_written("net10.0-android35.0", &["net10.0-android34.0".into()]), "net10.0-android35.0");
    assert_eq!(as_written("net10.0-ios", &["net10.0-ios18.0".into()]), "net10.0-ios");
}
