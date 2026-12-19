// Prove del protocollo con il debugger, sui messaggi registrati da `netcoredbg` 3.2 con un'app .NET 10.
use super::*;

fn framed(json: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{json}", json.len()).into_bytes()
}

#[test]
fn messages_split_and_joined() {
    let a = r#"{"seq":1,"type":"event","event":"initialized","body":{}}"#;
    let b = r#"{"seq":2,"type":"event","event":"terminated","body":{}}"#;
    let mut bytes = framed(a);
    bytes.extend(framed(b));
    let mut f = Framer::default();
    // A pezzi di un byte, anche dentro l'intestazione: i messaggi escono interi e nell'ordine.
    let mut found = Vec::new();
    for chunk in bytes.chunks(1) {
        found.extend(f.push(chunk));
    }
    assert_eq!(found.iter().map(parse).collect::<Vec<_>>(), [Message::Initialized, Message::Terminated]);
    // Tutti insieme in un blocco solo.
    assert_eq!(Framer::default().push(&bytes).len(), 2);
}

#[test]
fn output_that_is_not_utf8_survives() {
    let body = b"{\"type\":\"event\",\"event\":\"output\",\"body\":{\"category\":\"stdout\",\"output\":\"\xe8\"}}";
    let mut bytes = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    bytes.extend(body);
    let found = Framer::default().push(&bytes);
    assert_eq!(found.iter().map(parse).collect::<Vec<_>>(), [Message::Output(Stream::Out, "\u{fffd}".into())]);
}

