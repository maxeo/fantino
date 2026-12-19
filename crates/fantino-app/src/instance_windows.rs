//! Canale tra i lanci su Windows: una named pipe che accetta solo l'utente che l'ha creata. È nei due sensi: i
//! comandi degli agenti ricevono una risposta (REQ-373).
use std::{
    io,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, Ordering}, mpsc::Sender},
    thread,
    time::{Duration, Instant},
};
use super::{Asked, Message, Ticket};
use fantino_core::agents::{peer::is_fantino, wire};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, GetLastError,
        HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    },
    Security::{
        Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        EqualSid, GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_READ_ATTRIBUTES, FlushFileBuffers, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
        SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
    },
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
            PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, PeekNamedPipe, WaitNamedPipeW,
        },
        IO::CancelSynchronousIo,
        Threading::{
            GetCurrentProcess, GetCurrentThreadId, OpenProcess, OpenProcessToken, OpenThread, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW, THREAD_TERMINATE,
        },
    },
    UI::WindowsAndMessaging::AllowSetForegroundWindow,
};

/// Nome della pipe, terminato da zero.
pub type Name = Vec<u16>;

/// Spazio nella pipe: un messaggio intero ci sta sempre, così chi scrive non aspetta chi legge.
const BUFFER: u32 = 2 * super::MAX_MESSAGE as u32;

pub fn name(_data: &Path, key: &str) -> Name {
    std::ffi::OsStr::new(&format!(r"\\.\pipe\fantino-{key}")).encode_wide().chain([0]).collect()
}

/// Maniglia di Windows chiusa all'uscita.
struct Handle(HANDLE);
// SAFETY: una maniglia di Windows si può usare da qualunque thread.
unsafe impl Send for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: la maniglia è valida e nessun altro la chiude.
        unsafe { CloseHandle(self.0) };
    }
}

/// Utente di un processo: il contenuto di TOKEN_USER, allineato.
fn token_user(process: HANDLE) -> Option<Vec<u64>> {
    let mut token = null_mut();
    // SAFETY: parametri validi; la maniglia del token si chiude con `Handle`.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = Handle(token);
    let mut len = 0;
    // SAFETY: la prima chiamata chiede solo la lunghezza.
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: il buffer è lungo almeno `len` byte e allineato per TOKEN_USER.
    let ok = unsafe { GetTokenInformation(token.0, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) } != 0;
    ok.then_some(buf)
}

fn sid(user: &[u64]) -> *mut core::ffi::c_void {
    // SAFETY: `user` viene da GetTokenInformation(TokenUser).
    unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid }
}

/// Descrittore che dà accesso solo all'utente corrente; resta per tutta la vita del processo.
pub(crate) fn only_me() -> Option<PSECURITY_DESCRIPTOR> {
    let me = token_user(unsafe { GetCurrentProcess() })?;
    let mut text = null_mut();
    // SAFETY: il SID è valido; la stringa si libera con LocalFree.
    if unsafe { ConvertSidToStringSidW(sid(&me), &mut text) } == 0 {
        return None;
    }
    // SAFETY: `text` è una stringa terminata da zero scritta dal sistema.
    let sid_text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, (0..).take_while(|&i| *text.add(i) != 0).count()) });
    unsafe { LocalFree(text.cast()) };
    let sddl: Vec<u16> = format!("D:P(A;;GA;;;{sid_text})").encode_utf16().chain([0]).collect();
    let mut sd = null_mut();
    // SAFETY: SDDL terminato da zero; il descrittore non si libera mai.
    let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) } != 0;
    ok.then_some(sd)
}

fn create(name: &Name, sd: PSECURITY_DESCRIPTOR, first: bool) -> Option<Handle> {
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
    let mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
    // SAFETY: nome terminato da zero e attributi validi per la durata della chiamata.
    let h = unsafe {
        CreateNamedPipeW(name.as_ptr(), mode, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, BUFFER, BUFFER, 0, &sa)
    };
    (h != INVALID_HANDLE_VALUE).then(|| Handle(h))
}

