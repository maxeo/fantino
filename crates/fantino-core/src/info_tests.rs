use super::*;
use std::io::Cursor;

fn of(name: &str, bytes: &[u8]) -> Info {
    describe(&mut Cursor::new(bytes.to_vec()), name, bytes.len() as u64)
}

fn value(info: &Info, label: &str) -> Option<String> {
    info.rows.iter().find(|r| r.label == label).map(|r| r.value.clone())
}

#[test]
fn writes_sizes_and_numbers() {
    assert_eq!(size_text(512), "512 byte");
    assert_eq!(size_text(2_517_248), "2,4 MB");
    assert_eq!(thousands(2_517_248), "2.517.248");
    assert_eq!(thousands(999), "999");
}

#[test]
fn computes_sha1() {
    let hex: String = cert::sha1(b"abc").iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, "a9993e364706816aba3e25717850c26c9cd0d89d");
}

#[test]
fn reads_image_sizes() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&640u32.to_be_bytes());
    png.extend_from_slice(&480u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0]);
    let i = of("a.png", &png);
    assert_eq!((i.kind.as_str(), value(&i, "Dimensioni").as_deref(), i.picture.as_deref()), ("Immagine PNG", Some("640 × 480 pixel"), Some("image/png")));
    let gif = b"GIF89a\x20\x00\x10\x00\0\0\0";
    assert_eq!(value(&of("a.gif", gif), "Dimensioni").as_deref(), Some("32 × 16 pixel"));
    let mut bmp = vec![0u8; 30];
    bmp[..2].copy_from_slice(b"BM");
    bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&100i32.to_le_bytes());
    bmp[22..26].copy_from_slice(&(-50i32).to_le_bytes());
    assert_eq!(value(&of("a.bmp", &bmp), "Dimensioni").as_deref(), Some("100 × 50 pixel"));
    // Icona con un'immagine 16×16 e una 256×256.
    let mut ico = vec![0, 0, 1, 0, 2, 0];
    ico.extend_from_slice(&[16, 16, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    ico.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(value(&of("a.ico", &ico), "Dimensioni").as_deref(), Some("16×16, 256×256"));
    // Un file che non è l'immagine che dice di essere non ha righe né immagine.
    let wrong = of("a.png", b"non sono un png");
    assert!(wrong.rows.is_empty() && wrong.picture.is_none());
}

const PEM: &str = "-----BEGIN CERTIFICATE-----
MIIBlzCCAT6gAwIBAgIBBzAKBggqhkjOPQQDAjArMRYwFAYDVQQDDA1Qcm92YSBG
YW50aW5vMREwDwYDVQQKDAhPZmZpY2luYTAeFw0yNjEyMTgwODU1NTVaFw0zNjEy
MTUwODU1NTVaMCsxFjAUBgNVBAMMDVByb3ZhIEZhbnRpbm8xETAPBgNVBAoMCE9m
ZmljaW5hMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEaSBqvXBpHHntOOn81C/i
qZUIjtaC9nHVRVeCPIf/WJaF/g8HJLmfl5AJFNLKuFdOhxmTTlUop8eZJFTvF2or
OqNTMFEwHQYDVR0OBBYEFHoRNLSOOn4P+K0qW24sQFt3sRYFMB8GA1UdIwQYMBaA
FHoRNLSOOn4P+K0qW24sQFt3sRYFMA8GA1UdEwEB/wQFMAMBAf8wCgYIKoZIzj0E
AwIDRwAwRAIgUjF9IM11L/dvsEK4M5VPAWDhuBpNmqtOlezIqVjb/XQCICcCDRUb
sxmCZlEsnHY/qh46SvgZ1AVZ3x/8pmYpheeo
-----END CERTIFICATE-----
";

#[test]
fn reads_certificates() {
    let i = of("prova.crt", PEM.as_bytes());
    let rows: Vec<(&str, &str)> = i.rows.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
    assert_eq!(rows, [
        ("Intestatario", "Prova Fantino"),
        ("Emittente", "Prova Fantino"),
        ("Valido dal", "18/12/2026"),
        ("Valido fino al", "15/12/2036"),
        ("Impronta SHA-1", "52:43:68:0C:ED:57:B2:73:80:93:F5:BA:26:E1:A7:12:91:F0:26:74"),
    ]);
    assert_eq!(value(&of("a.pfx", b"\x30\x82"), "Chiavi").as_deref(), Some("protette da password"));
}

/// Archivio ZIP senza compressione.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut dir) = (vec![], vec![]);
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = 0u32;
        let head = |sig: &[u8], central: bool| {
            let mut h = sig.to_vec();
            if central {
                h.extend_from_slice(&20u16.to_le_bytes());
            }
            h.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                h.extend_from_slice(&[0; 10]);
                h.extend_from_slice(&offset.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        let local = head(b"PK\x03\x04", false);
        let central = head(b"PK\x01\x02", true);
        out.extend(local);
        out.extend_from_slice(data);
        dir.extend(central);
    }
    let start = out.len() as u32;
    out.extend_from_slice(&dir);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(dir.len() as u32).to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

#[test]
fn reads_archives_and_packages() {
    let spec = br#"<?xml version="1.0"?><package xmlns="http://schemas.microsoft.com/packaging/2013/05/nuspec.xsd"><metadata><id>Officina.Utili</id><version>1.2.3</version><authors>Mario, Lucia</authors></metadata></package>"#;
    let bytes = zip(&[("cartella/", b""), ("cartella/a.txt", &[b'a'; 2000]), ("Officina.Utili.nuspec", spec)]);
    let i = of("Officina.Utili.1.2.3.nupkg", &bytes);
    let rows: Vec<(&str, &str)> = i.rows.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
    let packed = format!("2 file, {} non compressi", size_text(2000 + spec.len() as u64));
    assert_eq!(rows, [("Contenuto", packed.as_str()), ("Pacchetto", "Officina.Utili"), ("Versione", "1.2.3"), ("Autori", "Mario, Lucia")]);
    assert_eq!(i.kind, "Pacchetto NuGet");
    assert_eq!(of("a.zip", &bytes).rows.len(), 1);
    assert!(of("a.zip", b"PK rotto").rows.is_empty());
}

#[test]
fn reads_font_names() {
    let name: Vec<u16> = "Prova Regolare".encode_utf16().collect();
    let mut table = vec![0, 0, 0, 1, 0, 18];
    for v in [3u16, 1, 0x0409, 4, (name.len() * 2) as u16, 0] {
        table.extend_from_slice(&v.to_be_bytes());
    }
    for c in &name {
        table.extend_from_slice(&c.to_be_bytes());
    }
    let mut font = vec![0, 1, 0, 0, 0, 1, 0, 16, 0, 0, 0, 0];
    font.extend_from_slice(b"name\0\0\0\0");
    font.extend_from_slice(&28u32.to_be_bytes());
    font.extend_from_slice(&(table.len() as u32).to_be_bytes());
    font.extend(table);
    assert_eq!(value(&of("a.ttf", &font), "Nome del carattere").as_deref(), Some("Prova Regolare"));
}

#[test]
fn reads_programs_without_failing() {
    let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let i = of("prova.exe", &exe);
    assert_eq!(i.kind, "Programma");
    if cfg!(all(windows, target_arch = "x86_64")) {
        assert_eq!(value(&i, "Architettura").as_deref(), Some("x64"));
    }
    // Un file troncato non manda nulla in errore.
    for len in [0, 2, 64, 300, 1000] {
        of("a.exe", &exe[..len.min(exe.len())]);
    }
    assert_eq!(of("a.bin", b"\0\x01").kind, "File BIN");
}

#[test]
fn finds_the_target_framework() {
    assert_eq!(pe::framework_of(b"..\x1a.NETCoreApp,Version=v8.0\x01..").as_deref(), Some(".NET 8.0"));
    assert_eq!(pe::framework_of(b".NETCoreApp,Version=v3.1").as_deref(), Some(".NET Core 3.1"));
    assert_eq!(pe::framework_of(b".NETFramework,Version=v4.7.2").as_deref(), Some(".NET Framework 4.7.2"));
    assert_eq!(pe::framework_of(b"niente"), None);
}
