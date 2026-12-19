use super::*;
use std::time::{Duration, Instant};

fn lines(chunks: &[&[u8]]) -> Vec<String> {
    let mut s = Splitter::default();
    let mut out = vec![];
    for c in chunks {
        s.push(c, |l| out.push(l.to_string()));
    }
    s.finish(|l| out.push(l.to_string()));
    out
}

#[test]
fn lines_arrive_whole_across_chunks() {
    assert_eq!(lines(&[b"prima\r\nsec", b"onda\nterza"]), ["prima", "seconda", "terza"]);
    assert_eq!(lines(&[b"vuota\n\n", b"\n"]), ["vuota", "", ""]);
    // Un carattere spezzato tra due pacchetti resta intero.
    let a = "à".as_bytes();
    assert_eq!(lines(&[b"citt\xc3", &a[1..], b"\n"]), ["città"]);
}

/// Una riga enorme senza ritorno a capo non blocca la lettura: arriva a pezzi di `LONG_LINE` caratteri con «…».
#[test]
fn a_huge_line_arrives_in_pieces() {
    let line = "x".repeat(1_000_000);
    let started = Instant::now();
    let chunks: Vec<&[u8]> = line.as_bytes().chunks(16384).collect();
    let mut with_end = chunks.clone();
    with_end.push(b"\nfine\n");
    let out = lines(&with_end);
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    assert_eq!(out.len(), 101);
    assert!(out[..99].iter().all(|l| l.chars().count() == LONG_LINE + 1 && l.ends_with('…')));
    assert_eq!(out[99], "x".repeat(LONG_LINE));
    assert_eq!(out[100], "fine");
    // Il conto è in caratteri, non in byte.
    let accented = lines(&["è".repeat(LONG_LINE + 5).as_bytes()]);
    assert_eq!(accented.iter().map(|l| l.chars().count()).collect::<Vec<_>>(), [LONG_LINE + 1, 5]);
}

/// I pezzi hanno un limite anche in byte: i byte non validi diventano «�», tre byte l'uno, e i caratteri di quattro
/// byte non fanno pezzi da 40 KB.
#[test]
fn pieces_are_limited_in_bytes() {
    let invalid = lines(&[&[0x80; 300_000]]);
    assert_eq!(invalid.len(), 30);
    assert!(invalid.iter().all(|l| l.len() <= 32 * 1024 && l.trim_end_matches('…').chars().all(|c| c == '\u{FFFD}')));
    let wide = lines(&["😀".repeat(LONG_LINE).as_bytes()]);
    assert!(wide.len() > 1 && wide.iter().all(|l| l.len() <= 32 * 1024), "{:?}", wide.iter().map(String::len).collect::<Vec<_>>());
    assert_eq!(wide.concat().replace('…', ""), "😀".repeat(LONG_LINE));
    // Una sequenza interrotta conta come un solo «�», come nella conversione.
    assert_eq!(lines(&[b"a\xe2\x82b\n"]), ["a\u{FFFD}b"]);
    assert_eq!(lines(&[b"x\xf0", b"\x9f\x98", b"\x80\xe2", b"\x82"]), ["x😀�"]);
}

/// Una riga lunga esattamente il massimo e chiusa da `\r\n` resta una riga sola, anche se `\n` arriva dopo.
#[test]
fn a_full_line_with_crlf_has_no_empty_piece() {
    let full = "x".repeat(LONG_LINE);
    assert_eq!(lines(&[format!("{full}\r\nfine\r\n").as_bytes()]), [full.as_str(), "fine"]);
    assert_eq!(lines(&[format!("{full}\r").as_bytes(), b"\nfine"]), [full.as_str(), "fine"]);
    // Un carattere in più, invece, va nel pezzo successivo.
    assert_eq!(lines(&[format!("{full}y\r\n").as_bytes()]), [format!("{full}…"), "y".into()]);
}