/// Interrompe le letture e le scritture bloccanti di questo thread alla scadenza, o prima con `fire`: chi non legge o
/// non scrive non trattiene per sempre il thread e la pipe.
struct Watchdog {
    state: Arc<(Mutex<(bool, Instant)>, Condvar)>,
    fired: Arc<AtomicBool>,
}

impl Watchdog {
    fn new(at: Instant) -> Watchdog {
        let state = Arc::new((Mutex::new((false, at)), Condvar::new()));
        let fired = Arc::new(AtomicBool::new(false));
        // SAFETY: si chiede la maniglia del thread corrente, solo per annullarne l'I/O.
        let thread = unsafe { OpenThread(THREAD_TERMINATE, 0, GetCurrentThreadId()) } as usize;
        let (s, f) = (state.clone(), fired.clone());
        thread::spawn(move || {
            let (lock, cv) = &*s;
            let mut g = lock.lock().unwrap();
            while !g.0 {
                let now = Instant::now();
                if now >= g.1 {
                    f.store(true, Ordering::SeqCst);
                    // SAFETY: maniglia valida del thread da interrompere; si ripete finché l'I/O non finisce.
                    unsafe { CancelSynchronousIo(thread as HANDLE) };
                    g = cv.wait_timeout(g, Duration::from_millis(50)).unwrap().0;
                } else {
                    let left = g.1 - now;
                    g = cv.wait_timeout(g, left).unwrap().0;
                }
            }
            if thread != 0 {
                // SAFETY: maniglia aperta sopra e non più usata.
                unsafe { CloseHandle(thread as HANDLE) };
            }
        });
        Watchdog { state, fired }
    }

    fn fired(&self) -> bool {
        self.fired.load(Ordering::SeqCst)
    }

    /// Funzione che interrompe subito, da un altro thread.
    fn trigger(&self) -> Box<dyn Fn() + Send> {
        let s = self.state.clone();
        Box::new(move || {
            s.0.lock().unwrap().1 = Instant::now();
            s.1.notify_all();
        })
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.state.0.lock().unwrap().0 = true;
        self.state.1.notify_all();
    }
}

/// Un collegamento accettato: si legge fino alla chiusura di chi scrive o fino alla scadenza.
struct Client(Handle, Instant, Option<Ticket>);
impl io::Read for Client {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n = 0;
        // Nessun altro legge da questa maniglia. Senza dati non si entra nella ReadFile bloccante.
        loop {
            let mut available = 0;
            // SAFETY: maniglia valida, si chiede solo il numero dei byte disponibili.
            if unsafe { PeekNamedPipe(self.0.0, null_mut(), 0, null_mut(), &mut available, null_mut()) } == 0 {
                let error = io::Error::last_os_error();
                return if error.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) { Ok(0) } else { Err(error) };
            }
            if available > 0 { break; }
            if Instant::now() >= self.1 {
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        // SAFETY: il buffer è valido per `buf.len()` byte.
        if unsafe { ReadFile(self.0.0, buf.as_mut_ptr(), buf.len().min(u32::MAX as usize) as u32, &mut n, null_mut()) } != 0 {
            return Ok(n as usize);
        }
        match unsafe { GetLastError() } {
            ERROR_BROKEN_PIPE => Ok(0),
            e => Err(io::Error::from_raw_os_error(e as i32)),
        }
    }
}
impl io::Write for Client {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _w = Watchdog::new(self.1);
        write_to(&self.0, buf)
    }
    /// Aspetta che chi ha chiesto abbia letto tutto, ma non oltre la scadenza: DisconnectNamedPipe butta ciò che resta.
    fn flush(&mut self) -> io::Result<()> {
        let _w = Watchdog::new(self.1);
        // SAFETY: maniglia valida della pipe.
        if unsafe { FlushFileBuffers(self.0.0) } == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
    }
}
impl super::Conn for Client {
    fn deadline(&mut self, at: Instant) {
        self.1 = at;
    }
    fn release(&mut self) {
        self.2 = None;
    }
    fn gone(&self) -> bool {
        let mut available = 0;
        // SAFETY: maniglia valida, si chiede solo se la pipe è ancora collegata.
        unsafe { PeekNamedPipe(self.0.0, null_mut(), 0, null_mut(), &mut available, null_mut()) == 0 && GetLastError() == ERROR_BROKEN_PIPE }
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: maniglia valida della pipe.
        unsafe { DisconnectNamedPipe(self.0.0) };
    }
}

