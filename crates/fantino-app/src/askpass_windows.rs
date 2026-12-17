//! Canale delle richieste di Git su Windows: una named pipe che accetta solo l'utente che l'ha creata.
use std::{
    fs::{File, OpenOptions},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle}},
    ptr::null_mut,
    sync::Arc,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE},
    Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION},
    System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT},
};

fn create(name: &[u16], sd: PSECURITY_DESCRIPTOR, first: bool) -> Option<File> {
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
    let mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
    let kind = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: nome terminato da zero e attributi validi per la durata della chiamata.
    let h = unsafe { CreateNamedPipeW(name.as_ptr(), mode, kind, PIPE_UNLIMITED_INSTANCES, 4096, 4096, 0, &sa) };
    // SAFETY: maniglia appena creata, da qui in poi la chiude solo il File.
    (h != INVALID_HANDLE_VALUE).then(|| unsafe { File::from_raw_handle(h) })
}

/// Ascolta; `serve` riceve ogni collegamento in un thread suo. Restituisce il nome del canale.
pub fn listen(key: &str, serve: impl Fn(File) + Send + Sync + 'static) -> Option<String> {
    let name = format!(r"\\.\pipe\fantino-askpass-{key}");
    let wide: Vec<u16> = std::ffi::OsStr::new(&name).encode_wide().chain([0]).collect();
    let sd = crate::instance::channel::only_me()?;
    // Il primo esemplare della pipe deve essere nostro: nessun altro può averla creata prima.
    let mut pipe = create(&wide, sd, true)?;
    let (sd, serve) = (sd as usize, Arc::new(serve));
    thread::spawn(move || loop {
        // SAFETY: maniglia valida, chiamata bloccante senza OVERLAPPED.
        let connected = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        let next = loop {
            match create(&wide, sd as PSECURITY_DESCRIPTOR, false) {
                Some(f) => break f,
                None => thread::sleep(Duration::from_millis(200)),
            }
        };
        let current = std::mem::replace(&mut pipe, next);
        if connected {
            let serve = serve.clone();
            thread::spawn(move || serve(current));
        }
    });
    Some(name)
}

pub fn connect(name: &str) -> Option<File> {
    for _ in 0..50 {
        // SQOS impedisce a chi ascolta di agire a nome di chi si collega.
        match OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(name) {
            Ok(f) => return Some(f),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
    None
}

/// Attende che l'altra parte abbia letto la risposta prima di chiudere.
pub fn flush(f: &File) {
    let _ = f.sync_all();
}
