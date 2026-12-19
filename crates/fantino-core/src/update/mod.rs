//! Aggiornamenti di Fantino (REQ-419 - REQ-424): scelte dell'utente, versioni, release su GitHub e firma dei programmi di
//! installazione. Rete, download e installazione stanno nell'app.
mod releases;
mod settings;
mod signature;
mod version;
#[cfg(test)]
mod tests;

pub use releases::{Asset, DESCRIPTOR, Descriptor, Package, Release, descriptor, newest, parse};
pub use settings::{Action, Channel, Frequency, Settings};
pub use signature::{PUBLIC_KEY, verify, verify_with};
pub use version::Version;
