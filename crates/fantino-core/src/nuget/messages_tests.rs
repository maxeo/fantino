use super::*;

fn feed(name: &str, source: &str) -> Feed {
    Feed { name: name.into(), source: source.into(), enabled: true, config: None, line: 0, folder: None }
}

#[test]
fn reads_codes_and_texts() {
    let line = r"C:\Prove\app\App.csproj : error NU1101: Il pacchetto Zeta non è stato trovato. [C:\Prove\app\App.csproj]";
    assert_eq!(coded(line), Some((true, "NU1101", "Il pacchetto Zeta non è stato trovato.")));
    assert_eq!(coded("error:   Response status code does not indicate success: 401 (Unauthorized)."), Some((true, "", "Response status code does not indicate success: 401 (Unauthorized).")));
    assert_eq!(coded(r"C:\sdk\NuGet.targets(198,5): error : Problema del plug-in."), Some((true, "", "Problema del plug-in.")));
    assert_eq!(coded(r"C:\errori\App.csproj : warning NU1801: error: testo"), Some((false, "NU1801", "error: testo")));
    assert_eq!(coded("  Individuazione dei progetti da ripristinare..."), None);
    let text = "  Individuazione...\nApp.csproj : warning NU1603: avviso\nApp.csproj : error NU1101: primo\nApp.csproj : error NU1102: secondo\n";
    assert_eq!(first_error(text), Some(("NU1101".into(), "primo".into())));
}

/// REQ-460: feed irraggiungibile o che rifiuta l'accesso, da `dotnet restore` e da `dotnet list package`.
#[test]
fn finds_unreachable_and_denied_feeds() {
    let feeds = [feed("pubblico", "http://127.0.0.1:401/v3/index.json"), feed("privato", "http://127.0.0.1:5000/privato/v3/index.json"), feed("cartella", "C:\\nonesiste\\feed")];
    let list = "error: Non è possibile caricare l'indice del servizio per l'origine http://127.0.0.1:5000/privato/v3/index.json.\nerror:   Response status code does not indicate success: 401 (Unauthorized).\n";
    let p = problems(list, &feeds);
    assert_eq!(p.len(), 1);
    assert_eq!((p[0].feed.as_str(), p[0].denied), ("privato", true));
    assert!(p[0].reason.ends_with("401 (Unauthorized)."));
    let restore = "App.csproj : warning NU1801: L'origine 'C:\\nonesiste\\feed' locale non esiste.\nApp.csproj : warning NU1801: Non è possibile caricare l'indice del servizio per l'origine http://127.0.0.1:401/v3/index.json.\nApp.csproj : warning NU1801: L'origine 'C:\\nonesiste\\feed' locale non esiste.\nApp.csproj : warning NU1903: Il pacchetto 'Alfa' 1.0.0 presenta una vulnerabilità nota\n";
    let p = problems(restore, &feeds);
    assert_eq!(p.iter().map(|p| (p.feed.as_str(), p.denied)).collect::<Vec<_>>(), [("cartella", false), ("pubblico", false)]);
    assert_eq!(p[0].reason, "L'origine 'C:\\nonesiste\\feed' locale non esiste.");
}

/// REQ-461: i messaggi per l'utente dei gestori delle credenziali.
#[test]
fn reads_credential_messages() {
    let line = "  [CredentialProvider]To sign in, use a web browser to open the page https://example.org/devicelogin and enter the code ABCD1234 to authenticate.";
    assert_eq!(credential(line), Some("To sign in, use a web browser to open the page https://example.org/devicelogin and enter the code ABCD1234 to authenticate."));
    assert_eq!(credential("  App.csproj ripristinato (in 2,93 sec)."), None);
}

/// REQ-461: un messaggio su più righe arriva tutto, solo la prima riga ha il segno; la riga che arriva dopo, quando
/// l'operazione va avanti, chiude la richiesta.
#[test]
fn credential_messages_on_more_lines() {
    let t = Instant::now();
    let ms = |n| t + Duration::from_millis(n);
    let mut p = Prompts::default();
    assert_eq!(p.line("  Individuazione dei progetti da ripristinare...", ms(0)), None);
    assert_eq!(p.line("  [CredentialProvider]ATTENZIONE: serve l'accesso.", ms(10)), Some(PromptLine::Text("ATTENZIONE: serve l'accesso.".into())));
    assert_eq!(p.line("  ", ms(11)), None);
    assert_eq!(p.line("  To sign in, open https://example.org/devicelogin and enter the code ABCD1234.", ms(12)), Some(PromptLine::Text("To sign in, open https://example.org/devicelogin and enter the code ABCD1234.".into())));
    assert_eq!(p.line("", ms(5000)), None);
    assert_eq!(p.line("  Ripristinato App.csproj (in 2 sec).", ms(9000)), Some(PromptLine::End));
    assert_eq!(p.line("  altro", ms(9001)), None);
    assert_eq!(p.finish(), None);
    assert_eq!(p.line("  [CredentialProvider]Di nuovo", ms(9100)), Some(PromptLine::Text("Di nuovo".into())));
    assert_eq!(p.finish(), Some(PromptLine::End));
}

