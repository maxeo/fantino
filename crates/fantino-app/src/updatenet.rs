//! Le sole richieste in rete di Fantino: l'elenco delle release su GitHub e i file di una release (REQ-410, REQ-421).
//! Non si manda nessun dato oltre all'indirizzo; il nome «Fantino» come programma lo chiede GitHub.
use std::{
    io::{Read, Write},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Elenco delle release di Fantino. Le prove lo cambiano con `FANTINO_UPDATES_URL`, per non uscire dal PC.
const RELEASES: &str = "https://api.github.com/repos/maxeo/fantino/releases?per_page=30";

pub fn releases_url() -> String {
    std::env::var("FANTINO_UPDATES_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| RELEASES.into())
}

/// Certificati del sistema, come il browser: valgono anche quelli aggiunti dall'azienda. Il fornitore `ring` è deprecato
/// solo perché non ha gli algoritmi post-quantistici, che GitHub non chiede.
#[allow(deprecated)]
fn agent(total: Option<Duration>) -> ureq::Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent("Fantino")
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .timeout_global(total)
        .build()
        .into()
}

/// Motivo in italiano, per la barra di stato e il riquadro dell'aggiornamento.
fn reason(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403 | 429) => "troppe richieste a GitHub, riprova più tardi".into(),
        ureq::Error::StatusCode(404) => "file non trovato su GitHub".into(),
        ureq::Error::StatusCode(code) => format!("GitHub ha risposto con il codice {code}"),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => "nessuna connessione a GitHub".into(),
        ureq::Error::Timeout(_) | ureq::Error::BodyStalled => "GitHub non risponde".into(),
        ureq::Error::BodyExceedsLimit(_) => "risposta troppo grande".into(),
        ureq::Error::Io(e) => match e.kind() {
            std::io::ErrorKind::TimedOut => "GitHub non risponde".into(),
            _ => format!("nessuna connessione a GitHub ({e})"),
        },
        e => e.to_string(),
    }
}

/// Legge un indirizzo fino a `limit` byte.
pub fn get(url: &str, json: bool, limit: u64) -> Result<Vec<u8>, String> {
    let mut request = agent(Some(Duration::from_secs(60))).get(url);
    if json {
        request = request.header("Accept", "application/vnd.github+json");
    }
    let mut response = request.call().map_err(reason)?;
    response.body_mut().with_config().limit(limit).read_to_vec().map_err(reason)
}

/// Scarica `url` nel file `to`, dicendo a `progress` i byte arrivati e quelli attesi, al massimo ogni decimo di secondo.
pub fn download(url: &str, to: &Path, limit: u64, mut progress: impl FnMut(u64, Option<u64>)) -> Result<(), String> {
    let mut response = agent(None).get(url).call().map_err(reason)?;
    let total = response.body().content_length();
    if total.is_some_and(|t| t > limit) {
        return Err("file troppo grande".into());
    }
    let fail = |e: std::io::Error| format!("impossibile scrivere il file scaricato: {}", fantino_core::document::message(&e));
    let mut file = std::fs::File::create(to).map_err(fail)?;
    let mut reader = response.body_mut().with_config().limit(limit).reader();
    let mut buf = vec![0; 1 << 16];
    let (mut done, mut told) = (0u64, Instant::now());
    progress(0, total);
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return Err(e.into_inner().and_then(|e| e.downcast::<ureq::Error>().ok()).map_or_else(|| "download interrotto".into(), |e| reason(*e))),
        };
        file.write_all(&buf[..n]).map_err(fail)?;
        done += n as u64;
        if told.elapsed() >= Duration::from_millis(100) {
            told = Instant::now();
            progress(done, total);
        }
    }
    file.flush().map_err(fail)?;
    progress(done, total);
    Ok(())
}
