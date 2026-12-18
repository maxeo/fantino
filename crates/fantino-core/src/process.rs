//! Comandi Git avviati per le operazioni (REQ-190): senza finestre di console, senza le variabili di un Git che
//! avesse lanciato Fantino, e interrompibili insieme a tutti i processi che avviano (REQ-247). Anche la compilazione
//! (REQ-339) passa da qui.
use std::{
    ffi::OsString,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, Instant},
};

/// Variabili aggiunte ai comandi, per esempio per le richieste di password o per le prove.
pub type Env = Vec<(String, OsString)>;

/// Legano Git a un'altra repository o a un altro indice: valgono solo per chi le ha impostate.
const INHERITED: [&str; 6] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"];

/// `git -C root` con le variabili `env`.
pub fn command(root: &Path, env: &Env) -> Command {
    let mut c = Command::new("git");
    for v in INHERITED {
        c.env_remove(v);
    }
    c.envs(env.iter().map(|(k, v)| (k, v)));
    c.arg("-C").arg(root);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

pub struct Output {
    pub ok: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Output {
    /// Tutto il testo scritto dal comando, come in un terminale: è quello di «Dettagli» (REQ-193).
    pub fn text(&self) -> String {
        let mut t = String::from_utf8_lossy(&self.stderr).into_owned();
        let out = String::from_utf8_lossy(&self.stdout);
        if !out.trim().is_empty() {
            if !t.is_empty() && !t.ends_with('\n') {
                t.push('\n');
            }
            t.push_str(&out);
        }
        t.trim_end().to_string()
    }
}

/// Interruzione di un'operazione in corso, chiesta da un altro thread.
#[derive(Default)]
pub struct Cancel {
    asked: AtomicBool,
    tree: Mutex<Option<Tree>>,
}

impl Cancel {
    /// Ferma il comando in corso e tutti i suoi figli; quelli successivi non partono.
    pub fn cancel(&self) {
        self.asked.store(true, Ordering::SeqCst);
        if let Some(t) = self.tree.lock().unwrap().as_ref() {
            t.kill();
        }
    }

    pub fn cancelled(&self) -> bool {
        self.asked.load(Ordering::SeqCst)
    }
}

/// Esegue il comando; `line` riceve una per una le righe di stderr, per esempio l'avanzamento.
pub fn run(c: Command, input: Option<&[u8]>, cancel: Option<&Cancel>, mut line: impl FnMut(&str)) -> std::io::Result<Output> {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut start = 0;
    let status = drive(c, input, cancel, false, |err, bytes| {
        if !err {
            return stdout.extend(bytes);
        }
        stderr.extend(bytes);
        while let Some(n) = stderr[start..].iter().position(|b| matches!(b, b'\n' | b'\r')) {
            line(&String::from_utf8_lossy(&stderr[start..start + n]));
            start += n + 1;
        }
    })?;
    Ok(Output { ok: status.success(), stdout, stderr })
}

/// Comando lungo legato a Fantino, per la compilazione (REQ-320, REQ-339): se Fantino termina in modo improvviso
/// termina anche lui con i processi che ha avviato. `line` riceve man mano le righe di stdout (`false`) e di stderr
/// (`true`), senza il ritorno a capo.
pub fn stream(c: Command, cancel: &Cancel, mut line: impl FnMut(&str, bool)) -> std::io::Result<std::process::ExitStatus> {
    let mut parts = [Vec::new(), Vec::new()];
    let mut emit = |bytes: &[u8], err: bool| {
        let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
        line(&String::from_utf8_lossy(bytes), err);
    };
    let status = drive(c, None, Some(cancel), true, |err, bytes| {
        let part = &mut parts[usize::from(err)];
        part.extend(bytes);
        let mut start = 0;
        while let Some(n) = part[start..].iter().position(|b| *b == b'\n') {
            emit(&part[start..start + n], err);
            start += n + 1;
        }
        part.drain(..start);
    })?;
    for (i, part) in parts.iter().enumerate() {
        if !part.is_empty() {
            emit(part, i == 1);
        }
    }
    Ok(status)
}

/// Avvia il comando e passa a `data` i byte di stdout (`false`) e di stderr (`true`) appena arrivano. `bound`: il
/// comando termina con Fantino.
fn drive(mut c: Command, input: Option<&[u8]>, cancel: Option<&Cancel>, bound: bool, mut data: impl FnMut(bool, &[u8])) -> std::io::Result<std::process::ExitStatus> {
    if input.is_some() {
        c.stdin(Stdio::piped());
    }
    if cancel.is_some_and(Cancel::cancelled) {
        return Err(std::io::ErrorKind::Interrupted.into());
    }
    let mut child = start(&mut c, cancel.is_some(), bound)?;
    let tree = cancel.map(|k| {
        let t = Tree::attach(&child, bound);
        let finished = t.finished.clone();
        *k.tree.lock().unwrap() = Some(t);
        // Chiesta mentre partiva: il processo esiste solo adesso.
        if k.cancelled() {
            k.tree.lock().unwrap().as_ref().unwrap().kill();
        }
        finished
    });
    // Si scrive in un altro thread: con molto testo git risponde prima di aver letto tutto.
    if let (Some(bytes), Some(mut stdin)) = (input.map(<[u8]>::to_vec), child.stdin.take()) {
        thread::spawn(move || { let _ = stdin.write_all(&bytes); });
    }
    // Un processo lasciato in esecuzione da un hook, o un server della compilazione, può ereditare i canali del comando.
    // Attendiamo il comando, poi solo i dati già in transito, senza aspettare quel processo.
    enum Event {
        Data(bool, Vec<u8>),
        End(std::io::Result<std::process::ExitStatus>),
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let read = |mut pipe: Box<dyn Read + Send>, err| {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut buf = [0; 16384];
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => if tx.send(Event::Data(err, buf[..n].to_vec())).is_err() { break; },
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
    };
    read(Box::new(child.stdout.take().unwrap()), false);
    read(Box::new(child.stderr.take().unwrap()), true);
    thread::spawn(move || {
        let status = child.wait();
        if let Some(f) = tree { f.store(true, Ordering::SeqCst); }
        let _ = tx.send(Event::End(status));
    });
    // Dopo la fine del comando basta un secondo senza dati per smettere, e comunque dieci in tutto.
    const QUIET: Duration = Duration::from_secs(1);
    const LAST: Duration = Duration::from_secs(10);
    let mut end: Option<(std::io::Result<std::process::ExitStatus>, Instant)> = None;
    loop {
        let event = match &end {
            Some((_, at)) if at.elapsed() >= LAST => break,
            Some(_) => rx.recv_timeout(QUIET).ok(),
            None => rx.recv().ok(),
        };
        match event {
            Some(Event::End(status)) => {
                if let Some(k) = cancel { *k.tree.lock().unwrap() = None; }
                end = Some((status, Instant::now()));
            }
            Some(Event::Data(err, bytes)) => data(err, &bytes),
            None => break,
        }
    }
    end.ok_or_else(|| std::io::Error::other("Attesa del comando interrotta"))?.0
}

pub(crate) fn spawn(c: &mut Command, cancel: Option<&Cancel>) -> std::io::Result<std::process::Child> {
    start(c, cancel.is_some(), false)
}

#[cfg(windows)]
fn start(c: &mut Command, group: bool, _bound: bool) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
    // Sospeso finché non è nel gruppo da interrompere: così ci finiscono anche i processi che avvia subito.
    c.creation_flags(CREATE_NO_WINDOW | if group { CREATE_SUSPENDED } else { 0 });
    c.spawn()
}

#[cfg(unix)]
fn start(c: &mut Command, group: bool, bound: bool) -> std::io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    if group {
        // Un gruppo di processi a sé: si interrompe tutto insieme.
        c.process_group(0);
    }
    #[cfg(target_os = "linux")]
    if bound {
        // SAFETY: tra fork ed exec si chiama solo prctl, che non alloca. Il comando riceve SIGKILL quando termina il thread
        // che l'ha avviato, cioè quello che ne attende la fine, anche se Fantino termina in modo improvviso.
        unsafe {
            c.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = bound;
    c.spawn()
}

/// Processo avviato e quelli che avvia: un Job Object su Windows, un gruppo di processi su Linux.
struct Tree {
    #[cfg(windows)]
    job: usize,
    /// Il job termina i suoi processi quando si chiude la sua maniglia, anche alla fine improvvisa di Fantino.
    #[cfg(windows)]
    bound: bool,
    #[cfg(windows)]
    pid: u32,
    #[cfg(unix)]
    group: i32,
    /// Il processo è terminato: non si manda più nulla al suo gruppo, il cui numero può essere riusato.
    finished: Arc<AtomicBool>,
}

#[cfg(windows)]
impl Tree {
    fn attach(child: &std::process::Child, bound: bool) -> Tree {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE};
        // SAFETY: parametri nulli validi; la maniglia del job si chiude in Drop.
        let mut job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if bound && !job.is_null() {
            limit(job as usize, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
        }
        // SAFETY: maniglie valide del job e del processo appena creato.
        if !job.is_null() && unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) } == 0 {
            unsafe { windows_sys::Win32::Foundation::CloseHandle(job) };
            job = std::ptr::null_mut();
        }
        resume(child.id());
        Tree { job: job as usize, bound, pid: child.id(), finished: Arc::default() }
    }

    fn kill(&self) {
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::{JobObjects::TerminateJobObject, Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess}},
        };
        if self.finished.load(Ordering::SeqCst) {
            return;
        }
        // SAFETY: maniglia del job valida finché esiste `self`.
        if self.job != 0 && unsafe { TerminateJobObject(self.job as _, 1) } != 0 {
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

#[cfg(windows)]
impl Drop for Tree {
    fn drop(&mut self) {
        if self.job != 0 {
            // Alla fine normale i processi rimasti, come i server che il .NET SDK tiene aperti di proposito, continuano.
            if self.bound {
                limit(self.job, 0);
            }
            // SAFETY: maniglia valida, chiusa una volta sola. I processi rimasti, per esempio una manutenzione automatica
            // di Git, continuano: si fermano solo con `kill`.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(self.job as _) };
        }
    }
}

/// Imposta i limiti `flags` del job.
#[cfg(windows)]
fn limit(job: usize, flags: u32) {
    use windows_sys::Win32::System::JobObjects::{JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject};
    // SAFETY: struttura azzerata valida, della dimensione dichiarata; maniglia del job valida.
    unsafe {
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = flags;
        SetInformationJobObject(job as _, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
    }
}

/// Fa partire i thread del processo creato sospeso.
#[cfg(windows)]
fn resume(pid: u32) {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next},
            Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME},
        },
    };
    // SAFETY: istantanea dei thread chiusa alla fine; ogni thread aperto si chiude subito.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut te: THREADENTRY32 = std::mem::zeroed();
        te.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut te) != 0;
        while more {
            if te.th32OwnerProcessID == pid {
                let t = OpenThread(THREAD_SUSPEND_RESUME, 0, te.th32ThreadID);
                if !t.is_null() {
                    ResumeThread(t);
                    CloseHandle(t);
                }
            }
            more = Thread32Next(snap, &mut te) != 0;
        }
        CloseHandle(snap);
    }
}

#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[cfg(unix)]
impl Tree {
    fn attach(child: &std::process::Child, _bound: bool) -> Tree {
        Tree { group: child.id() as i32, finished: Arc::default() }
    }

    /// Prima la richiesta di fermarsi, che lascia a Git il tempo di togliere i suoi file `.lock`, poi l'arresto.
    fn kill(&self) {
        const TERM: i32 = 15;
        const KILL: i32 = 9;
        if self.finished.load(Ordering::SeqCst) {
            return;
        }
        // SAFETY: segnale al gruppo creato per questo comando.
        unsafe { kill(-self.group, TERM) };
        let (group, finished) = (self.group, self.finished.clone());
        thread::spawn(move || {
            thread::sleep(std::time::Duration::from_secs(2));
            if !finished.load(Ordering::SeqCst) {
                // SAFETY: il gruppo esiste ancora, perché il processo principale non è terminato.
                unsafe { kill(-group, KILL) };
            }
        });
    }
}