/// REQ-432: utente, password e token scritti negli indirizzi non arrivano alla finestra.
#[test]
fn hides_credentials_in_addresses() {
    let text = "error: origine https://utente:segreto@pkgs.example.org/v3/index.json?token=riservato non raggiunta; vedi http://example.org/a.";
    assert_eq!(redact(text), "error: origine https://pkgs.example.org/v3/index.json non raggiunta; vedi http://example.org/a.");
    let feeds = [feed("privato", "https://utente:segreto@pkgs.example.org/v3/index.json?token=riservato")];
    let p = problems("error: Non è possibile caricare l'indice del servizio per l'origine https://utente:segreto@pkgs.example.org/v3/index.json?token=riservato.\nerror:   Response status code does not indicate success: 401 (Unauthorized).", &feeds);
    assert_eq!((p.len(), p[0].denied), (1, true));
    assert!(!p[0].reason.contains("segreto") && !p[0].reason.contains("riservato"), "{}", p[0].reason);
    let json = serde_json::to_string(&feeds[0]).unwrap();
    assert!(!json.contains("segreto") && !json.contains("riservato") && json.contains("pkgs.example.org"), "{json}");
}

/// REQ-461: il segno da solo su una riga apre il messaggio; il resto ha la stessa rientranza ed è arrivato insieme al
/// segno; un'altra riga arrivata insieme lo chiude senza entrarci.
#[test]
fn credential_messages_are_bounded() {
    let t = Instant::now();
    let ms = |n| t + Duration::from_millis(n);
    let mut p = Prompts::default();
    assert_eq!(p.line("    [CredentialProvider]", ms(0)), None);
    assert_eq!(p.line("    Apri https://example.org/accesso e scrivi PROVA1234.", ms(5)), Some(PromptLine::Text("Apri https://example.org/accesso e scrivi PROVA1234.".into())));
    assert_eq!(p.line("  Ripristino di App.csproj...", ms(100)), None);
    // La finestra non si rinnova a ogni riga e, chiuso il messaggio, le righe uguali non entrano più.
    assert_eq!(p.line("    altra riga", ms(250)), None);
    assert_eq!(p.line("    dopo", ms(400)), Some(PromptLine::End));
    let mut p = Prompts::default();
    p.line("[CredentialProvider]Inizio", ms(0));
    let texts = (0..40).filter(|i| p.line(&format!("riga {i}"), ms(1)).is_some()).count();
    assert_eq!(texts, MESSAGE_LINES);
}

/// REQ-432, REQ-461: l'indirizzo di accesso resta apribile; si tolgono utente, password e i parametri che sembrano
/// segreti.
#[test]
fn links_stay_usable() {
    let text = "Apri https://utente:parola@example.org/devicelogin?otc=PROVA1234&access_token=riservato&lang=it#sig=x e continua.";
    assert_eq!(redact_link(text), "Apri https://example.org/devicelogin?otc=PROVA1234&lang=it e continua.");
    assert_eq!(redact_link("https://example.org/a?key=1"), "https://example.org/a");
    let mut p = Prompts::default();
    assert_eq!(p.line("[CredentialProvider]Vai su https://u:p@example.org/accesso?code=AB12&token=x", Instant::now()), Some(PromptLine::Text("Vai su https://example.org/accesso?code=AB12".into())));
}

/// REQ-432: utente e password si tolgono anche se la password contiene un apostrofo o una virgoletta.
#[test]
fn hides_credentials_with_quotes() {
    assert_eq!(redact("origine https://alice:pa'ss@host.example.org/index.json?token=T."), "origine https://host.example.org/index.json");
    assert_eq!(redact("'https://alice:pa\"ss@host.example.org/v3' non risponde"), "'https://host.example.org/v3' non risponde");
    assert_eq!(redact("vedi 'https://example.org/v3' e scrivi a a@b.org"), "vedi 'https://example.org/v3' e scrivi a a@b.org");
}

/// REQ-461: i parametri si filtrano per nome intero, anche in un frammento con un percorso.
#[test]
fn fragments_keep_their_paths() {
    assert_eq!(redact_link("https://example.org/#/signin?otc=AB12"), "https://example.org/#/signin?otc=AB12");
    assert_eq!(redact_link("https://example.org/#/signin?otc=AB12&sig=x"), "https://example.org/#/signin?otc=AB12");
    assert_eq!(redact_link("https://example.org/cb#access_token=x&state=1"), "https://example.org/cb#state=1");
    assert_eq!(redact_link("https://example.org/a?signin=1&keyword=b&Key=c"), "https://example.org/a?signin=1&keyword=b");
}

/// REQ-460: il feed si riconosce sul testo originale: due feed che differiscono solo nei parametri non si confondono, e
/// il motivo arriva filtrato.
#[test]
fn feeds_differing_in_parameters() {
    let feeds = [feed("uno", "https://example.org/v3/index.json?x=1"), feed("due", "https://example.org/v3/index.json?x=2")];
    for (n, name) in [("1", "uno"), ("2", "due")] {
        let text = format!("error: Non è possibile caricare l'indice del servizio per l'origine https://example.org/v3/index.json?x={n}.\nerror:   Response status code does not indicate success: 401 (Unauthorized).");
        let p = problems(&text, &feeds);
        assert_eq!(p.iter().map(|p| p.feed.as_str()).collect::<Vec<_>>(), [name]);
        assert!(!p[0].reason.contains("x=") && p[0].denied, "{}", p[0].reason);
    }
}