/// Ascolta i lanci successivi. Prima di passare un collegamento a chi legge, c'è già la pipe successiva.
pub fn listen(name: &Name, tx: Sender<Message>) {
    let Some(sd) = only_me() else { return };
    // Se il nome è già preso da altri non si ascolta: Fantino funziona lo stesso, senza finestra unica.
    let Some(mut pipe) = create(name, sd, true) else { return };
    let (name, sd) = (name.clone(), sd as usize);
    thread::spawn(move || loop {
        // SAFETY: maniglia valida, chiamata bloccante senza OVERLAPPED.
        // Il client può avere già scritto e chiuso prima di ConnectNamedPipe.
        let connected = unsafe { ConnectNamedPipe(pipe.0, null_mut()) } != 0
            || matches!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED | ERROR_NO_DATA);
        let next = loop {
            match create(&name, sd as PSECURITY_DESCRIPTOR, false) {
                Some(h) => break h,
                None => thread::sleep(Duration::from_millis(200)),
            }
        };
        let current = std::mem::replace(&mut pipe, next);
        // Oltre i collegamenti ammessi chi manda un comando riceve subito «Fantino è occupato».
        if connected {
            let tx = tx.clone();
            let ticket = Ticket::take();
            let crowded = ticket.is_none();
            thread::spawn(move || super::receive(Client(current, Instant::now() + Duration::from_secs(2), ticket), &tx, crowded));
        }
    });
}

/// Consegna il messaggio al primo lancio, se è dello stesso utente, e gli permette di passare in primo piano.
pub fn send(name: &Name, message: &[u8]) -> io::Result<()> {
    // SAFETY: nome terminato da zero; SQOS impedisce a chi ascolta di agire a nome di questo processo.
    let h = unsafe {
        CreateFileW(name.as_ptr(), GENERIC_WRITE | FILE_READ_ATTRIBUTES, 0, null(), OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, null_mut())
    };
    if h == INVALID_HANDLE_VALUE {
        if unsafe { GetLastError() } == ERROR_PIPE_BUSY {
            unsafe { WaitNamedPipeW(name.as_ptr(), 200) };
        }
        return Err(io::Error::last_os_error());
    }
    let pipe = Handle(h);
    let mut pid = 0;
    // SAFETY: maniglia valida della pipe.
    if unsafe { GetNamedPipeServerProcessId(pipe.0, &mut pid) } == 0 || !same_user(pid) || !fantino(pid) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "pipe di un altro utente o di un altro programma"));
    }
    unsafe { AllowSetForegroundWindow(pid) };
    let mut written = 0;
    // SAFETY: il messaggio è valido per tutta la sua lunghezza; la pipe ha spazio per intero.
    if unsafe { WriteFile(pipe.0, message.as_ptr(), message.len() as u32, &mut written, null_mut()) } == 0 || written as usize != message.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn same_user(pid: u32) -> bool {
    // SAFETY: si chiede solo di leggere l'utente del processo.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return false;
    }
    let process = Handle(process);
    match (token_user(process.0), token_user(unsafe { GetCurrentProcess() })) {
        // SAFETY: due SID validi.
        (Some(a), Some(b)) => unsafe { EqualSid(sid(&a), sid(&b)) != 0 },
        _ => false,
    }
}

