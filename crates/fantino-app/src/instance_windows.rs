//! Canale tra i lanci su Windows: una named pipe che accetta solo l'utente che l'ha creata.
use std::{
    io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::mpsc::Sender,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
        LocalFree,
    },
    Security::{
        Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        EqualSid, GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_READ_ATTRIBUTES, OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT, WriteFile,
    },
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
            PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, PeekNamedPipe, WaitNamedPipeW,
        },
        Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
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
    let mode = PIPE_ACCESS_INBOUND | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
    // SAFETY: nome terminato da zero e attributi validi per la durata della chiamata.
    let h = unsafe {
        CreateNamedPipeW(name.as_ptr(), mode, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 0, BUFFER, 0, &sa)
    };
    (h != INVALID_HANDLE_VALUE).then(|| Handle(h))
}

/// Un collegamento accettato: si legge fino alla chiusura di chi scrive.
struct Client(Handle, std::time::Instant);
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
            if self.1.elapsed() >= Duration::from_secs(2) {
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
impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: maniglia valida della pipe.
        unsafe { DisconnectNamedPipe(self.0.0) };
    }
}

/// Ascolta i lanci successivi. Prima di passare un collegamento a chi legge, c'è già la pipe successiva.
pub fn listen(name: &Name, tx: Sender<Option<PathBuf>>) {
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
        if connected {
            let tx = tx.clone();
            thread::spawn(move || super::receive(Client(current, std::time::Instant::now()), &tx));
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
    if unsafe { GetNamedPipeServerProcessId(pipe.0, &mut pid) } == 0 || !same_user(pid) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "pipe di un altro utente"));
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
