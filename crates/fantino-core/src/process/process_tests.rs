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

/// Il processo con il nome `name` è ancora in esecuzione.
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
    let _ = stream(c, &cancel, |l, _| {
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
    let _ = stream(c, &cancel, |l, _| {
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
    let result = stream(c, &Cancel::default(), |_, _| {});
    REFUSE_JOB.set(false);
    let error = result.expect_err("la compilazione non doveva partire").to_string();
    assert!(error.starts_with("Impossibile controllare i processi della compilazione: "), "{error}");
    thread::sleep(Duration::from_millis(300));
    assert!(!marker.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
