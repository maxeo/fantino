//! Firma dei programmi di installazione (REQ-424): la pipeline firma con la chiave di aggiornamento tenuta nei segreti del
//! repository, Fantino controlla con la chiave pubblica scritta qui. Il formato è quello di minisign, lo stesso di
//! `tauri signer sign`.
use minisign_verify::{PublicKey, Signature};
use std::io::Read;

/// Chiave pubblica di aggiornamento di Fantino, nel formato di minisign.
pub const PUBLIC_KEY: &str = include_str!("update.pub");

/// Controlla che `signature` (testo di minisign) sia una firma valida di tutto ciò che si legge da `data` per la
/// chiave `key`; altrimenti dice il motivo.
pub fn verify_with(key: &str, data: &mut impl Read, signature: &str) -> Result<(), String> {
    let key = PublicKey::decode(key.trim()).map_err(|_| "chiave pubblica non valida".to_string())?;
    let signature = Signature::decode(signature.trim()).map_err(|_| "firma non valida".to_string())?;
    let mut verifier = key.verify_stream(&signature).map_err(|_| "firma non valida per la chiave di Fantino".to_string())?;
    let mut buf = vec![0; 1 << 16];
    loop {
        let n = data.read(&mut buf).map_err(|e| format!("impossibile leggere il file scaricato: {}", crate::document::message(&e)))?;
        if n == 0 {
            break;
        }
        verifier.update(&buf[..n]);
    }
    verifier.finalize().map_err(|_| "firma non valida per la chiave di Fantino".to_string())
}

/// Come `verify_with`, con la chiave di Fantino.
pub fn verify(data: &mut impl Read, signature: &str) -> Result<(), String> {
    verify_with(PUBLIC_KEY, data, signature)
}
