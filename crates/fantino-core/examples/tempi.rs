//! Tempi di elenco e ricerca su una repo vera.
use fantino_core::{files, git, search, solution};
use std::{path::Path, sync::OnceLock, time::Instant};

fn main() {
    let root = std::env::args().nth(1).expect("cartella");
    let root = Path::new(&root);
    for _ in 0..3 {
        let t = Instant::now();
        println!("elenco: {} file in {:?}", files::list(root).len(), t.elapsed());
    }
    println!("soluzione: {:?}", solution::load(root));
    let t = Instant::now();
    println!("modifiche: {:?} in {:?}", git::status(root).map(|s| (s.branch, s.changes.len())), t.elapsed());
    for text in ["propri", "TicketDetailsHistory", "public", "zzzz_assente"] {
        let q = search::Query { text: text.into(), limit: 5000, ..Default::default() };
        let (t, first) = (Instant::now(), OnceLock::new());
        let n = search::run(root, &q, || false, |_| { first.get_or_init(|| t.elapsed()); }).unwrap();
        println!("{text}: {n} risultati, primo {:?}, totale {:?}", first.get(), t.elapsed());
    }
}
