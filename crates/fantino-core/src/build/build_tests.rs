use super::diagnostic::{Collector, lockers, parse, relative};
use super::links::{places, resolve, urls};
use super::output::{ERROR, Output};
use super::*;
use std::time::{Duration, Instant};

#[cfg(windows)]
const ROOT: &str = r"C:\Lavoro\Officina";
#[cfg(not(windows))]
const ROOT: &str = "/home/u/Officina";

/// Riga come la scrive MSBuild su questo sistema.
fn native(line: &str) -> String {
    if cfg!(windows) { line.to_string() } else { line.replace(r"C:\Lavoro", "/home/u").replace('\\', "/") }
}

#[test]
fn reads_an_error_with_file_and_position() {
    let d = parse(r"C:\Lavoro\Officina\src\Officina App\Program.cs(2,19): error CS0103: Il nome 'Totale' non esiste nel contesto corrente [C:\Lavoro\Officina\src\Officina App\Officina.App.csproj]").unwrap();
    assert!(d.error);
    assert_eq!((d.code.as_str(), d.message.as_str()), ("CS0103", "Il nome 'Totale' non esiste nel contesto corrente"));
    assert_eq!(d.file.as_deref(), Some(r"C:\Lavoro\Officina\src\Officina App\Program.cs"));
    assert_eq!((d.line, d.column), (Some(2), Some(19)));
    assert_eq!(d.project.as_deref(), Some("Officina.App"));
    assert_eq!(d.tool, None);
}

#[test]
fn reads_a_warning_without_column_and_with_subcategory() {
    let d = parse(r"C:\Lavoro\Officina\Web\Pages\Index.razor(12): warning RZ10012: Found markup element with unexpected name 'Card'. [C:\Lavoro\Officina\Web\Web.csproj]").unwrap();
    assert!(!d.error);
    assert_eq!((d.line, d.column), (Some(12), None));
    let d = parse(r"C:\Lavoro\Officina\App.vbproj(3,5,3,20): fatal error BC30451: 'x' non è dichiarato.").unwrap();
    assert!(d.error);
    assert_eq!((d.code.as_str(), d.line, d.column, d.project), ("BC30451", Some(3), Some(5), None));
}

#[test]
fn reads_errors_of_tools_and_project_files() {
    let d = parse(r"CSC : error CS5001: Il programma non contiene un metodo 'Main' statico [C:\Lavoro\Officina\App\App.csproj]").unwrap();
    assert_eq!((d.file, d.tool.as_deref(), d.project.as_deref()), (None, Some("CSC"), Some("App")));
    let d = parse(r"C:\Lavoro\Officina\App\App.csproj : error NU1101: Impossibile trovare il pacchetto Foo. [C:\Lavoro\Officina\Officina.sln]").unwrap();
    assert_eq!((d.file.as_deref(), d.line, d.project.as_deref()), (Some(r"C:\Lavoro\Officina\App\App.csproj"), None, Some("Officina")));
    let d = parse("MSBUILD : error MSB1009: Il file di progetto non esiste.").unwrap();
    assert_eq!((d.tool.as_deref(), d.code.as_str(), d.project), (Some("MSBUILD"), "MSB1009", None));
    let d = parse("error MSB4025: Impossibile caricare il file di progetto.").unwrap();
    assert_eq!((d.file, d.tool), (None, None));
}

#[test]
fn relative_paths_belong_to_the_project_folder() {
    let d = parse(&native(r"Data\Order.cs(4,1): warning CS8618: Proprietà non nullable [C:\Lavoro\Officina\src\Data\Data.csproj::TargetFramework=net8.0]")).unwrap();
    assert_eq!(d.file.as_deref(), Some(native(r"C:\Lavoro\Officina\src\Data\Data\Order.cs").as_str()));
    assert_eq!(d.project.as_deref(), Some("Data"));
}

#[test]
fn ignores_lines_that_are_not_errors() {
    for line in [
        "  Officina.Lib -> C:\\Lavoro\\Officina\\bin\\Debug\\net10.0\\Officina.Lib.dll",
        "Compilazione NON RIUSCITA.",
        "    Avvisi: 1",
        "    0 Error(s)",
        "  Determining projects to restore...",
        r"C:\Lavoro\error handling\x.cs is not a diagnostic: just text",
        "info : error handling is described in the documentation",
        "",
    ] {
        assert_eq!(parse(line), None, "{line}");
    }
}

