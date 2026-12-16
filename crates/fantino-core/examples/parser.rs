//! Misura quanti file di una repo il parser legge senza errori.
use std::{path::PathBuf, time::Instant};
use tree_sitter::{Node, Parser};

fn error_bytes(n: Node) -> usize {
    if n.is_error() { return n.end_byte() - n.start_byte(); }
    if !n.has_error() { return 0; }
    let mut c = n.walk();
    n.children(&mut c).map(error_bytes).sum()
}

fn first_errors(n: Node, src: &[u8], out: &mut Vec<String>) {
    if n.is_error() || n.is_missing() {
        let r = n.start_position().row;
        let line = src.split(|b| *b == b'\n').nth(r).unwrap_or(b"");
        out.push(format!("{}: {}", r + 1, String::from_utf8_lossy(line).trim().chars().take(130).collect::<String>()));
        return;
    }
    if !n.has_error() { return; }
    let mut c = n.walk();
    for k in n.children(&mut c) { first_errors(k, src, out); }
}

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("cartella"));
    for (ext, lang) in [("cs", tree_sitter_c_sharp::LANGUAGE), ("razor", tree_sitter_razor::LANGUAGE)] {
        let mut p = Parser::new();
        p.set_language(&lang.into()).unwrap();
        let (mut n, mut bad, mut bytes, mut ebytes) = (0, 0, 0, 0);
        let mut worst = vec![];
        let mut max = (0.0, String::new());
        let t = Instant::now();
        for e in ignore::Walk::new(&root).flatten() {
            if e.path().extension().is_none_or(|x| x != ext) { continue; }
            let Ok(mut src) = std::fs::read(e.path()) else { continue };
            if src.starts_with(b"\xef\xbb\xbf") { src.drain(..3); }
            if std::env::args().nth(2).is_some() { src.retain(|b| *b != b'\r'); }
            let t1 = Instant::now();
            let tree = p.parse(&src, None).unwrap();
            let ms = t1.elapsed().as_secs_f64() * 1e3;
            let name = e.path().strip_prefix(&root).unwrap().display().to_string();
            if ms > max.0 { max = (ms, name.clone()); }
            n += 1;
            bytes += src.len();
            if tree.root_node().has_error() {
                bad += 1;
                let b = error_bytes(tree.root_node());
                ebytes += b;
                let mut v = vec![];
                first_errors(tree.root_node(), &src, &mut v);
                v.truncate(2);
                worst.push((b, src.len(), format!("{name}\n        {}", v.join("\n        "))));
            }
        }
        worst.sort_by(|a, b| b.0.cmp(&a.0));
        println!("{ext}: {n} file, {bad} con errori ({:.1}%), byte in errore {:.2}%, {:.0} ms totali, piu lento {:.0} ms {}",
            bad as f64 * 100.0 / n as f64, ebytes as f64 * 100.0 / bytes as f64, t.elapsed().as_secs_f64() * 1e3, max.0, max.1);
        for w in worst.iter().take(14) { println!("   {}/{} {}", w.0, w.1, w.2); }
    }
}
