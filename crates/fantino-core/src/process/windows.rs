//! Processi su Windows: un Job Object raccoglie il comando e tutti i processi che avvia.
use std::{
    io,
    os::windows::io::AsRawHandle,
    process::{Child, Command},
    sync::atomic::{AtomicBool, Ordering},
    thread::JoinHandle,
};
use windows_sys::Win32::Foundation::CloseHandle;

#[cfg(test)]
thread_local! {
    /// Nelle prove: il job rifiuta il processo, come quando Windows non lo permette.
    pub(crate) static REFUSE_JOB: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn start(c: &mut Command, group: bool, _bound: bool) -> io::Result<Child> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
    // Sospeso finché non è nel gruppo da interrompere: così ci finiscono anche i processi che avvia subito.
    c.creation_flags(CREATE_NO_WINDOW | if group { CREATE_SUSPENDED } else { 0 });
    c.spawn()
}

/// Il comando e i processi che avvia.
pub struct Tree {
    job: usize,
    /// Il job termina i suoi processi quando si chiude la sua maniglia, anche alla fine improvvisa di Fantino.
    bound: bool,
    pid: u32,
    /// Il processo principale è terminato: senza job non si cerca più il suo numero, che può essere riusato.
    finished: AtomicBool,
}

impl Tree {
    /// Mette nel job il processo creato sospeso e lo fa partire. Per la compilazione un processo fuori dal job non deve
    /// partire: lo si termina finché è sospeso e la compilazione fallisce (REQ-320, REQ-339).
    pub fn attach(child: &mut Child, bound: bool) -> io::Result<Tree> {
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE};
        // SAFETY: parametri nulli validi; la maniglia del job si chiude in Drop o qui sotto.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) } as usize;
        let joined = (|| {
            if job == 0 {
                return Err(io::Error::last_os_error());
            }
            if bound {
                limit(job, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE)?;
            }
            #[cfg(test)]
            if REFUSE_JOB.get() {
                return Err(io::Error::from_raw_os_error(5));
            }
            // SAFETY: maniglie valide del job e del processo appena creato.
            if unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        })();
        let fail = |child: &mut Child, job: usize, e: io::Error| {
            let _ = child.kill();
            let _ = child.wait();
            if job != 0 {
                // SAFETY: maniglia valida, non più usata.
                unsafe { CloseHandle(job as _) };
            }
            let what = if bound { "Impossibile controllare i processi della compilazione" } else { "Impossibile avviare il comando" };
            io::Error::other(format!("{what}: {}", crate::document::message(&e)))
        };
        let job = match joined {
            Ok(()) => job,
            Err(e) if bound => return Err(fail(child, job, e)),
            // Per i comandi Git basta poter fermare il processo principale.
            Err(_) => {
                if job != 0 {
                    // SAFETY: maniglia valida, non più usata.
                    unsafe { CloseHandle(job as _) };
                }
                0
            }
        };
        if let Err(e) = resume(child.id()) {
            return Err(fail(child, job, e));
        }
        Ok(Tree { job, bound, pid: child.id(), finished: AtomicBool::new(false) })
    }

    pub fn mark_finished(&self) {
        self.finished.store(true, Ordering::SeqCst);
    }

    /// Fine normale: il job si lascia con `Drop`.
    pub fn release(&self) {}

    /// Termina tutti i processi del job, anche quelli rimasti dopo la fine del comando.
    pub fn kill(&self) {
        use windows_sys::Win32::System::{JobObjects::TerminateJobObject, Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess}};
        // SAFETY: maniglia del job valida finché esiste `self`.
        if self.job != 0 && unsafe { TerminateJobObject(self.job as _, 1) } != 0 {
            return;
        }
        if self.finished.load(Ordering::SeqCst) {
            return;
        }
        // Senza job si ferma almeno il processo principale.
        // SAFETY: si apre il processo solo per terminarlo e si chiude subito la maniglia.
        unsafe {
            let p = OpenProcess(PROCESS_TERMINATE, 0, self.pid);
            if !p.is_null() {
                TerminateProcess(p, 1);
                CloseHandle(p);
            }
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if self.job != 0 {
            // Alla fine normale i processi rimasti, come i server che il .NET SDK tiene aperti di proposito, continuano.
            if self.bound {
                let _ = limit(self.job, 0);
            }
            // SAFETY: maniglia valida, chiusa una volta sola. I processi rimasti, per esempio una manutenzione automatica
            // di Git, continuano: si fermano solo con `kill`.
            unsafe { CloseHandle(self.job as _) };
        }
    }
}

