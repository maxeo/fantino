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

    /// Fine normale: il guardiano esce senza fermare i processi rimasti, se non l'ha già fatto.
    pub fn release(&self) {
        #[cfg(target_os = "linux")]
        if let Tree::Guard(link) = self {
            super::guard::accept(link);
        }
    }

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

/// Processo avviato da un altro, per esempio l'app avviata dal debugger (REQ-371). Con un pidfd aperto subito il numero
/// non può essere riusato; senza, il processo si riconosce dall'istante di avvio letto all'apertura.
pub struct Watched {
    pid: i32,
    fd: Option<std::os::fd::OwnedFd>,
    start: Option<u64>,
}

impl Watched {
    /// Niente per un numero nullo o fuori dall'intervallo dei processi, o se non si può riconoscere il processo.
    pub fn open(pid: u32) -> Option<Watched> {
        let pid = libc::pid_t::try_from(pid).ok().filter(|p| *p > 0)?;
        #[cfg(target_os = "linux")]
        // SAFETY: chiamata di sistema senza puntatori; il descrittore restituito è nostro.
        let fd = unsafe {
            use std::os::fd::FromRawFd;
            let fd = libc::syscall(libc::SYS_pidfd_open, pid, 0) as i32;
            (fd >= 0).then(|| std::os::fd::OwnedFd::from_raw_fd(fd))
        };
        #[cfg(not(target_os = "linux"))]
        let fd = None;
        let start = started_at(pid);
        (fd.is_some() || start.is_some()).then_some(Watched { pid, fd, start })
    }

    pub fn kill(&self) {
        // Con il pidfd il segnale raggiunge solo quel processo: se è già terminato non va a nessun altro.
        #[cfg(target_os = "linux")]
        if let Some(fd) = &self.fd {
            use std::os::fd::AsRawFd;
            // SAFETY: segnale al processo del pidfd; il puntatore nullo è ammesso.
            unsafe { libc::syscall(libc::SYS_pidfd_send_signal, fd.as_raw_fd(), KILL, std::ptr::null::<libc::siginfo_t>(), 0) };
            return;
        }
        if self.start.is_some() && started_at(self.pid) == self.start {
            // SAFETY: segnale al numero che è ancora lo stesso processo, con lo stesso istante di avvio.
            unsafe { libc::kill(self.pid, KILL) };
        }
    }
}

/// Istante di avvio del processo vivo `pid`, che lo distingue da un processo nuovo con lo stesso numero.
fn started_at(pid: libc::pid_t) -> Option<u64> {
    #[cfg(target_os = "linux")]
    return super::guard::read(pid).filter(|p| !p.zombie).map(|p| p.start);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}
