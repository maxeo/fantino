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
    (unsafe { libc::kill(-group, 0) == 0 }) || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// Prima la richiesta di fermarsi, poi l'arresto dopo `GRACE`, al gruppo intero finché esiste. Per Git e, nelle prove
/// dove il guardiano non c'è, per la compilazione.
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

/// Solo il guardiano ha il diritto di inviare segnali al proprio gruppo.
pub enum Tree {
    Direct(i32),
    #[cfg(target_os = "linux")]
    Guard(std::sync::Arc<super::guard::Link>),
}

impl Tree {
    pub fn attach(child: &mut Child, _bound: bool) -> io::Result<Tree> {
        Ok(Tree::Direct(child.id() as i32))
    }

    pub fn mark_finished(&self) {}

    pub fn kill(&self) {
        match self {
            #[cfg(target_os = "linux")]
            Tree::Guard(link) => link.stop(),
            Tree::Direct(group) => { let _ = stop_group(*group); }
        }
    }
}

/// Su Linux le letture finiscono quando si chiudono i canali, cioè quando terminano i processi che li tengono.
pub fn interrupt_read(_reader: &JoinHandle<()>, _pipe: Option<&std::fs::File>) {}

/// Copia del descrittore del canale, per guardarci dentro; niente se il sistema la rifiuta.
pub fn watch(p: &impl std::os::fd::AsFd) -> Option<std::fs::File> {
    p.as_fd().try_clone_to_owned().ok().map(Into::into)
}

/// Byte nel canale, non ancora letti.
pub fn available(pipe: &std::fs::File) -> u64 {
    use std::os::fd::AsRawFd;
    let mut n: libc::c_int = 0;
    // SAFETY: descrittore valido finché esiste `pipe`; FIONREAD scrive solo il numero di byte disponibili.
    if unsafe { libc::ioctl(pipe.as_raw_fd(), libc::FIONREAD, &mut n) } == 0 { n.max(0) as u64 } else { 0 }
}