/// Il primo lettore usa parte del proprio secondo. Il secondo può ancora impiegare altrettanto.
#[test]
fn each_reader_has_its_own_deadline() {
    let (tx, rx) = std::sync::mpsc::channel();
    let (done, finished) = std::sync::mpsc::channel();
    let first = thread::spawn(move || {
        thread::sleep(Duration::from_millis(650));
        tx.send(()).unwrap();
    });
    let second = thread::spawn(move || {
        rx.recv().unwrap();
        thread::sleep(Duration::from_millis(650));
        let _ = done.send(());
    });
    let pipe = || Arc::new(Pipe { peek: None, state: AtomicU8::new(READING), produced: AtomicU64::new(0) });
    finish_readers([first, second], &[pipe(), pipe()]);
    assert!(finished.try_recv().is_ok());
}

/// Dopo la chiusura dello stdin il canale del guardiano restituisce ancora il codice del comando.
#[cfg(target_os = "linux")]
#[test]
fn guard_channel_preserves_exit_status_after_stop() {
    use std::os::unix::{net::UnixStream, process::ExitStatusExt};
    let (link, mut guard_side) = UnixStream::pair().unwrap();
    let link = std::sync::Arc::new(guard::Link::new(link));
    sys::Tree::Guard(link.clone()).kill();
    assert_eq!(guard_side.read(&mut [0]).unwrap(), 0);
    let status = ExitStatus::from_raw(42 << 8);
    guard_side.write_all(&status.into_raw().to_ne_bytes()).unwrap();
    assert_eq!(guard::status(&link).unwrap().code(), Some(42));
}

/// Il processo con il nome `name` è ancora in esecuzione.
/// La coda dei lettori è limitata: con chi legge lento il comando aspetta, e nessuna riga si perde.
#[test]
fn a_slow_reader_loses_no_lines() {
    const N: usize = 20000;
    let mut c = if cfg!(windows) { Command::new("cmd") } else { Command::new("sh") };
    if cfg!(windows) {
        c.args(["/c", &format!("for /l %i in (1,1,{N}) do @echo riga %i")]);
    } else {
        c.args(["-c", &format!("i=1; while [ $i -le {N} ]; do echo riga $i; i=$((i+1)); done")]);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = Cancel::default();
    let mut seen = Vec::new();
    let status = stream(c, &cancel, |_| {}, |l, _| {
        seen.push(l.trim().to_string());
        if seen.len() % 500 == 0 {
            thread::sleep(Duration::from_millis(20));
        }
    }).unwrap();
    assert!(status.success());
    assert_eq!(seen.len(), N);
    assert!(seen.iter().enumerate().all(|(i, l)| *l == format!("riga {}", i + 1)));
}

/// I dati già prodotti alla fine del comando arrivano tutti, anche se chi li raccoglie supera il limite di attesa.
#[test]
fn data_left_in_the_queue_is_not_lost() {
    const N: usize = 20000;
    let dir = crate::testgit::temp("coda");
    let file = dir.join("righe.txt");
    std::fs::write(&file, (1..=N).map(|i| format!("riga {i}\n")).collect::<String>()).unwrap();
    let mut c = if cfg!(windows) { Command::new("cmd") } else { Command::new("cat") };
    if cfg!(windows) {
        c.arg("/c").arg("type").arg(&file);
    } else {
        c.arg(&file);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    LAST_WAIT.set(Duration::from_millis(100));
    let mut seen = 0;
    let status = stream(c, &Cancel::default(), |_| {}, |l, _| {
        seen += 1;
        assert_eq!(l.trim(), format!("riga {seen}"));
        if seen % 1000 == 0 {
            thread::sleep(Duration::from_millis(30));
        }
    });
    LAST_WAIT.set(Duration::from_secs(10));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.unwrap().success());
    assert_eq!(seen, N);
}

/// Dopo il limite di attesa un lettore in ritardo, che ha già preso dati dal canale ma non li ha ancora messi in coda, non
/// li perde: si smette solo con i lettori finiti o fermi su un canale vuoto.
#[test]
fn a_late_reader_is_waited_for_after_the_limit() {
    const N: usize = 3000;
    let dir = crate::testgit::temp("ritardo");
    let file = dir.join("righe.txt");
    std::fs::write(&file, (1..=N).map(|i| format!("riga {i:040}\n")).collect::<String>()).unwrap();
    let mut c = if cfg!(windows) { Command::new("cmd") } else { Command::new("cat") };
    if cfg!(windows) {
        c.arg("/c").arg("type").arg(&file);
    } else {
        c.arg(&file);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    LAST_WAIT.set(Duration::ZERO);
    READER_PAUSE.set(Duration::from_millis(30));
    let mut seen = 0;
    let status = stream(c, &Cancel::default(), |_| {}, |l, _| {
        seen += 1;
        assert_eq!(l.trim(), format!("riga {seen:040}"));
    });
    LAST_WAIT.set(Duration::from_secs(10));
    READER_PAUSE.set(Duration::ZERO);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.unwrap().success());
    assert_eq!(seen, N);
}

/// Con chi raccoglie lento la fine del comando arriva prima degli ultimi blocchi in coda, e il lettore finisce mentre
/// sono ancora lì: passato il limite di attesa quei blocchi arrivano comunque, prima di smettere.
#[test]
fn blocks_queued_after_the_end_are_not_lost() {
    const N: usize = 40000;
    let dir = crate::testgit::temp("dopo-fine");
    let file = dir.join("righe.txt");
    std::fs::write(&file, (1..=N).map(|i| format!("riga {i}\n")).collect::<String>()).unwrap();
    let mut c = if cfg!(windows) { Command::new("cmd") } else { Command::new("cat") };
    if cfg!(windows) {
        c.arg("/c").arg("type").arg(&file);
    } else {
        c.arg(&file);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    LAST_WAIT.set(Duration::ZERO);
    let mut seen = 0;
    let status = stream(c, &Cancel::default(), |_| {}, |l, _| {
        seen += 1;
        assert_eq!(l.trim(), format!("riga {seen}"));
        if seen % 200 == 0 {
            thread::sleep(Duration::from_millis(5));
        }
    });
    LAST_WAIT.set(Duration::from_secs(10));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.unwrap().success());
    assert_eq!(seen, N);
}

#[cfg(windows)]
fn alive(name: &str) -> Vec<u32> {
    let out = Command::new("tasklist").args(["/FI", &format!("IMAGENAME eq {name}"), "/FO", "CSV", "/NH"]).output().unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains(name))
        .filter_map(|l| l.split("\",\"").nth(1)?.parse().ok())
        .collect()
}

