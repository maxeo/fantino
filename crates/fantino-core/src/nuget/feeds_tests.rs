use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fantino-feed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("app")).unwrap();
    dir
}

#[test]
fn reads_the_short_list() {
    let text = "E https://api.nuget.org/v3/index.json\nD C:\\Pacchetti locali\\feed\nRegistered Sources:\n";
    assert_eq!(parse_short(text), [(true, "https://api.nuget.org/v3/index.json".into()), (false, "C:\\Pacchetti locali\\feed".into())]);
}

/// REQ-459: nome e `nuget.config` più vicino; una cartella relativa vale rispetto al suo file; la mappatura delle
/// origini si vede; nessuna credenziale.
#[test]
fn names_feeds_from_the_nearest_config() {
    let dir = folder("nomi");
    std::fs::write(dir.join("nuget.config"), "<configuration>\n  <packageSources>\n    <clear />\n    <add key=\"interno\" value=\"https://pkgs.example.org/v3/index.json\" />\n    <add key=\"locale\" value=\"app/../pacchetti\" />\n  </packageSources>\n  <packageSourceCredentials><interno><add key=\"Username\" value=\"utente\" /></interno></packageSourceCredentials>\n</configuration>\n").unwrap();
    std::fs::write(dir.join("app").join("NuGet.Config"), "<configuration><packageSources><add key=\"vicino\" value=\"https://PKGS.example.org/v3/index.json\" /></packageSources><packageSourceMapping><packageSource key=\"vicino\"><package pattern=\"*\" /></packageSource></packageSourceMapping></configuration>").unwrap();
    let found = configs(&dir.join("app"));
    assert_eq!(&found[..2], [dir.join("app").join("NuGet.Config"), dir.join("nuget.config")]);
    let local = dir.join("pacchetti").to_string_lossy().into_owned();
    let listed = vec![(true, "https://pkgs.example.org/v3/index.json".into()), (false, local.clone()), (true, "https://altro.example.org/v3/index.json".into())];
    let feeds = describe(&dir, &found[..2], listed);
    assert!(feeds.mapping);
    let f = &feeds.feeds;
    assert_eq!((f[0].name.as_str(), f[0].config.as_deref(), f[0].line), ("vicino", Some("app/NuGet.Config"), 1));
    assert_eq!((f[1].name.as_str(), f[1].enabled, f[1].config.as_deref(), f[1].line), ("locale", false, Some("nuget.config"), 5));
    assert_eq!((f[2].name.as_str(), f[2].config.as_deref()), ("https://altro.example.org/v3/index.json", None));
    let json = serde_json::to_string(&feeds).unwrap();
    assert!(!json.contains("utente"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-460: il feed si riconosce dall'indirizzo o dalla cartella scritti da NuGet, mai dal testo.
#[test]
fn finds_the_feed_named_in_a_message() {
    let feed = |name: &str, source: &str, enabled| Feed { name: name.into(), source: source.into(), enabled, config: None, line: 0, folder: None };
    let feeds = [feed("pubblico", "http://127.0.0.1:5000/v3/index.json", true), feed("privato", "http://127.0.0.1:5000/privato/v3/index.json", true), feed("spento", "C:\\feed", false)];
    let text = "error: Non è possibile caricare l'indice del servizio per l'origine http://127.0.0.1:5000/privato/v3/index.json.";
    assert_eq!(named_in(&feeds, text).map(|f| f.name.as_str()), Some("privato"));
    assert_eq!(named_in(&feeds, "L'origine 'C:\\feed' locale non esiste."), None);
    assert_eq!(named_in(&feeds, "nessun feed"), None);
}

/// REQ-460: su Windows una cartella scritta con le barre inverse, come `..\feed`, vale rispetto al suo `nuget.config`,
/// sia com'è scritta sia come la scrive NuGet.
#[cfg(windows)]
#[test]
fn local_folders_with_backslashes() {
    let dir = folder("barre");
    std::fs::create_dir_all(dir.join("feed")).unwrap();
    std::fs::write(dir.join("app").join("nuget.config"), "<configuration><packageSources><add key=\"cartella\" value=\"..\\feed\" /><add key=\"web\" value=\"https://example.org/v3/index.json\" /></packageSources></configuration>").unwrap();
    let config = [dir.join("app").join("nuget.config")];
    let written = format!("{}{}..\\feed", dir.join("app").display(), std::path::MAIN_SEPARATOR);
    for listed in ["..\\feed".to_string(), written] {
        let feeds = describe(&dir, &config, vec![(true, listed.clone()), (true, "https://example.org/v3/index.json".into())]);
        let f = &feeds.feeds[0];
        assert_eq!(f.name, "cartella", "{listed}");
        assert_eq!(f.folder.as_deref(), Some(dir.join("feed").as_path()), "{listed}");
        assert!(f.folder.as_ref().unwrap().is_dir());
        assert_eq!(feeds.feeds[1].folder, None);
        let message = format!("L'origine '{}' locale non esiste.", dir.join("feed").display());
        assert_eq!(named_in(&feeds.feeds, &message).map(|f| f.name.as_str()), Some("cartella"));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-459: due feed con lo stesso percorso e parametri diversi prendono ciascuno la sua voce, anche se la prima
/// coincide senza parametri.
#[test]
fn full_addresses_win() {
    let dir = folder("parametri");
    std::fs::write(dir.join("nuget.config"), "<configuration><packageSources><add key=\"primo\" value=\"https://example.org/v3/index.json?x=1\" /><add key=\"secondo\" value=\"https://example.org/v3/index.json?x=2\" /></packageSources></configuration>").unwrap();
    let config = [dir.join("nuget.config")];
    let listed = vec![(true, "https://example.org/v3/index.json?x=2".into()), (true, "https://example.org/v3/index.json?x=1".into())];
    let names: Vec<_> = describe(&dir, &config, listed).feeds.into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["secondo", "primo"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-432: un feed senza voce nella configurazione si chiama come la sua origine, che alla finestra arriva senza
/// credenziali; dentro resta intera, per riconoscerlo.
#[test]
fn unnamed_feeds_hide_credentials() {
    let dir = folder("senzanome");
    let source = "https://utente:parola@pkgs.example.org/v3/index.json?token=riservato";
    let feeds = describe(&dir, &[], vec![(true, source.into())]);
    assert_eq!(feeds.feeds[0].name, source);
    let json = serde_json::to_string(&feeds).unwrap();
    assert!(!json.contains("parola") && !json.contains("riservato") && !json.contains("utente"), "{json}");
    let problem = super::super::messages::Problem { feed: feeds.feeds[0].name.clone(), denied: true, reason: String::new() };
    let json = serde_json::to_string(&problem).unwrap();
    assert!(!json.contains("parola") && !json.contains("riservato"), "{json}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-460: su Linux NuGet non separa le cartelle con le barre inverse, e Fantino le giudica allo stesso modo: `..\feed`
/// non è la cartella `feed` accanto, e il messaggio di NuGet con quel percorso nomina lo stesso feed.
#[cfg(not(windows))]
#[test]
fn backslashes_are_names_on_linux() {
    let dir = folder("barre-linux");
    std::fs::create_dir_all(dir.join("feed")).unwrap();
    std::fs::write(dir.join("app").join("nuget.config"), "<configuration><packageSources><add key=\"cartella\" value=\"..\\feed\" /></packageSources></configuration>").unwrap();
    let feeds = describe(&dir, &[dir.join("app").join("nuget.config")], vec![(true, "..\\feed".into())]);
    let f = &feeds.feeds[0];
    assert_eq!(f.name, "cartella");
    assert_eq!(f.folder.as_deref(), Some(dir.join("app").join("..\\feed").as_path()));
    assert!(!f.folder.as_ref().unwrap().is_dir());
    let message = format!("The local source '{}/..\\feed' doesn't exist.", dir.join("app").display());
    assert_eq!(named_in(&feeds.feeds, &message).map(|f| f.name.as_str()), Some("cartella"));
    std::fs::remove_dir_all(&dir).unwrap();
}