fn write_to(h: &Handle, buf: &[u8]) -> io::Result<usize> {
    let mut written = 0;
    // SAFETY: il buffer è valido per la sua lunghezza.
    if unsafe { WriteFile(h.0, buf.as_ptr(), buf.len().min(u32::MAX as usize) as u32, &mut written, null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(written as usize)
}

/// Lato di chi chiede: letture bloccanti fino alla risposta.
struct Pipe(Handle);
impl io::Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n = 0;
        // SAFETY: il buffer è valido per `buf.len()` byte.
        if unsafe { ReadFile(self.0.0, buf.as_mut_ptr(), buf.len().min(u32::MAX as usize) as u32, &mut n, null_mut()) } != 0 {
            return Ok(n as usize);
        }
        match unsafe { GetLastError() } {
            ERROR_BROKEN_PIPE => Ok(0),
            e => Err(io::Error::from_raw_os_error(e as i32)),
        }
    }
}
impl io::Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        write_to(&self.0, buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn open(name: &Name, access: u32) -> Result<Handle, u32> {
    for _ in 0..20 {
        // SAFETY: nome terminato da zero; SQOS impedisce a chi ascolta di agire a nome di questo processo.
        let h = unsafe { CreateFileW(name.as_ptr(), access, 0, null(), OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, null_mut()) };
        if h != INVALID_HANDLE_VALUE {
            return Ok(Handle(h));
        }
        match unsafe { GetLastError() } {
            ERROR_PIPE_BUSY => unsafe { WaitNamedPipeW(name.as_ptr(), 500) },
            e => return Err(e),
        };
    }
    Err(ERROR_PIPE_BUSY)
}

/// Manda una richiesta di un agente e ne legge la risposta, solo se la pipe è di un Fantino dello stesso utente (REQ-374).
pub fn exchange(name: &Name, request: &[u8], wait: Duration, cancel: &super::Cancel) -> Asked {
    let pipe = match open(name, GENERIC_READ | GENERIC_WRITE) {
        Ok(h) => h,
        // Una pipe solo in ingresso è di un Fantino che non conosce i comandi degli agenti.
        Err(ERROR_ACCESS_DENIED) => {
            return match open(name, GENERIC_WRITE | FILE_READ_ATTRIBUTES) {
                Ok(h) if server_is_me(&h).is_some() => Asked::Old,
                _ => Asked::OtherUser,
            };
        }
        Err(_) => return Asked::Closed,
    };
    let Some(pid) = server_is_me(&pipe) else { return Asked::OtherUser };
    // Il Fantino aperto può portare la sua finestra in primo piano (REQ-387).
    unsafe { AllowSetForegroundWindow(pid) };
    let mut pipe = Pipe(pipe);
    // Chi chiede non aspetta per sempre: alla scadenza letture e scritture si interrompono.
    let watchdog = Watchdog::new(Instant::now() + wait);
    cancel.arm(watchdog.trigger());
    if io::Write::write_all(&mut pipe, request).is_err() {
        return if watchdog.fired() { Asked::Late } else { Asked::Old };
    }
    let reply = wire::read_reply(&mut pipe);
    if reply.is_err() && watchdog.fired() {
        return Asked::Late;
    }
    Asked::from(reply)
}

/// Chi ascolta è un Fantino dello stesso utente (REQ-374).
fn server_is_me(pipe: &Handle) -> Option<u32> {
    let mut pid = 0;
    // SAFETY: maniglia valida della pipe.
    (unsafe { GetNamedPipeServerProcessId(pipe.0, &mut pid) } != 0 && same_user(pid) && fantino(pid)).then_some(pid)
}

/// L'eseguibile del processo è un Fantino.
fn fantino(pid: u32) -> bool {
    // SAFETY: si chiede solo di leggere il nome dell'eseguibile.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return false;
    }
    let process = Handle(process);
    let mut buf = vec![0u16; 32_768];
    let mut len = buf.len() as u32;
    // SAFETY: buffer valido per `len` caratteri.
    if unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } == 0 {
        return false;
    }
    is_fantino(Path::new(&String::from_utf16_lossy(&buf[..len as usize])))
}
