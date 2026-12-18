use super::*;

fn feed(name: &str, source: &str) -> Feed {
    Feed { name: name.into(), source: source.into(), enabled: true, config: None, line: 0 }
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