/// Ferma l'operazione poco dopo la prima riga: il comando principale è già terminato, il processo rimasto tace e tiene
/// aperto l'output finché non lo si ferma.
fn stop_soon(cancel: &std::sync::Arc<Cancel>) {
    let stopper = cancel.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(600));
        stopper.cancel();
    });
}

/// REQ-339: «Ferma» raggiunge anche i processi rimasti dopo la fine del comando, che tengono aperto il suo output.
#[cfg(windows)]
#[test]
fn stop_reaches_processes_left_after_the_command() {
    let dir = crate::testgit::temp("left");
    // Una copia di cmd con un nome solo suo, per riconoscerla tra i processi.
    let name = format!("fantino-vivo-{}.exe", std::process::id());
    let exe = dir.join(&name);
    let system = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    std::fs::copy(system.join(r"System32\cmd.exe"), &exe).unwrap();
    let mut c = Command::new("cmd");
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg(format!("/c start /b {} /c \"echo vivo& ping -n 30 127.0.0.1 >nul\"", exe.display()));
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = std::sync::Arc::new(Cancel::default());
    let mut seen = false;
    let _ = stream(c, &cancel, |_| {}, |l, _| {
        if l.trim() == "vivo" && !seen {
            seen = true;
            stop_soon(&cancel);
        }
    });
    let until = Instant::now() + Duration::from_secs(3);
    while !alive(&name).is_empty() && Instant::now() < until {
        thread::sleep(Duration::from_millis(100));
    }
    let left = alive(&name);
    for pid in &left {
        let _ = Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).output();
    }
    thread::sleep(Duration::from_millis(300));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(seen && cancel.cancelled());
    assert!(left.is_empty(), "processo rimasto ancora in esecuzione: {left:?}");
}