#[test]
fn a_header_without_length_is_skipped() {
    let mut bytes = b"Rumore\r\n\r\n".to_vec();
    bytes.extend(framed(r#"{"type":"event","event":"initialized"}"#));
    assert_eq!(Framer::default().push(&bytes).iter().map(parse).collect::<Vec<_>>(), [Message::Initialized]);
}

#[test]
fn output_streams_and_internal_messages() {
    let m = |s: &str| parse(&serde_json::from_str(s).unwrap());
    assert_eq!(m(r#"{"event":"output","type":"event","body":{"category":"stdout","output":"attached=True\r\n"}}"#), Message::Output(Stream::Out, "attached=True\r\n".into()));
    assert_eq!(m(r#"{"event":"output","type":"event","body":{"category":"stderr","output":"errore\r\n"}}"#), Message::Output(Stream::Err, "errore\r\n".into()));
    // `Debug.WriteLine` e `Trace.WriteLine` hanno il file da cui sono scritti (REQ-366).
    let debug = r#"{"event":"output","type":"event","body":{"category":"stdout","output":"per il debugger\r\n","source":{"name":"Program.cs","path":"C:\\app\\Program.cs"}}}"#;
    assert_eq!(m(debug), Message::Output(Stream::Debug, "per il debugger\r\n".into()));
    assert_eq!(m(r#"{"event":"output","type":"event","body":{"category":"console","output":"Loaded 'x.dll'"}}"#), Message::Other);
    assert_eq!(m(r#"{"event":"module","type":"event","body":{"reason":"new"}}"#), Message::Other);
    assert_eq!(m(r#"{"event":"process","type":"event","body":{"name":"dotnet","systemProcessId":37560}}"#), Message::Process(37560));
    assert_eq!(m(r#"{"event":"exited","type":"event","body":{"exitCode":3}}"#), Message::Exited(3));
    assert_eq!(
        m(r#"{"event":"stopped","type":"event","body":{"allThreadsStopped":true,"reason":"pause","threadId":57212}}"#),
        Message::Stopped { thread: 57212, reason: "pause".into(), exception: false }
    );
    assert_eq!(
        m(r#"{"command":"exceptionInfo","message":"Failed command 'exceptionInfo' : 0x80004005","request_seq":5,"success":false,"type":"response"}"#),
        Message::Response { request: 5, success: false, body: Value::Null, message: "Failed command 'exceptionInfo' : 0x80004005".into() }
    );
}

#[test]
fn unhandled_exception_with_inner() {
    let body: Value = serde_json::from_str(r#"{"breakMode":"unhandled","details":{"fullTypeName":"System.ApplicationException",
        "innerException":[{"fullTypeName":"System.FormatException","message":"interna",
            "stackTrace":"   at Fail.Inner() in C:\\app\\Program.cs:line 14\r\n   at Fail.Go() in C:\\app\\Program.cs:line 13"}],
        "message":"esterna","stackTrace":"   at Fail.Go() in C:\\app\\Program.cs:line 13\r\n   at Program.<Main>$(String[] args) in C:\\app\\Program.cs:line 9"},
        "exceptionId":"CLR/System.ApplicationException"}"#).unwrap();
    let e = exception(&body);
    assert_eq!(e.title, "System.ApplicationException: esterna");
    assert_eq!(e.stack, ["at Fail.Go() in C:\\app\\Program.cs:line 13", "at Program.<Main>$(String[] args) in C:\\app\\Program.cs:line 9"]);
    assert_eq!(e.text, [
        "Eccezione non gestita: System.ApplicationException: esterna",
        " ---> System.FormatException: interna",
        "   at Fail.Inner() in C:\\app\\Program.cs:line 14",
        "   at Fail.Go() in C:\\app\\Program.cs:line 13",
        "   --- Fine della traccia dello stack dell'eccezione interna ---",
        "   at Fail.Go() in C:\\app\\Program.cs:line 13",
        "   at Program.<Main>$(String[] args) in C:\\app\\Program.cs:line 9",
    ]);
}

#[test]
fn exception_without_details() {
    let e = exception(&serde_json::from_str(r#"{"exceptionId":"CLR/System.OutOfMemoryException"}"#).unwrap());
    assert_eq!((e.title.as_str(), e.stack.len()), ("System.OutOfMemoryException", 0));
}

#[test]
fn requests_and_launch() {
    let bytes = request(7, "continue", json!({ "threadId": 3 }));
    let found = Framer::default().push(&bytes);
    assert_eq!(found[0]["command"], "continue");
    assert_eq!(found[0]["arguments"]["threadId"], 3);
    let p = Program { program: "dotnet".into(), args: vec!["app.dll".into(), "a b".into()], dir: "cartella".into(), env: vec![("NOME".into(), "valore".into())] };
    let l = launch(&p);
    assert_eq!((l["program"].as_str(), l["args"][1].as_str(), l["env"]["NOME"].as_str()), (Some("dotnet"), Some("a b"), Some("valore")));
    assert_eq!(l["stopAtEntry"], false);
}

#[test]
fn pause_reasons() {
    assert_eq!(pause_reason("pause"), "Debugger.Break()");
    assert_eq!(pause_reason("altro"), "altro");
}

#[test]
fn only_the_included_debugger() {
    let dir = std::env::temp_dir().join(format!("fantino-debug-{}", std::process::id()));
    assert_eq!(find(&dir), None);
    let exe = dir.join(FOLDER).join(if cfg!(windows) { "netcoredbg.exe" } else { "netcoredbg" });
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"").unwrap();
    assert_eq!(find(&dir), Some(exe.clone()));
    assert_eq!(find_for(&dir.join("fantino")), Some(exe));
    let _ = std::fs::remove_dir_all(dir);
}

/// Nei pacchetti per Linux l'eseguibile è in `/usr/bin` e il debugger in `/usr/lib/Fantino/netcoredbg`.
#[cfg(target_os = "linux")]
#[test]
fn the_debugger_of_linux_packages() {
    let root = std::env::temp_dir().join(format!("fantino-debug-usr-{}", std::process::id()));
    let exe = root.join("lib/Fantino").join(FOLDER).join("netcoredbg");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(&exe, b"").unwrap();
    assert_eq!(find_for(&root.join("bin/fantino")), Some(root.join("bin/../lib/Fantino").join(FOLDER).join("netcoredbg")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn projects_the_debugger_does_not_start() {
    use crate::run::projects::{debug_block, parse};
    let x86 = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net10.0</TargetFramework><PlatformTarget>x86</PlatformTarget></PropertyGroup></Project>"#;
    assert_eq!(debug_block(&parse("A.csproj", x86).unwrap(), ""), Some("Il debugger incluso funziona solo con app a 64 bit"));
    let any = x86.replace("x86", "AnyCPU");
    assert_eq!(debug_block(&parse("A.csproj", &any).unwrap(), ""), None);
    let framework = any.replace("net10.0", "net10.0;net48");
    let p = parse("A.csproj", &framework).unwrap();
    assert_eq!(debug_block(&p, "net48"), Some("Il debugger incluso non supporta .NET Framework: usa Avvia"));
    assert_eq!(debug_block(&p, ""), None);
}

/// Lunghezze fuori misura non fanno traboccare il conto né crescere la memoria: il canale si dichiara non valido.
#[test]
fn lengths_out_of_range_break_the_channel() {
    let mut f = Framer::default();
    assert!(f.push(format!("Content-Length: {}\r\n\r\n{{}}", usize::MAX).as_bytes()).is_empty());
    assert!(f.broken.is_some());
    assert!(f.push(&framed(r#"{"type":"event","event":"initialized"}"#)).is_empty(), "dopo l'errore non si legge più");
    let mut f = Framer::default();
    f.push(format!("Content-Length: {}\r\n\r\n", MAX_BODY + 1).as_bytes());
    assert!(f.broken.is_some());
    let mut f = Framer::default();
    f.push(&vec![b'x'; 4096]);
    assert!(f.broken.is_some(), "intestazione senza fine accettata");
    // Al limite il messaggio si aspetta intero.
    let mut f = Framer::default();
    assert!(f.push(format!("Content-Length: {MAX_BODY}\r\n\r\n").as_bytes()).is_empty());
    assert!(f.broken.is_none());
}

/// Un'eccezione con un messaggio enorme su una riga arriva nell'output a pezzi, e la barra ne mostra solo l'inizio.
#[test]
fn a_huge_exception_message_is_split() {
    let message = "m".repeat(300 * 1024);
    let body = json!({ "exceptionId": "System.Exception", "details": { "fullTypeName": "System.Exception", "message": message, "stackTrace": "   at P.Main()" } });
    let e = exception(&body);
    assert!(e.text.len() > 30 && e.text.iter().all(|l| l.len() <= 32 * 1024), "{}", e.text.len());
    assert_eq!(e.text.last().unwrap(), "   at P.Main()");
    assert_eq!(e.title.chars().count(), LONG_LINE + 1);
    assert!(e.title.starts_with("System.Exception: mmm") && e.title.ends_with('…'));
}
