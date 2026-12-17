use super::*;
use std::fs;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("fantino-apri-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn folder(&self, rel: &str) -> PathBuf {
        let p = self.0.join(rel);
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn repo(&self, rel: &str) -> PathBuf {
        fs::write(self.folder(&format!("{rel}/.git")).join("HEAD"), "ref: refs/heads/main\n").unwrap();
        self.0.join(rel)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// REQ-16: cartelle e file, e cartelle che contengono una soluzione.
#[test]
fn lists_a_folder() {
    let d = Dir::new("elenco");
    d.folder("Banco");
    fs::write(d.folder("Officina").join("Officina.slnx"), "").unwrap();
    fs::write(d.0.join("note.txt"), "").unwrap();
    let mut items = list(&d.0).unwrap();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    let shown: Vec<_> = items.iter().map(|i| (i.name.as_str(), i.dir, i.hidden)).collect();
    assert_eq!(shown, [("Banco", true, false), ("Officina", true, false), ("note.txt", false, false)]);
    assert_eq!(with_solution(&d.0, vec!["Banco".into(), "Officina".into(), "manca".into()]), ["Officina"]);
    assert_eq!(list(&d.0.join("manca")), Err("La cartella non esiste più".into()));
}

#[cfg(unix)]
#[test]
fn hidden_and_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let d = Dir::new("nascosti");
    d.folder(".segreta");
    assert!(list(&d.0).unwrap()[0].hidden);
    let closed = d.folder("chiusa");
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
    // L'amministratore legge tutto.
    if unsafe { libc::geteuid() } != 0 {
        assert_eq!(list(&closed), Err("Accesso negato".into()));
    }
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
}

#[cfg(windows)]
#[test]
fn hidden_by_attribute() {
    let d = Dir::new("nascosti");
    d.folder(".git");
    let secret = d.folder("segreta");
    assert!(std::process::Command::new("attrib").arg("+h").arg(&secret).status().unwrap().success());
    let hidden: Vec<_> = list(&d.0).unwrap().into_iter().filter(|i| i.hidden).map(|i| i.name).collect();
    assert_eq!(hidden, ["segreta"]);
}

/// REQ-16: percorso scritto o incollato.
#[test]
fn understands_a_typed_path() {
    let d = Dir::new("scritto");
    let file = d.folder("Banco").join("a.txt");
    fs::write(&file, "").unwrap();
    let dir = d.0.join("Banco");
    assert_eq!(target(&format!("  \"{}\" ", dir.display())), Ok(Target { dir: dir.clone(), name: None }));
    assert_eq!(target(&dir.join("..").join("Banco").display().to_string()), Ok(Target { dir: dir.clone(), name: None }));
    assert_eq!(target(&file.display().to_string()), Ok(Target { dir, name: Some("a.txt".into()) }));
    let missing = d.0.join("manca");
    assert_eq!(target(&missing.display().to_string()), Err(format!("{} non esiste", missing.display())));
    assert_eq!(target("Banco"), Err("Scrivi un percorso completo".into()));
    assert_eq!(target(""), Err("Scrivi un percorso completo".into()));
}

/// REQ-17: repository che contiene la cartella, o quelle nelle sottocartelle fino a 3 livelli.
#[test]
fn finds_repositories_around() {
    let d = Dir::new("git");
    let repo = d.repo("lavoro/Officina");
    let inner = d.folder("lavoro/Officina/src/Banco");
    let deep = d.repo("lavoro/a/b");
    d.repo("lavoro/a/b/dentro");
    d.repo("lavoro/x/y/z/lontana");
    d.repo("lavoro/node_modules/pacchetto");
    // Una .git vuota non è un repository, ma dentro ce n'è uno.
    d.folder("lavoro/finta/.git");
    let within = d.repo("lavoro/finta/vera");
    let all = Duration::from_secs(20);
    assert_eq!(around(&inner, all), Around { above: Some(repo.clone()), below: vec![] });
    assert_eq!(around(&repo, all), Around::default());
    assert_eq!(around(&d.0.join("lavoro"), all), Around { above: None, below: vec![deep, within, repo] });
    // Finito il tempo si tiene quello che si è trovato.
    assert!(around(&d.0.join("lavoro"), Duration::ZERO).below.is_empty());
}

/// REQ-16: solo i dischi che l'utente riconosce.
#[test]
fn reads_mounted_disks() {
    let mounts = "/dev/sda2 / ext4 rw 0 0\nproc /proc proc rw 0 0\n/dev/sda1 /boot/efi vfat rw 0 0\n/dev/loop3 /snap/core/1 squashfs ro 0 0\n\
        /dev/sdb1 /media/anna/Disco\\040dati ext4 rw 0 0\n/dev/sdb1 /media/anna/Disco\\040dati ext4 rw 0 0\n/dev/sdc1 /home ext4 rw 0 0\n\
        server:/dati /srv/dati nfs4 rw 0 0\ntmpfs /run/user/1000 tmpfs rw 0 0\nC:\\134 /mnt/c 9p rw 0 0\n";
    let found: Vec<_> = mounted(mounts).iter().map(|p| p.display().to_string()).collect();
    assert_eq!(found, ["/media/anna/Disco dati", "/home", "/srv/dati", "/mnt/c"]);
}

#[test]
fn user_places_and_disks() {
    let d = Dir::new("posti");
    let docs = d.folder("Documenti");
    let found = places([("Scrivania".into(), Some(d.0.join("manca"))), ("Documenti".into(), Some(docs.clone())), ("Immagini".into(), None), ("Doppia".into(), Some(docs.clone()))]);
    assert_eq!(found, [Place { name: "Documenti".into(), path: docs, disk: false, space: None }]);
    let disks = disks();
    assert!(disks.iter().any(|p| p.disk && p.space.is_some_and(|(free, total)| free <= total && total > 0)), "{disks:?}");
}

#[cfg(unix)]
#[test]
fn keeps_unusual_unix_paths() {
    use std::{ffi::OsStr, os::unix::{ffi::OsStrExt, fs::symlink}};
    let d = Dir::new("insoliti");
    for name in ["virgoletta\"", "spazio "] {
        let p = d.folder(name);
        assert_eq!(target(p.to_str().unwrap()).unwrap().dir, p);
    }
    // `..` dopo un collegamento risale dalla cartella vera.
    let real = d.folder("B/sub");
    symlink(&real, d.folder("A").join("link")).unwrap();
    assert_eq!(target(d.0.join("A/link/..").to_str().unwrap()).unwrap().dir, d.0.join("B").canonicalize().unwrap());
    let odd = d.folder("strani");
    fs::write(odd.join(OsStr::from_bytes(b"a\xff")), "").unwrap();
    assert!(list(&odd).unwrap()[0].odd);
}