/// REQ-339 su Linux: il gruppo si ferma anche quando il processo principale è già terminato.
#[cfg(unix)]
#[test]
fn stop_reaches_processes_left_after_the_command() {
    let mut c = Command::new("sh");
    c.args(["-c", "sleep 30 & echo $!"]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = std::sync::Arc::new(Cancel::default());
    let mut pid = 0;
    let _ = stream(c, &cancel, |_| {}, |l, _| {
        if let Ok(n) = l.trim().parse::<i32>() {
            pid = n;
            stop_soon(&cancel);
        }
    });
    assert!(pid > 0 && cancel.cancelled());
    let dead = || std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |s| s.contains(") Z "));
    let until = Instant::now() + Duration::from_secs(4);
    while !dead() && Instant::now() < until {
        thread::sleep(Duration::from_millis(100));
    }
    // SAFETY: se il processo è rimasto lo si ferma, per non lasciarlo dopo la prova.
    if !dead() {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    assert!(dead(), "il processo rimasto non è stato fermato");
}

/// Una copia di cmd con un nome solo suo, per riconoscerla tra i processi e fermarla alla fine della prova.
#[cfg(windows)]
fn own_cmd(dir: &std::path::Path, tag: &str) -> (String, std::path::PathBuf) {
    let name = format!("fantino-{tag}-{}.exe", std::process::id());
    let exe = dir.join(&name);
    let system = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    std::fs::copy(system.join(r"System32\cmd.exe"), &exe).unwrap();
    (name, exe)
}

#[cfg(windows)]
fn kill_all(name: &str) {
    for pid in alive(name) {
        let _ = Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).output();
    }
    thread::sleep(Duration::from_millis(300));
}

/// Un processo rimasto tiene aperti i canali senza scrivere: la lettura in corso si interrompe e la fine del comando
/// arriva dopo il secondo senza dati, senza aspettare i lettori.
#[cfg(windows)]
#[test]
fn a_silent_leftover_does_not_hold_the_end() {
    let dir = crate::testgit::temp("muto");
    let (name, exe) = own_cmd(&dir, "muto");
    let mut c = Command::new("cmd");
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg(format!("/c start /b {} /c \"ping -n 30 127.0.0.1 >nul\"& echo fatto", exe.display()));
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut done = None;
    let status = stream(c, &Cancel::default(), |_| {}, |l, _| if l.trim() == "fatto" { done = Some(Instant::now()) });
    let after = done.map(|d| d.elapsed());
    kill_all(&name);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.unwrap().success());
    let after = after.expect("riga «fatto» non arrivata");
    assert!(after < Duration::from_millis(1800), "fine arrivata {after:?} dopo l'ultima riga");
}

/// Passati i dieci secondi si raccoglie solo ciò che c'era alla fine del comando: un processo rimasto che continua a
/// scrivere non tiene in corso il comando.
#[test]
fn a_chatty_leftover_does_not_extend_the_end() {
    let dir = crate::testgit::temp("loquace");
    let mut c;
    #[cfg(windows)]
    let (name, exe) = own_cmd(&dir, "loquace");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c = Command::new("cmd");
        c.raw_arg(format!("/c start /b {} /c \"for /l %i in (1,1,3000000) do @echo riga %i\"& echo fatto", exe.display()));
    }
    #[cfg(unix)]
    {
        c = Command::new("sh");
        c.args(["-c", "(i=0; while :; do i=$((i+1)); echo riga $i; done) & echo fatto"]);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    LAST_WAIT.set(Duration::from_millis(200));
    let started = Instant::now();
    let status = stream(c, &Cancel::default(), |_| {}, |_, _| {});
    let took = started.elapsed();
    LAST_WAIT.set(Duration::from_secs(10));
    #[cfg(windows)]
    kill_all(&name);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.unwrap().success());
    assert!(took < Duration::from_secs(3), "comando in corso per {took:?}");
}