#[test]
fn a_word_error_in_the_path_does_not_confuse_the_reader() {
    let d = parse(r"C:\Lavoro\my error files\Program.cs(1,2): warning CS0168: La variabile 'x' è dichiarata [C:\Lavoro\my error files\App.csproj]").unwrap();
    assert_eq!((d.error, d.file.as_deref()), (false, Some(r"C:\Lavoro\my error files\Program.cs")));
}

#[test]
fn the_same_error_appears_once() {
    let mut c = Collector::new(Path::new(ROOT));
    let error = native(r"C:\Lavoro\Officina\Shared\Totale.cs(7,13): error CS0103: Il nome 'x' non esiste [C:\Lavoro\Officina\App\App.csproj]");
    let same_net8 = native(r"C:\Lavoro\Officina\Shared\Totale.cs(7,13): error CS0103: Il nome 'x' non esiste [C:\Lavoro\Officina\App\App.csproj::TargetFramework=net8.0]");
    // Un file condiviso compilato da due progetti dà lo stesso errore nello stesso punto.
    let other_project = native(r"C:\Lavoro\Officina\Shared\Totale.cs(7,13): error CS0103: Il nome 'x' non esiste [C:\Lavoro\Officina\Web\Web.csproj]");
    let first = c.add(&error).unwrap();
    assert_eq!(first.path.as_deref(), Some("Shared/Totale.cs"));
    assert_eq!(c.add(&same_net8), None);
    assert_eq!(c.add(&other_project), None);
    assert_eq!(c.add(&error), None, "riepilogo finale");
    // Senza file contano i progetti: sono errori diversi.
    assert!(c.add(r"CSC : error CS5001: Manca Main [C:\Lavoro\Officina\App\App.csproj]").is_some());
    assert!(c.add(r"CSC : error CS5001: Manca Main [C:\Lavoro\Officina\Web\Web.csproj]").is_some());
    assert!(c.add(&native(r"C:\Lavoro\Officina\Shared\Totale.cs(8,1): warning CS0168: x [C:\Lavoro\Officina\App\App.csproj]")).is_some());
    assert_eq!((c.errors, c.warnings), (3, 1));
}

#[test]
fn files_outside_the_project_have_no_relative_path() {
    let root = Path::new(ROOT);
    assert_eq!(relative(root, &root.join("src").join("A.cs")).as_deref(), Some("src/A.cs"));
    assert_eq!(relative(root, &root.parent().unwrap().join("Altro").join("A.cs")), None);
    assert_eq!(relative(root, &PathBuf::from(format!("{ROOT}Due")).join("A.cs")), None);
    #[cfg(windows)]
    assert_eq!(relative(root, Path::new(r"c:\lavoro\officina\Src\A.cs")).as_deref(), Some("Src/A.cs"));
}

#[test]
fn reads_the_programs_that_lock_output_files() {
    let msg = r#"Non è stato possibile copiare "obj\Debug\net10.0\Officina.Web.dll" in "bin\Debug\net10.0\Officina.Web.dll". Il file è bloccato da: "Officina.Web (4120), dotnet (88)""#;
    assert_eq!(lockers(msg), ["Officina.Web (PID 4120)", "dotnet (PID 88)"]);
    assert!(lockers("Impossibile aprire il file per la scrittura").is_empty());
}

#[test]
fn output_keeps_the_last_lines() {
    let mut o = Output::with_max(3);
    for i in 0..5 {
        o.push(format!("riga {i}"));
    }
    let all = o.since(0);
    assert_eq!((all.start, all.trimmed, all.lines.join(",")), (2, 2, "riga 2,riga 3,riga 4".into()));
    assert_eq!(o.since(4).lines, ["riga 4"]);
    o.clear();
    o.push("dopo".into());
    let after = o.since(0);
    assert_eq!((after.start, after.trimmed, after.lines.len(), o.end()), (5, 0, 1, 6));
    let mut full = Output::default();
    for i in 0..super::output::MAX_LINES + 2 {
        full.push(i.to_string());
    }
    let kept = full.since(0);
    assert_eq!((kept.start, kept.trimmed, kept.lines.len(), kept.lines[0].as_str()), (2, 2, super::output::MAX_LINES, "2"));
}

