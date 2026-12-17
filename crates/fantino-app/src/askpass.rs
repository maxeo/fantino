//! Richieste di password e chiavi di Git (REQ-202 - REQ-205). Git e ssh avviano Fantino stesso come programma delle
//! risposte (GIT_ASKPASS, SSH_ASKPASS); quel Fantino passa la domanda alla finestra con un canale locale accessibile
//! solo all'utente, e scrive la risposta a Git. La risposta non passa mai da righe di comando, file o log.
use fantino_core::process::Env;
use std::{
    io::{Read, Write},
    sync::Arc,
    time::Duration,
};

#[cfg(windows)]
#[path = "askpass_windows.rs"]
mod channel;
#[cfg(unix)]
#[path = "askpass_unix.rs"]
mod channel;

/// Indica al Fantino avviato da Git il canale e l'operazione: `canale|codice`.
const VAR: &str = "FANTINO_ASKPASS";
const MAX: usize = 16 * 1024;
/// Una domanda senza risposta non tiene ferma l'operazione per sempre.
pub const WAIT: Duration = Duration::from_secs(15 * 60);

/// Risposta alla domanda `prompt` dell'operazione `token`; `None` se si annulla.
pub type Ask = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

/// Se Fantino è stato avviato da Git per una risposta, la chiede alla finestra e dà il codice di uscita.
pub fn client() -> Option<i32> {
    let var = std::env::var(VAR).ok()?;
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [prompt] = args.as_slice() else { return None };
    let (name, token) = var.rsplit_once('|')?;
    std::thread::spawn(|| {
        std::thread::sleep(WAIT);
        std::process::exit(1);
    });
    let answer = ask(name, token, &prompt.to_string_lossy());
    Some(match answer {
        Some(mut a) => {
            a.push('\n');
            let ok = std::io::stdout().write_all(a.as_bytes()).and_then(|()| std::io::stdout().flush()).is_ok();
            // SAFETY: si azzerano i byte della risposta, che resta valida come stringa vuota.
            unsafe { a.as_bytes_mut().fill(0) };
            if ok { 0 } else { 1 }
        }
        None => 1,
    })
}

fn ask(name: &str, token: &str, prompt: &str) -> Option<String> {
    let mut s = channel::connect(name)?;
    write_frame(&mut s, format!("{token}\n{prompt}").as_bytes()).ok()?;
    let mut answered = [0u8];
    s.read_exact(&mut answered).ok()?;
    let bytes = read_frame(&mut s)?;
    (answered[0] == 1).then(|| String::from_utf8(bytes).ok()).flatten()
}

fn write_frame(s: &mut impl Write, bytes: &[u8]) -> std::io::Result<()> {
    s.write_all(&(bytes.len() as u32).to_le_bytes())?;
    s.write_all(bytes)
}

fn read_frame(s: &mut impl Read) -> Option<Vec<u8>> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len).ok()?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX {
        return None;
    }
    let mut b = vec![0; len];
    s.read_exact(&mut b).ok()?;
    Some(b)
}

/// Canale aperto per tutta la vita di Fantino.
pub struct Server {
    name: String,
}

impl Server {
    pub fn start(ask: Ask) -> Option<Server> {
        let name = channel::listen(&random(), move |mut s| {
            let Some(req) = read_frame(&mut s) else { return };
            let text = String::from_utf8_lossy(&req);
            let (token, prompt) = text.split_once('\n').unwrap_or((&text, ""));
            let answer = ask(token, prompt);
            let mut reply = vec![u8::from(answer.is_some())];
            let mut bytes = answer.map(String::into_bytes).unwrap_or_default();
            reply.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            reply.extend_from_slice(&bytes);
            let _ = s.write_all(&reply);
            channel::flush(&s);
            reply.fill(0);
            bytes.fill(0);
        })?;
        Some(Server { name })
    }

    /// Variabili per i comandi Git dell'operazione `token`.
    pub fn env(&self, token: &str) -> Env {
        let exe = std::env::current_exe().unwrap_or_default();
        vec![
            ("GIT_ASKPASS".into(), exe.clone().into()),
            ("SSH_ASKPASS".into(), exe.into()),
            // Anche lanciato da un terminale, ssh chiede alla finestra e non al terminale.
            ("SSH_ASKPASS_REQUIRE".into(), "force".into()),
            (VAR.into(), format!("{}|{token}", self.name).into()),
        ]
    }
}

/// Codice difficile da indovinare, dai generatori casuali del sistema usati dalla libreria standard.
pub fn random() -> String {
    use std::hash::BuildHasher;
    let s = std::collections::hash_map::RandomState::new();
    format!("{:016x}{:016x}", s.hash_one(1u8), s.hash_one(std::time::SystemTime::now()))
}
