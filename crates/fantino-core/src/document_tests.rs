use super::*;
use std::fs::{create_dir_all, remove_dir_all, write};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fantino-doc-{name}-{}", std::process::id()));
    let _ = remove_dir_all(&d);
    create_dir_all(&d).unwrap();
    d
}

fn utf8() -> Format {
    Format { encoding: "utf-8".into(), bom: false, eol: "\n".into() }
}

fn saved(r: Result<Saved, String>) -> String {
    match r {
        Ok(Saved::Saved { version }) => version,
        other => panic!("salvataggio non riuscito: {other:?}"),
    }
}

/// Nessun file temporaneo rimasto nella cartella.
fn clean(d: &Path) {
    let left: Vec<_> = fs::read_dir(d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".fantino")).collect();
    assert!(left.is_empty(), "temporanei rimasti: {left:?}");
}

// REQ-95: codifica, BOM, fine riga e a capo finale restano quelli del file.
#[test]
fn saves_keeping_encoding_and_line_endings() {
    let d = dir("formato");
    write(d.join("a.cs"), b"\xef\xbb\xbfclass A\r\n{\r\n}").unwrap();
    write(d.join("b.txt"), b"caff\xe8\n").unwrap();
    let a = read(&d, "a.cs", false).unwrap();
    assert_eq!((a.format.encoding.as_str(), a.format.bom, a.format.eol.as_str()), ("utf-8", true, "\r\n"));
    saved(save(&d, "a.cs", "class A\n{\n  int x;\n}", Some(&a.version), &a.format));
    assert_eq!(fs::read(d.join("a.cs")).unwrap(), b"\xef\xbb\xbfclass A\r\n{\r\n  int x;\r\n}");
    // REQ-106: Windows-1252 si legge e si riscrive nella stessa codifica.
    let b = read(&d, "b.txt", false).unwrap();
    assert_eq!(b.text, "caffè\n");
    saved(save(&d, "b.txt", "caffè però\n", Some(&b.version), &b.format));
    assert_eq!(fs::read(d.join("b.txt")).unwrap(), b"caff\xe8 per\xf2\n");
    clean(&d);
    remove_dir_all(&d).unwrap();
}

// REQ-95: un file non modificato non viene mai riscritto.
#[test]
fn does_not_rewrite_an_identical_file() {
    let d = dir("uguale");
    write(d.join("a.txt"), "uno\r\ndue\r\n").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    let before = fs::metadata(d.join("a.txt")).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(saved(save(&d, "a.txt", "uno\ndue\n", Some(&a.version), &a.format)), a.version);
    assert_eq!(fs::metadata(d.join("a.txt")).unwrap().modified().unwrap(), before);
    remove_dir_all(&d).unwrap();
}

// REQ-99: se il contenuto è cambiato, anche con stessa dimensione, niente viene scritto.
#[test]
fn does_not_overwrite_a_changed_version() {
    let d = dir("conflitto");
    write(d.join("a.txt"), "versione A").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    write(d.join("a.txt"), "versione B").unwrap();
    let r = save(&d, "a.txt", "mio testo", Some(&a.version), &a.format).unwrap();
    let Saved::Changed { version } = r else { panic!("{r:?}") };
    assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "versione B");
    // «Salva il mio testo»: si salva sulla versione vista nel conflitto.
    saved(save(&d, "a.txt", "mio testo", Some(&version), &a.format));
    assert_eq!(fs::read_to_string(d.join("a.txt")).unwrap(), "mio testo");
    clean(&d);
    remove_dir_all(&d).unwrap();
}

// REQ-101: un file eliminato non viene ricreato dal salvataggio normale, solo da «Ricrea il file».
#[test]
fn does_not_recreate_a_deleted_file_on_its_own() {
    let d = dir("eliminato");
    write(d.join("a.txt"), "uno\r\n").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    fs::remove_file(d.join("a.txt")).unwrap();
    assert_eq!(save(&d, "a.txt", "due\n", Some(&a.version), &a.format), Ok(Saved::Deleted));
    assert!(!d.join("a.txt").exists());
    assert_eq!(version(&d, "a.txt").unwrap(), None);
    saved(save(&d, "a.txt", "due\n", None, &a.format));
    assert_eq!(fs::read(d.join("a.txt")).unwrap(), b"due\r\n");
    // Ricomparso nel frattempo: «Ricrea» non lo sovrascrive.
    assert!(matches!(save(&d, "a.txt", "tre\n", None, &a.format), Ok(Saved::Changed { .. })));
    assert_eq!(fs::read(d.join("a.txt")).unwrap(), b"due\r\n");
    remove_dir_all(&d).unwrap();
}

