//! Canale delle richieste di Git su Linux: un socket Unix nella cartella dell'utente, leggibile e scrivibile solo da lui.
use std::{
    os::unix::{fs::PermissionsExt, net::{UnixListener, UnixStream}},
    sync::Arc,
    thread,
};

pub fn listen(key: &str, serve: impl Fn(UnixStream) + Send + Sync + 'static) -> Option<String> {
    let dir = dirs::runtime_dir().or_else(dirs::cache_dir)?;
    let path = dir.join(format!("fantino-askpass-{key}.sock"));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).ok()?;
    let serve = Arc::new(serve);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let serve = serve.clone();
            thread::spawn(move || serve(stream));
        }
    });
    Some(path.to_string_lossy().into_owned())
}

pub fn connect(name: &str) -> Option<UnixStream> {
    UnixStream::connect(name).ok()
}

pub fn flush(_: &UnixStream) {}
