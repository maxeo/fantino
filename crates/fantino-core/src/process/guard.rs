//! Guardiano della compilazione su Linux (REQ-320). `PR_SET_PDEATHSIG` vale solo per il figlio diretto: i processi che
//! avvia `dotnet` resterebbero vivi se Fantino terminasse in modo improvviso. Il comando parte quindi attraverso lo
//! stesso eseguibile di Fantino in una modalità nascosta: il guardiano è il primo processo di un gruppo nuovo, avvia il
//! comando nel gruppo e legge il proprio stdin, collegato a Fantino. Quando lo stdin si chiude, cioè quando Fantino
//! termina, ferma il gruppo con SIGTERM e poi SIGKILL.
use std::{
    ffi::OsString,
    io::Read,
    os::unix::process::ExitStatusExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::OnceLock,
    thread,
};

/// Primo argomento del Fantino avviato come guardiano.
const FLAG: &str = "--build-guard";

/// Eseguibile di Fantino, da usare come guardiano. Nelle prove non c'è: il comando parte direttamente.
static EXE: OnceLock<PathBuf> = OnceLock::new();

/// Da chiamare all'inizio del programma: se Fantino è stato avviato come guardiano esegue il comando e dà il codice di
/// uscita; altrimenti ricorda l'eseguibile per le compilazioni.
pub fn init() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != FLAG) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = EXE.set(exe);
        }
        return None;
    }
    let Some(program) = args.next() else { return Some(2) };
    Some(guard(program, args.collect()))
}

/// Trasforma `c` nel guardiano che avvia `c`, con la stessa cartella e le stesse variabili; falso senza guardiano.
pub(super) fn wrap(c: &mut Command) -> bool {
    let Some(exe) = EXE.get() else { return false };
    let mut g = Command::new(exe);
    g.arg(FLAG).arg(c.get_program()).args(c.get_args());
    if let Some(dir) = c.get_current_dir() {
        g.current_dir(dir);
    }
    for (k, v) in c.get_envs() {
        match v {
            Some(v) => g.env(k, v),
            None => g.env_remove(k),
        };
    }
    g.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    *c = g;
    true
}

/// Il guardiano: avvia il comando, ne dà il codice di uscita e ferma il gruppo se Fantino termina prima.
fn guard(program: OsString, args: Vec<OsString>) -> i32 {
    // SAFETY: chiamata senza parametri pericolosi. Fantino crea già il gruppo all'avvio; qui serve se mancasse.
    unsafe { libc::setpgid(0, 0) };
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null());
    // Se il guardiano stesso viene ucciso, il comando non resta senza controllo.
    super::sys::die_with_parent(&mut c);
    let mut child = match c.spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("Impossibile avviare la compilazione: {}", crate::document::message(&e));
            return 127;
        }
    };
    // SAFETY: nessun parametro.
    let group = unsafe { libc::getpgrp() };
    // Il guardiano ignora SIGTERM, che va al gruppo con «Ferma»: resta per dare il codice di uscita del comando, o fino a
    // SIGKILL. Il comando è già partito e non eredita questa scelta.
    // SAFETY: cambia solo la gestione del segnale in questo processo.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    thread::spawn(move || {
        let mut buf = [0u8; 64];
        let mut stdin = std::io::stdin();
        loop {
            match stdin.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        // Fantino è terminato: si ferma tutto il gruppo, guardiano compreso.
        if let Some(stopping) = super::sys::stop_group(group) {
            let _ = stopping.join();
        }
        std::process::exit(1);
    });
    match child.wait() {
        Ok(s) => s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
        Err(_) => 1,
    }
}