#[test]
fn recognises_classic_projects() {
    assert!(is_classic(r#"<?xml version="1.0"?><Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003"><ItemGroup><Compile Include="A.cs" /></ItemGroup></Project>"#));
    assert!(!is_classic(r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>"#));
    assert!(!is_classic(r#"<Project><Sdk Name="Microsoft.NET.Sdk" /></Project>"#));
    assert!(!is_classic(r#"<Project><Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" /></Project>"#));
    assert!(!is_classic("non è xml"));
}

#[test]
fn reads_the_sdk_version_asked_by_global_json() {
    let text = "A compatible .NET SDK was not found.\n\nRequested SDK version: 7.0.100\nglobal.json file: C:\\x\\global.json\n";
    assert_eq!(requested(text).as_deref(), Some("7.0.100"));
    assert_eq!(requested("No .NET SDKs were found."), None);
    let dir = crate::testgit::temp("global-json");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("global.json"), "\u{feff}{ \"sdk\": { \"version\": \"8.0.404\", \"rollForward\": \"disable\" } }").unwrap();
    assert_eq!(global_json(&dir.join("src")).as_deref(), Some("8.0.404"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_solutions_and_dotnet_projects_of_the_project_are_built() {
    let dir = crate::testgit::temp("build-target");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("note.txt"), "").unwrap();
    let refused = |r: Result<Plan, BuildError>| matches!(r, Err(BuildError::Failed { .. }));
    let cancel = Cancel::default();
    assert!(refused(prepare(&dir, &dir.join("note.txt"), &cancel)));
    assert!(refused(prepare(&dir, &dir.join("Manca.sln"), &cancel)));
    assert!(refused(prepare(&dir.join("sub"), &dir.join("App.csproj"), &cancel)));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// «Ferma» interrompe anche un `dotnet --version` che non risponde (REQ-339).
#[test]
fn stop_interrupts_the_sdk_check() {
    let dir = crate::testgit::temp("sdk-fermo");
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(windows)]
    let exe = dir.join("dotnet-fermo.cmd");
    #[cfg(windows)]
    std::fs::write(&exe, "@ping -n 30 127.0.0.1 >nul\r\n").unwrap();
    #[cfg(unix)]
    let exe = dir.join("dotnet-fermo");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(&exe, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let cancel = std::sync::Arc::new(Cancel::default());
    let stopper = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        stopper.cancel();
    });
    let started = Instant::now();
    let result = ask_version(&exe, &dir, &cancel);
    let took = started.elapsed();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(result.is_err() && took < Duration::from_secs(5), "{took:?}");
}

/// REQ-339: «Ferma» termina il comando e i processi che ha avviato, anche se continuano a scrivere.
#[test]
fn stop_ends_the_whole_process_tree() {
    let mut c;
    #[cfg(windows)]
    {
        c = Command::new("cmd");
        c.args(["/c", "echo partito && ping -n 30 127.0.0.1"]);
    }
    #[cfg(not(windows))]
    {
        c = Command::new("sh");
        c.args(["-c", "echo partito; sleep 30 & wait"]);
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let cancel = std::sync::Arc::new(Cancel::default());
    let stopper = cancel.clone();
    let started = Instant::now();
    let mut lines = vec![];
    let status = process::stream(c, &cancel, |_| {}, |l, _| {
        lines.push(l.to_string());
        if l.contains("partito") {
            stopper.cancel();
        }
    });
    assert!(cancel.cancelled());
    assert!(status.map_or(true, |s| !s.success()));
    assert!(started.elapsed() < Duration::from_secs(15), "{:?}", started.elapsed());
    assert_eq!(lines.first().map(|l| l.trim()), Some("partito"));
}

/// Un `..` dentro la soluzione si risolve rispetto alla cartella del progetto .NET, prima di vedere se il file è dentro.
#[test]
fn parent_folders_inside_the_solution_are_resolved() {
    let line = native(r"..\Shared\Città.cs(3,5): error CS0103: Il nome 'x' non esiste [C:\Lavoro\Officina\App\App.csproj]");
    let d = parse(&line).unwrap();
    assert_eq!(d.file.as_deref(), Some(native(r"C:\Lavoro\Officina\Shared\Città.cs").as_str()));
    let mut c = Collector::new(Path::new(ROOT));
    assert_eq!(c.add(&line).unwrap().path.as_deref(), Some("Shared/Città.cs"));
    let written = native(r"C:\Lavoro\Officina\App\..\Shared\Città.cs(4,1): warning CS0168: x [C:\Lavoro\Officina\App\App.csproj]");
    assert_eq!(c.add(&written).unwrap().path.as_deref(), Some("Shared/Città.cs"));
    // Fuori dalla cartella del progetto resta fuori.
    let outside = native(r"..\..\..\Altro\A.cs(1,1): error CS0103: x [C:\Lavoro\Officina\App\App.csproj]");
    assert_eq!(c.add(&outside).unwrap().path, None);
}

#[test]
fn places_with_spaces_and_parentheses_are_read_back_to_the_start_of_the_path() {
    let line = "   at Officina.Program.Main() in C:/Officina App/Program.cs:line 12";
    let p = places(line, None);
    assert_eq!(p.len(), 1);
    assert_eq!((p[0].path, p[0].line, p[0].column, &line[p[0].end - 7..p[0].end]), ("C:/Officina App/Program.cs", 12, None, "line 12"));
    let line = "C:/Officina (test)/Program.cs(12,9): error CS0103: Il nome 'x' non esiste";
    let p = places(line, None);
    assert_eq!(((p[0].start, p[0].path), p[0].line, p[0].column), ((0, "C:/Officina (test)/Program.cs"), 12, Some(9)));
    assert_eq!(&line[..p[0].end], "C:/Officina (test)/Program.cs(12,9)");
    // Riferimenti relativi dopo i due punti di un avviso.
    let line = r"C:\x\App.dll : warning MSB3277: vedi Program.cs(4,2) e src/a.ts:7:3";
    let p = places(line, None);
    assert_eq!(p.iter().map(|p| (p.path, p.line, p.column)).collect::<Vec<_>>(), [("vedi Program.cs", 4, Some(2)), ("e src/a.ts", 7, Some(3))]);
    let line = "Errore in /home/u/Officina App/Program.cs:12 durante la prova";
    assert_eq!(places(line, None)[0].path, "/home/u/Officina App/Program.cs");
    // La cartella del progetto vale come inizio anche dopo altre lettere.
    let line = "file:/home/u/Officina App/a.cs(1)";
    assert_eq!(places(line, Some("/home/u/Officina App"))[0].path, "/home/u/Officina App/a.cs");
    for none in ["12:30:45 inizio", "Avvisi: 1", "(1,2)", "Program.cs (12,9)"] {
        assert!(places(none, None).iter().all(|p| !p.path.contains(' ') || p.path.contains('/')), "{none}");
    }
    assert!(places("(1,2)", None).is_empty());
    assert_eq!(urls("vedi https://example.org/a_(b). poi http://x.it"), [(5, 27), (36, 47)]);
}

#[test]
fn links_point_to_files_of_the_project_that_exist() {
    let dir = crate::testgit::temp("links").join("Officina (test) App");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src").join("Program.cs"), "").unwrap();
    let file = dir.join("src").join("Program.cs");
    let lines = vec![
        format!("€ {}(12,9): error CS0103: x", file.display()),
        format!("{}:line 3", dir.join("src").join("Manca.cs").display()),
        "src/Program.cs:7 e https://example.org".to_string(),
    ];
    let spans = resolve(&dir, &lines);
    let first = &spans[0][0];
    assert_eq!((first.path.as_deref(), first.line, first.column, first.from), (Some("src/Program.cs"), Some(12), Some(9), 2));
    assert_eq!(first.to, lines[0].encode_utf16().count() - ": error CS0103: x".len());
    assert!(spans[1].is_empty());
    assert_eq!(spans[2].iter().map(|s| (s.path.clone(), s.url.clone())).collect::<Vec<_>>(), [(Some("src/Program.cs".into()), None), (None, Some("https://example.org".into()))]);
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

fn check_link(text: &str, expected: Option<&str>) {
    let dir = crate::testgit::temp(&format!("whole-{:?}", std::thread::current().id())).join("Officina");
    for sub in ["App Utils", "App(test)", "App(2)", "App(2)-test", "Utils", ""] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        std::fs::write(dir.join(sub).join("A.cs"), "").unwrap();
    }
    let text = text.replace("{root}", &dir.to_string_lossy());
    let spans = resolve(&dir, &[text]);
    let found: Vec<_> = spans[0].iter().map(|s| (s.path.as_deref(), s.from, s.line, s.column)).collect();
    let expected: Vec<_> = expected.map(|path| (Some(path), 0, Some(4), Some(5))).into_iter().collect();
    assert_eq!(found, expected);
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}

#[test]
fn relative_link_with_spaces() {
    check_link("App Utils/A.cs(4,5)", Some("App Utils/A.cs"));
}

#[test]
fn relative_link_with_parentheses() {
    check_link("App(test)/A.cs(4,5)", Some("App(test)/A.cs"));
}

#[test]
fn absolute_link_with_a_number_in_parentheses() {
    check_link("{root}/App(2)/A.cs(4,5)", Some("App(2)/A.cs"));
    check_link("{root}/App(2)-test/A.cs(4,5)", Some("App(2)-test/A.cs"));
}

#[test]
fn external_link_never_falls_back_to_a_local_file() {
    check_link(r"C:\Outside\Other A.cs(4,5)", None);
    check_link("/outside/Other A.cs(4,5)", None);
}

#[test]
fn relative_links_skip_introductory_words_and_keep_the_longest_existing_path() {
    let dir = crate::testgit::temp("link-prefix");
    for name in ["Program.cs", "src/A.cs", "App Utils/A.cs", "Utils/A.cs", "A.cs"] {
        let file = dir.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    for (text, path, start, column) in [
        ("see Program.cs(4,2)", "Program.cs", 4, 2),
        ("Build FAILED. src/A.cs(4,5)", "src/A.cs", 14, 5),
        ("vedi App Utils/A.cs(4,5)", "App Utils/A.cs", 5, 5),
        ("Missing Utils/A.cs(4,5)", "Utils/A.cs", 8, 5),
    ] {
        let spans = resolve(&dir, &[text.into()]);
        assert_eq!(spans[0].len(), 1, "{text}");
        let span = &spans[0][0];
        assert_eq!((span.path.as_deref(), span.from, span.line, span.column), (Some(path), start, Some(4), Some(column)));
    }
    assert!(resolve(&dir, &["missing/Other A.cs(4,5)".into()])[0].is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sdk_key_tracks_the_real_installation_and_global_json() {
    let dir = crate::testgit::temp("sdk-key");
    let install = dir.join("install");
    std::fs::create_dir_all(&install).unwrap();
    let exe = install.join("dotnet");
    std::fs::write(&exe, "").unwrap();
    #[cfg(unix)]
    let exe = {
        let link = dir.join("dotnet");
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        link
    };
    assert!(sdk_key(&exe, &dir).is_none());
    std::fs::write(install.join("sdk"), "").unwrap();
    assert!(sdk_key(&exe, &dir).is_none());
    std::fs::remove_file(install.join("sdk")).unwrap();
    std::fs::create_dir(install.join("sdk")).unwrap();
    let installed = sdk_key(&exe, &dir).unwrap();
    assert_eq!(installed.1[0].0, std::fs::canonicalize(&exe).unwrap());
    assert_eq!(installed.1[1].1, std::fs::metadata(install.join("sdk")).unwrap().modified().ok());
    std::fs::write(dir.join("global.json"), "{}").unwrap();
    assert_ne!(Some(installed), sdk_key(&exe, &dir));
    std::fs::remove_dir_all(dir).unwrap();
}

/// REQ-413: un pacchetto per la finestra resta sotto il limite, anche con le sequenze di escape.
#[test]
fn output_batches_are_limited() {
    let mut o = Output::default();
    for i in 0..1000 {
        o.push(format!("{i:0>500}"));
    }
    let part = o.since_limited(0, 256 * 1024);
    assert!(part.lines.len() < 1000 && part.lines.len() > 400 && serde_json::to_vec(&part.lines).unwrap().len() <= 256 * 1024);
    assert!(o.since_limited(10, 1).lines.is_empty());
    let mut escaped = Output::default();
    for _ in 0..12 { escaped.push("\0".repeat(10_000)); }
    assert_eq!(escaped.since_limited(0, 256 * 1024).lines.len(), 4);
    let none = o.since_limited(10, 0);
    assert_eq!((none.start, none.lines.len()), (10, 0));
}

/// REQ-413: una riga più grande del pacchetto arriva da sola e tagliata, così le pagine avanzano sempre.
#[test]
fn a_line_larger_than_a_batch_still_advances() {
    let mut o = Output::default();
    o.push("prima".into());
    o.push_styled("x".repeat(300 * 1024), ERROR);
    o.push("dopo".into());
    let first = o.page(0, 256 * 1024);
    assert_eq!(first.lines, ["prima"]);
    let big = o.page(1, 256 * 1024);
    assert_eq!((big.start, big.lines.len(), big.styles.as_slice()), (1, 1, [ERROR].as_slice()));
    assert!(big.lines[0].ends_with('…') && serde_json::to_vec(&big.lines).unwrap().len() <= 256 * 1024);
    assert_eq!(o.page(2, 256 * 1024).lines, ["dopo"]);
    assert!(o.page(3, 256 * 1024).lines.is_empty());
}
