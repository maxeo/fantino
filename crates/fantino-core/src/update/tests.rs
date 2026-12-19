use super::*;

const MESSAGE: &[u8] = b"Fantino: prova della firma degli aggiornamenti\n";
const TEST_SIGNATURE: &str = include_str!("test.minisig");

fn v(s: &str) -> Version {
    Version::parse(s).unwrap_or_else(|| panic!("versione {s}"))
}

#[test]
fn versions_follow_semantic_versioning() {
    assert!(v("0.0.2") > v("0.0.2-alpha.3"));
    assert!(v("0.0.2-alpha.3") > v("0.0.2-alpha.2"));
    assert!(v("0.0.2-alpha.10") > v("0.0.2-alpha.9"));
    assert!(v("0.0.2-alpha.1") > v("0.0.1"));
    assert!(v("0.1.0") > v("0.0.99"));
    assert!(v("1.0.0-beta") > v("1.0.0-alpha.5"));
    assert!(v("1.0.0-alpha.beta") > v("1.0.0-alpha.1"));
    assert!(v("1.0.0-alpha.1") > v("1.0.0-alpha"));
    assert_eq!(v("v0.0.2+abc"), v("0.0.2"));
    assert!(v("0.0.2").stable() && !v("0.0.2-alpha.1").stable());
    for bad in ["", "0.0", "0.0.0.1", "a.b.c", "0.0.1-", "0.0.1-alpha..1", "01x.0.0"] {
        assert_eq!(Version::parse(bad), None, "{bad}");
    }
}

fn release(version: &str) -> Release {
    Release { version: version.into(), date: String::new(), notes: String::new(), page: String::new(), assets: vec![] }
}

#[test]
fn newest_follows_channel_and_skips() {
    let list: Vec<Release> = ["0.0.1-alpha.9", "0.0.1", "0.0.2-alpha.1", "0.0.2-alpha.2", "0.0.1-alpha.10"].map(release).into();
    let pick = |installed, channel, skipped: &[String]| newest(&list, installed, channel, skipped).map(|r| r.version.clone());
    assert_eq!(pick("0.0.1-alpha.10", Channel::Alpha, &[]).as_deref(), Some("0.0.2-alpha.2"));
    assert_eq!(pick("0.0.1-alpha.10", Channel::Stable, &[]).as_deref(), Some("0.0.1"));
    assert_eq!(pick("0.0.1", Channel::Stable, &[]), None);
    assert_eq!(pick("0.0.2-alpha.2", Channel::Alpha, &[]), None);
    assert_eq!(pick("0.0.1-alpha.10", Channel::Alpha, &["0.0.2-alpha.2".into()]).as_deref(), Some("0.0.2-alpha.1"));
    // Una stabile più recente si propone anche nel canale «Alpha».
    let list: Vec<Release> = ["0.0.2-alpha.3", "0.0.2"].map(release).into();
    assert_eq!(newest(&list, "0.0.2-alpha.3", Channel::Alpha, &[]).map(|r| r.version.as_str()), Some("0.0.2"));
}

#[test]
fn channel_starts_from_the_installed_version() {
    assert_eq!(Channel::of("0.0.1-alpha.10"), Channel::Alpha);
    assert_eq!(Channel::of("0.0.1"), Channel::Stable);
    let s = Settings::default();
    assert_eq!(s.channel_for("0.0.2-alpha.1"), Channel::Alpha);
    assert_eq!(Settings { channel: Some(Channel::Stable), ..s }.channel_for("0.0.2-alpha.1"), Channel::Stable);
}

#[test]
fn reads_github_releases() {
    let json = r#"[
      {"tag_name":"v0.0.2-alpha.1","draft":false,"prerelease":true,"published_at":"2026-12-19T10:00:00Z","body":"**Novità**",
       "html_url":"https://github.com/maxeo/fantino/releases/tag/v0.0.2-alpha.1",
       "assets":[{"name":"update.json","browser_download_url":"https://example.invalid/update.json","size":10}]},
      {"tag_name":"v0.0.3","draft":true,"assets":[]},
      {"tag_name":"prova","assets":[]},
      {"tag_name":"v0.0.1","body":null,"assets":[]}
    ]"#;
    let list = parse(json).unwrap();
    assert_eq!(list.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["0.0.2-alpha.1", "0.0.1"]);
    assert_eq!(list[0].notes, "**Novità**");
    assert_eq!(list[0].date, "2026-12-19T10:00:00Z");
    assert_eq!(list[0].assets[0], Asset { name: "update.json".into(), url: "https://example.invalid/update.json".into() });
    assert!(parse("{\"message\":\"API rate limit exceeded\"}").is_err());
}

#[test]
fn descriptor_must_match_the_release() {
    let r = release("0.0.2");
    let ok = r#"{"version":"0.0.2","windows":{"file":"fantino-0.0.2-windows-x64-installer.exe","signature":"x"}}"#;
    assert_eq!(descriptor(ok, &r).unwrap().windows.file, "fantino-0.0.2-windows-x64-installer.exe");
    assert!(descriptor(&ok.replace("\"0.0.2\"", "\"0.0.1\""), &r).unwrap_err().contains("0.0.1"));
    assert!(descriptor(&ok.replace("fantino-0.0.2", "../fantino-0.0.2"), &r).is_err());
    assert!(descriptor("[]", &r).is_err());
}

#[test]
fn signatures_are_checked_with_the_fantino_key() {
    // La firma di prova è fatta con la chiave privata di aggiornamento, come la pipeline firma l'installer.
    assert_eq!(verify(&mut &MESSAGE[..], TEST_SIGNATURE), Ok(()));
    let mut changed = MESSAGE.to_vec();
    changed[0] = b'f';
    assert!(verify(&mut &changed[..], TEST_SIGNATURE).is_err());
    assert!(verify(&mut &MESSAGE[..], "non è una firma").is_err());
    assert!(verify_with("chiave", &mut &MESSAGE[..], TEST_SIGNATURE).is_err());
}

#[test]
fn checks_are_due_by_frequency() {
    let day = 24 * 60 * 60;
    let mut s = Settings::default();
    assert!(s.due(1_000, false), "mai controllato");
    s.last_check = Some(1_000);
    assert!(!s.due(1_000 + day - 1, false) && s.due(1_000 + day, false));
    assert!(s.due(500, false), "orologio tornato indietro");
    s.frequency = Frequency::Weekly;
    assert!(!s.due(1_000 + 6 * day, true) && s.due(1_000 + 7 * day, false));
    s.frequency = Frequency::Startup;
    assert!(s.due(1_001, true) && !s.due(1_000 + 30 * day, false));
    s.frequency = Frequency::Manual;
    assert!(!s.due(1_000 + 30 * day, true));
}

#[test]
fn settings_survive_a_restart() {
    let file = std::env::temp_dir().join(format!("fantino-update-{}", std::process::id())).join("impostazioni.json");
    assert_eq!(Settings::read(&file), Settings::default());
    let s = Settings {
        frequency: Frequency::Weekly,
        channel: Some(Channel::Stable),
        action: Action::InstallOnClose,
        last_check: Some(42),
        skipped: vec!["0.0.2".into()],
    };
    s.write(&file).unwrap();
    assert_eq!(Settings::read(&file), s);
    std::fs::write(&file, "{\"frequency\":\"manual\",\"altro\":1}").unwrap();
    assert_eq!(Settings::read(&file), Settings { frequency: Frequency::Manual, ..Settings::default() });
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