// REQ-96: cartella eliminata, salvataggio non riuscito con il motivo.
#[test]
fn reports_a_deleted_folder() {
    let d = dir("cartella");
    let e = save(&d, "manca/a.txt", "x", None, &utf8()).unwrap_err();
    assert_eq!(e, "file o cartella non trovati");
    remove_dir_all(&d).unwrap();
}

// REQ-102: il file in sola lettura si riconosce e non si scrive.
#[test]
fn detects_and_does_not_write_read_only_files() {
    let d = dir("sola-lettura");
    let p = d.join("a.txt");
    write(&p, "uno").unwrap();
    let mut perm = fs::metadata(&p).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&p, perm.clone()).unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    assert!(a.readonly);
    assert!(save(&d, "a.txt", "due", Some(&a.version), &a.format).is_err());
    assert_eq!(fs::read_to_string(&p).unwrap(), "uno");
    clean(&d);
    #[allow(clippy::permissions_set_readonly_false)]
    perm.set_readonly(false);
    fs::set_permissions(&p, perm).unwrap();
    remove_dir_all(&d).unwrap();
}

// Testo non rappresentabile nella codifica: salvataggio non riuscito, file intatto.
#[test]
fn does_not_lose_characters_silently() {
    let d = dir("caratteri");
    write(d.join("a.txt"), b"caff\xe8").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    assert_eq!(a.format.encoding, "windows-1252");
    let e = save(&d, "a.txt", "caffè ✓", Some(&a.version), &a.format).unwrap_err();
    assert!(e.contains("«✓»"), "{e}");
    assert_eq!(fs::read(d.join("a.txt")).unwrap(), b"caff\xe8");
    clean(&d);
    remove_dir_all(&d).unwrap();
}

// REQ-103, REQ-104: binari rifiutati, file grandi solo su richiesta e in sola lettura.
#[test]
fn rejects_binaries_and_asks_before_large_files() {
    let d = dir("grandi");
    write(d.join("a.bin"), b"MZ\x00\x00").unwrap();
    assert_eq!(read(&d, "a.bin", false).unwrap_err(), ReadError::Binary);
    let big = vec![b'x'; LARGE as usize + 1];
    write(d.join("big.txt"), &big).unwrap();
    assert_eq!(read(&d, "big.txt", false).unwrap_err(), ReadError::Large { size: LARGE + 1 });
    let doc = read(&d, "big.txt", true).unwrap();
    assert!(doc.readonly);
    // Un binario grande è binario e basta: non si chiede se aprirlo.
    let mut binary = big;
    binary[10] = 0;
    write(d.join("big.bin"), &binary).unwrap();
    assert_eq!(read(&d, "big.bin", false).unwrap_err(), ReadError::Binary);
    assert!(read(&d, "manca.txt", false).is_err());
    remove_dir_all(&d).unwrap();
}

// Il salvataggio passa da un file temporaneo e lascia intatti i permessi.
#[cfg(unix)]
#[test]
fn keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("permessi");
    let p = d.join("run.sh");
    write(&p, "echo 1\n").unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o750)).unwrap();
    let a = read(&d, "run.sh", false).unwrap();
    saved(save(&d, "run.sh", "echo 2\n", Some(&a.version), &a.format));
    assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o750);
    remove_dir_all(&d).unwrap();
}

// Il salvataggio passa da un file temporaneo e lascia intatti gli attributi, come «nascosto».
// Un file ricreato ha i permessi di un file nuovo, non quelli ristretti del temporaneo.
#[cfg(unix)]
#[test]
fn recreates_with_normal_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("ricrea-permessi");
    write(d.join("nuovo.txt"), "a").unwrap();
    saved(save(&d, "a.txt", "a\n", None, &utf8()));
    let mode = |n: &str| fs::metadata(d.join(n)).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode("a.txt"), mode("nuovo.txt"));
    remove_dir_all(&d).unwrap();
}

#[cfg(windows)]
#[test]
fn keeps_attributes() {
    use std::os::windows::fs::MetadataExt;
    let d = dir("attributi");
    let p = d.join("nascosto.txt");
    write(&p, "uno").unwrap();
    std::process::Command::new("attrib").arg("+h").arg(&p).status().unwrap();
    let a = read(&d, "nascosto.txt", false).unwrap();
    saved(save(&d, "nascosto.txt", "due", Some(&a.version), &a.format));
    assert_eq!(fs::read_to_string(&p).unwrap(), "due");
    assert_ne!(fs::metadata(&p).unwrap().file_attributes() & 2, 0, "attributo nascosto perso");
    clean(&d);
    remove_dir_all(&d).unwrap();
}