/// Imposta i limiti `flags` del job.
fn limit(job: usize, flags: u32) -> io::Result<()> {
    use windows_sys::Win32::System::JobObjects::{JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
    // SAFETY: struttura azzerata valida, della dimensione dichiarata; maniglia del job valida.
    let ok = unsafe {
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = flags;
        SetInformationJobObject(job as _, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32)
    };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// Fa partire i thread del processo creato sospeso; errore se non ne parte nessuno.
fn resume(pid: u32) -> io::Result<()> {
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next},
            Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME},
        },
    };
    // SAFETY: istantanea dei thread chiusa alla fine; ogni thread aperto si chiude subito.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut te: THREADENTRY32 = std::mem::zeroed();
        te.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut te) != 0;
        let (mut resumed, mut error) = (false, None);
        while more {
            if te.th32OwnerProcessID == pid {
                let t = OpenThread(THREAD_SUSPEND_RESUME, 0, te.th32ThreadID);
                if t.is_null() || ResumeThread(t) == u32::MAX {
                    error = Some(io::Error::last_os_error());
                } else {
                    resumed = true;
                }
                if !t.is_null() {
                    CloseHandle(t);
                }
            }
            more = Thread32Next(snap, &mut te) != 0;
        }
        CloseHandle(snap);
        if resumed { Ok(()) } else { Err(error.unwrap_or_else(|| io::Error::other("nessun thread da avviare"))) }
    }
}

/// Interrompe la lettura bloccata nel thread `reader`, se ce n'è una. Rust apre i canali in modo asincrono e li legge
/// aspettando il completamento: oltre alla lettura sincrona del thread si annullano le operazioni in corso sul canale,
/// attraverso la copia della maniglia `pipe`.
pub fn interrupt_read(reader: &JoinHandle<()>, pipe: Option<&std::fs::File>) {
    use windows_sys::Win32::System::IO::{CancelIoEx, CancelSynchronousIo};
    // SAFETY: maniglia valida del thread, che esiste finché esiste il JoinHandle; quella del canale finché esiste `pipe`.
    unsafe {
        CancelSynchronousIo(reader.as_raw_handle());
        if let Some(pipe) = pipe {
            CancelIoEx(pipe.as_raw_handle(), std::ptr::null());
        }
    }
}

/// Copia della maniglia del canale, per guardarci dentro e interromperne la lettura; niente se il sistema la rifiuta.
pub fn watch(p: &impl std::os::windows::io::AsHandle) -> Option<std::fs::File> {
    p.as_handle().try_clone_to_owned().ok().map(Into::into)
}

/// Byte nel canale, non ancora letti.
pub fn available(pipe: &std::fs::File) -> u64 {
    let mut n = 0u32;
    // SAFETY: maniglia valida del canale finché esiste `pipe`; si chiede solo quanti byte contiene.
    let ok = unsafe { windows_sys::Win32::System::Pipes::PeekNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut n, std::ptr::null_mut()) };
    if ok != 0 { n.into() } else { 0 }
}

/// Processo avviato da un altro, per esempio l'app avviata dal debugger (REQ-371): la maniglia aperta subito garantisce
/// che il numero non sia riusato e permette di fermarlo.
pub struct Watched(usize);

impl Watched {
    pub fn open(pid: u32) -> Option<Watched> {
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE};
        if pid == 0 {
            return None;
        }
        // SAFETY: si apre una maniglia, chiusa in Drop.
        let h = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
        (!h.is_null()).then_some(Watched(h as usize))
    }

    pub fn kill(&self) {
        use windows_sys::Win32::System::Threading::TerminateProcess;
        // SAFETY: maniglia valida finché esiste `self`.
        unsafe { TerminateProcess(self.0 as _, 1) };
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        // SAFETY: maniglia valida, chiusa una volta sola.
        unsafe { CloseHandle(self.0 as _) };
    }
}
