//! Usato dalla pipeline (REQ-424): controlla la firma del programma di installazione con la chiave pubblica scritta in
//! Fantino e scrive `update.json`. Se la firma non vale per quella chiave si ferma, e la release non si pubblica.
//!
//! `cargo run -p fantino-core --example update_descriptor -- <installer> <firma> <versione> <nome nella release>`
use fantino_core::update;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [installer, signature, version, name] = &args[..] else {
        eprintln!("uso: update_descriptor <installer> <firma> <versione> <nome nella release>");
        std::process::exit(2);
    };
    let signature = std::fs::read_to_string(signature).expect("firma illeggibile");
    let mut file = std::fs::File::open(installer).expect("installer illeggibile");
    if let Err(e) = update::verify(&mut file, &signature) {
        eprintln!("La firma di {installer} non vale per la chiave pubblica di Fantino: {e}");
        std::process::exit(1);
    }
    let json = serde_json::json!({ "version": version, "windows": { "file": name, "signature": signature } });
    println!("{}", serde_json::to_string_pretty(&json).unwrap());
}