// REQ-96: un file tenuto aperto per un attimo da un altro programma (per esempio git) si salva lo stesso;
// se resta bloccato, il salvataggio non riesce con il motivo.
#[cfg(windows)]
#[test]
fn retries_if_the_file_is_briefly_locked() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = dir("bloccato");
    let p = d.join("a.txt");
    write(&p, "uno").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    // Solo lettura condivisa, niente cancellazione: come git mentre legge il file.
    let lock = fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
    let t = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        drop(lock);
    });
    saved(save(&d, "a.txt", "due", Some(&a.version), &a.format));
    t.join().unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), "due");
    let b = read(&d, "a.txt", false).unwrap();
    let _lock = fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
    assert_eq!(save(&d, "a.txt", "tre", Some(&b.version), &b.format), Err("file bloccato da un altro programma".into()));
    drop(_lock);
    assert_eq!(fs::read_to_string(&p).unwrap(), "due");
    clean(&d);
    remove_dir_all(&d).unwrap();
}

#[test]
fn recovery_neither_overwrites_nor_deletes() {
    let d = dir("recupero");
    let path = d.join("a.txt");
    let tmp = temp_path(&path);
    write(&tmp, "mio").unwrap();
    assert!(write_new(&tmp, b"altro", true).is_err());
    write(&path, "esterno").unwrap();
    assert!(recover(&path, &tmp, b"mio").unwrap_err().contains(&*tmp.to_string_lossy()));
    assert_eq!(fs::read(&path).unwrap(), b"esterno");
    assert_eq!(fs::read(&tmp).unwrap(), b"mio");
    fs::remove_file(&path).unwrap();
    saved(recover(&path, &tmp, b"mio"));
    assert_eq!(fs::read(&path).unwrap(), b"mio");
    clean(&d);
    remove_dir_all(&d).unwrap();
}

#[test]
fn keeps_encoding_after_an_ascii_save() {
    let d = dir("ascii");
    write(d.join("a.txt"), b"caff\xe8").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    let base = saved(save(&d, "a.txt", "caff", Some(&a.version), &a.format));
    saved(save(&d, "a.txt", "caffè", Some(&base), &a.format));
    assert_eq!(fs::read(d.join("a.txt")).unwrap(), b"caff\xe8");
    remove_dir_all(&d).unwrap();
}

#[test]
fn does_not_write_to_a_different_target_with_identical_text() {
    let d = dir("destinazione");
    write(d.join("a.txt"), "uno").unwrap();
    write(d.join("b.txt"), "uno").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    assert!(matches!(save(&d, "b.txt", "due", Some(&a.version), &a.format), Ok(Saved::Changed { .. })));
    assert_eq!(fs::read(d.join("b.txt")).unwrap(), b"uno");
    remove_dir_all(&d).unwrap();
}

#[test]
fn two_saves_on_the_same_version() {
    let d = dir("simultanei");
    write(d.join("a.txt"), "uno").unwrap();
    let a = read(&d, "a.txt", false).unwrap();
    std::thread::scope(|scope| {
        let run = |t| save(&d, "a.txt", t, Some(&a.version), &a.format).unwrap();
        let other = scope.spawn(move || run("due"));
        let results = [run("tre"), other.join().unwrap()];
        assert_eq!(results.iter().filter(|r| matches!(r, Saved::Changed { .. })).count(), 1);
    });
    clean(&d);
    remove_dir_all(&d).unwrap();
}

// REQ-6: gli errori di sistema arrivano all'interfaccia in italiano; quelli scritti da Fantino restano com'erano.
#[test]
fn translates_system_errors() {
    use std::io::{Error, ErrorKind};
    assert_eq!(message(&Error::from(ErrorKind::NotFound)), "file o cartella non trovati");
    assert_eq!(message(&Error::from(ErrorKind::IsADirectory)), "è una cartella");
    assert_eq!(message(&Error::new(ErrorKind::PermissionDenied, "percorso fuori dalla repo")), "percorso fuori dalla repo");
    assert_eq!(message(&Error::from_raw_os_error(if cfg!(windows) { 32 } else { 2 })), if cfg!(windows) { "file bloccato da un altro programma" } else { "file o cartella non trovati" });
    assert_eq!(message(&Error::from(ErrorKind::NetworkUnreachable)), "rete non raggiungibile");
    #[cfg(target_os = "linux")]
    assert_eq!(message(&Error::from_raw_os_error(113)), "computer non raggiungibile");
    assert!(message(&Error::from(ErrorKind::Other)).starts_with("errore del sistema"));
    let d = dir("cartella-letta");
    assert_eq!(fs::read(&d).map_err(|e| message(&e)).unwrap_err(), if cfg!(windows) { "permessi mancanti" } else { "è una cartella" });
    remove_dir_all(&d).unwrap();
}
