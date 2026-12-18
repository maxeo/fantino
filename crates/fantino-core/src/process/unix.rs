//! Processi su Linux: il comando sta in un gruppo di processi a sé, che si ferma tutto insieme.
use std::{
    io,
    os::unix::process::CommandExt,
    process::{Child, Command},
    thread::{self, JoinHandle},
    time::Duration,
};

const TERM: i32 = libc::SIGTERM;
const KILL: i32 = libc::SIGKILL;
/// Tempo lasciato ai processi per fermarsi da soli, per esempio a Git per togliere i suoi file `.lock`.
const GRACE: Duration = Duration::from_secs(2);

pub fn start(c: &mut Command, group: bool, bound: bool) -> io::Result<Child> {
    if group {
        // Un gruppo di processi a sé: si interrompe tutto insieme.
        c.process_group(0);
    }
    if bound {
        // Senza guardiano (nelle prove) il comando riceve almeno SIGKILL quando termina il thread che l'ha avviato.
        die_with_parent(c);
    }
    c.spawn()
}

/// Il processo riceve SIGKILL quando termina il thread che l'ha avviato; se il sistema lo rifiuta, non parte.
pub fn die_with_parent(c: &mut Command) {
    #[cfg(target_os = "linux")]
    // SAFETY: tra fork ed exec si chiamano solo prctl e la lettura di errno, che non allocano.
    unsafe {
        c.pre_exec(|| {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = c;
}

/// Il gruppo esiste ancora, cioè ha almeno un processo: solo allora il suo numero non può essere stato riusato.
pub fn exists(group: i32) -> bool {
    // SAFETY: il segnale 0 controlla soltanto.
    unsafe { libc::kill(-group, 0) == 0 } || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// Prima la richiesta di fermarsi, poi l'arresto dopo `GRACE`, al gruppo intero finché esiste.
pub fn stop_group(group: i32) -> Option<JoinHandle<()>> {
    if !exists(group) {
        return None;
    }
    // SAFETY: segnale al gruppo creato per questo comando, che esiste ancora.
    unsafe { libc::kill(-group, TERM) };
    Some(thread::spawn(move || {
        thread::sleep(GRACE);
        if exists(group) {
            // SAFETY: come sopra.
            unsafe { libc::kill(-group, KILL) };
        }
    }))
}

/// Il comando e i processi che avvia: il gruppo che ha come numero quello del comando.
pub struct Tree {
    group: i32,
}

impl Tree {
    pub fn attach(child: &mut Child, _bound: bool) -> io::Result<Tree> {
        Ok(Tree { group: child.id() as i32 })
    }

    pub fn mark_finished(&self) {}

    /// Ferma il gruppo anche se il processo principale è già terminato: restano i processi che ha avviato (REQ-339).
    /// Il ciclo di arresto tiene il numero del gruppo fino alla fine.
    pub fn kill(&self) {
        let _ = stop_group(self.group);
    }
}

/// Su Linux le letture finiscono quando si chiudono i canali, cioè quando terminano i processi che li tengono.
pub fn interrupt_read(_reader: &JoinHandle<()>) {}
