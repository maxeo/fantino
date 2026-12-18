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
    assert_eq!(f.transitive[0].vulnerabilities, [Vulnerability { severity: "Moderate".into(), url: "https://example.org/a".into() }]);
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