/// Se il processo non può entrare nel job non parte: lo si termina mentre è sospeso e la compilazione fallisce.
#[cfg(windows)]
#[test]
fn a_build_outside_the_job_does_not_start() {
    let dir = crate::testgit::temp("nojob");
    let marker = dir.join("partito.txt");
    let mut c = Command::new("cmd");
    c.arg("/c").arg(format!("echo si> \"{}\"", marker.display()));
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    REFUSE_JOB.set(true);
    let result = stream(c, &Cancel::default(), |_| {}, |_, _| {});
    REFUSE_JOB.set(false);
    let error = result.expect_err("la compilazione non doveva partire").to_string();
    assert!(error.starts_with("Impossibile controllare i processi della compilazione: "), "{error}");
    thread::sleep(Duration::from_millis(300));
    assert!(!marker.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_keeps_the_input_open() {
    // Il comando legge l'ingresso finché resta aperto: si scrive dopo la partenza, poi si chiude (REQ-365).
    let mut c = if cfg!(windows) { Command::new("findstr") } else { Command::new("cat") };
    if cfg!(windows) {
        c.arg("^");
    }
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = Cancel::default();
    let mut out = Vec::new();
    let status = session(c, &cancel, |mut w| {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            w.write_all(b"b\na\n").unwrap();
        });
    }, |_| {}, |err, bytes| if !err { out.extend_from_slice(bytes) });
    assert!(status.unwrap().success());
    assert_eq!(String::from_utf8_lossy(&out).split_whitespace().collect::<Vec<_>>(), ["b", "a"]);
}

/// REQ-371: con i processi tenuti la fine del comando principale non li libera: si fermano tutti, anche quelli rimasti.
#[cfg(windows)]
#[test]
fn a_held_tree_is_stopped_when_the_command_ends() {
    let dir = crate::testgit::temp("tenuto");
    let (name, exe) = own_cmd(&dir, "tenuto");
    let mut c = Command::new("cmd");
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg(format!("/c start /b {} /c \"ping -n 30 127.0.0.1 >nul\"& echo fatto", exe.display()));
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = Cancel::default();
    cancel.hold();
    let status = stream(c, &cancel, |_| {}, |_, _| {});
    thread::sleep(Duration::from_millis(300));
    let left = alive(&name);
    kill_all(&name);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(status.unwrap().success() && !cancel.cancelled());
    assert!(left.is_empty(), "processo rimasto dopo la fine del comando tenuto: {left:?}");
}

/// REQ-371 su Linux: lo stesso con il gruppo del comando.
#[cfg(unix)]
#[test]
fn a_held_tree_is_stopped_when_the_command_ends() {
    let mut c = Command::new("sh");
    c.args(["-c", "sleep 30 & echo $!"]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = Cancel::default();
    cancel.hold();
    let mut pid = 0;
    let status = stream(c, &cancel, |_| {}, |l, _| pid = l.trim().parse().unwrap_or(pid));
    assert!(status.unwrap().success() && pid > 0);
    let dead = || std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |s| s.contains(") Z "));
    let until = Instant::now() + Duration::from_secs(4);
    while !dead() && Instant::now() < until {
        thread::sleep(Duration::from_millis(100));
    }
    // SAFETY: se il processo è rimasto lo si ferma, per non lasciarlo dopo la prova.
    if !dead() {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    assert!(dead(), "processo rimasto dopo la fine del comando tenuto");
}

/// Un processo seguito si apre solo con un numero valido e si ferma solo se è ancora lui.
#[test]
fn a_watched_process_needs_a_valid_number() {
    assert!(Watched::open(0).is_none());
    #[cfg(unix)]
    assert!(Watched::open(u32::MAX).is_none());
    let mut c = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
    if cfg!(windows) {
        c.args(["-n", "30", "127.0.0.1"]);
    } else {
        c.arg("30");
    }
    let mut child = c.stdout(Stdio::null()).spawn().unwrap();
    let w = Watched::open(child.id()).expect("processo vivo non aperto");
    w.kill();
    let status = child.wait().unwrap();
    assert!(!status.success());
    // Già terminato e raccolto: fermarlo di nuovo non raggiunge nessuno.
    w.kill();
}
