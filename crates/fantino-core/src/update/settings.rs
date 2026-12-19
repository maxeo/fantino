//! Scelte della sezione «Aggiornamenti» (REQ-420), salvate nella cartella dei dati di Fantino: valgono per tutti i
//! progetti e restano dopo un aggiornamento, che non tocca quella cartella (REQ-408, REQ-419).
use super::version::Version;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// «Controlla gli aggiornamenti».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Frequency {
    #[default]
    Daily,
    Startup,
    Weekly,
    Manual,
}

/// «Canale».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Alpha,
}

impl Channel {
    /// La scelta iniziale è il canale della versione installata (REQ-420).
    pub fn of(installed: &str) -> Channel {
        match Version::parse(installed) {
            Some(v) if !v.stable() => Channel::Alpha,
            _ => Channel::Stable,
        }
    }
}

/// «Quando c'è una versione nuova».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    #[default]
    Notify,
    Download,
    InstallOnClose,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub frequency: Frequency,
    /// `None` finché l'utente non sceglie: vale il canale della versione installata.
    pub channel: Option<Channel>,
    pub action: Action,
    /// Secondi dal 1970 dell'ultimo controllo riuscito.
    pub last_check: Option<u64>,
    /// Versioni scelte con «Salta questa versione».
    pub skipped: Vec<String>,
}

const DAY: u64 = 24 * 60 * 60;

impl Settings {
    /// Un file che manca o non si legge vale come le scelte iniziali.
    pub fn read(file: &Path) -> Settings {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Scrive in un file a parte e poi lo mette al posto di quello di prima, così non resta mai a metà.
    pub fn write(&self, file: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("Impossibile salvare le impostazioni: {}", crate::document::message(&e));
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let temp = file.with_extension("tmp");
        std::fs::write(&temp, serde_json::to_vec_pretty(self).unwrap_or_default()).map_err(fail)?;
        std::fs::rename(&temp, file).map_err(fail)
    }

    pub fn channel_for(&self, installed: &str) -> Channel {
        self.channel.unwrap_or_else(|| Channel::of(installed))
    }

    /// Vero se il controllo automatico va fatto adesso (`now` in secondi dal 1970); `startup` vale per il primo
    /// controllo dopo l'apertura di Fantino. Un orologio tornato indietro conta come un controllo da rifare.
    pub fn due(&self, now: u64, startup: bool) -> bool {
        let older = |span: u64| self.last_check.is_none_or(|last| now < last || now - last >= span);
        match self.frequency {
            Frequency::Startup => startup,
            Frequency::Daily => older(DAY),
            Frequency::Weekly => older(7 * DAY),
            Frequency::Manual => false,
        }
    }
}
