//! Programmi aperti dalle cartelle di output dei progetti .NET da compilare (REQ-400): prima di `compila` e `avvia`
//! chiesti da un agente, un programma che tiene i file di output fa rispondere con il suo nome e il suo PID, senza
//! chiuderlo. Il file di progetto si legge senza valutare MSBuild, come per le configurazioni (scelta 18).
use crate::solution;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

/// Progetti .NET letti al massimo, per una soluzione con riferimenti in cerchio o enorme.
const MAX_PROJECTS: usize = 1000;

/// Programma aperto da una cartella di output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Holder {
    /// Nome del file del programma, per esempio `Officina.exe`.
    pub programma: String,
    pub pid: u32,
}

/// Toglie `.` e `..` senza guardare il disco.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// Percorso scritto in un file di progetto, relativo alla sua cartella, con `\` o `/`.
fn under(dir: &Path, written: &str) -> PathBuf {
    lexical(&dir.join(written.trim().replace('\\', std::path::MAIN_SEPARATOR_STR)))
}

/// Progetti riferiti con `ProjectReference` dal progetto `project`, di testo `text`.
pub fn references(project: &Path, text: &str) -> Vec<PathBuf> {
    let Ok(doc) = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')) else { return Vec::new() };
    let dir = project.parent().unwrap_or(Path::new(""));
    doc.descendants()
        .filter(|n| n.has_tag_name("ProjectReference"))
        .filter_map(|n| n.attribute("Include"))
        .filter(|i| !i.contains("$("))
        .map(|i| under(dir, i))
        .collect()
}

/// Cartelle di output del progetto `project`, di testo `text`: `bin` accanto al file e le `OutputPath` e
/// `BaseOutputPath` scritte senza proprietà di MSBuild.
pub fn outputs(project: &Path, text: &str) -> Vec<PathBuf> {
    let dir = project.parent().unwrap_or(Path::new(""));
    let mut out = vec![dir.join("bin")];
    if let Ok(doc) = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')) {
        for n in doc.descendants().filter(|n| n.has_tag_name("OutputPath") || n.has_tag_name("BaseOutputPath")) {
            if let Some(v) = n.text().map(str::trim).filter(|v| !v.is_empty() && !v.contains("$(")) {
                let p = under(dir, v);
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Cartelle di output dei progetti .NET che compila `target`: i progetti della soluzione o il progetto, con quelli che
/// riferiscono, anche indirettamente.
pub fn output_dirs(target: &Path) -> Vec<PathBuf> {
    let mut todo: Vec<PathBuf> = if solution::is_solution(target) {
        let dir = target.parent().unwrap_or(Path::new(""));
        solution::load(target).map(|s| s.projects.iter().map(|p| under(dir, &p.file)).collect()).unwrap_or_default()
    } else {
        vec![target.to_path_buf()]
    };
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    while let Some(project) = todo.pop() {
        if seen.len() >= MAX_PROJECTS || seen.contains(&project) {
            continue;
        }
        let text = std::fs::read_to_string(&project).unwrap_or_default();
        todo.extend(references(&project, &text));
        for d in outputs(&project, &text) {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        seen.push(project);
    }
    // Anche la destinazione effettiva, se la cartella passa da un collegamento o da una junction.
    let real: Vec<PathBuf> = dirs.iter().filter_map(|d| std::fs::canonicalize(d).ok()).filter(|d| !dirs.contains(d)).collect();
    dirs.extend(real);
    dirs
}

/// Percorso confrontabile: separatori `/`, senza il prefisso `\\?\` e, su Windows, in minuscolo.
fn key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/UNC/").map(|r| format!("//{r}")).unwrap_or_else(|| s.strip_prefix("//?/").unwrap_or(&s).to_string());
    let s = s.trim_end_matches('/').to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// Il primo dei processi `processes` (PID ed eseguibile) il cui eseguibile sta in una delle cartelle `dirs`.
pub fn holder(dirs: &[PathBuf], processes: &[(u32, PathBuf)]) -> Option<Holder> {
    let dirs: Vec<String> = dirs.iter().map(|d| key(d) + "/").collect();
    processes.iter().find(|(_, exe)| {
        let exe = key(exe);
        dirs.iter().any(|d| exe.starts_with(d.as_str()))
    }).map(|(pid, exe)| Holder { programma: exe.file_name().unwrap_or_default().to_string_lossy().into_owned(), pid: *pid })
}

/// Processi dell'utente con il loro eseguibile; quelli che non si leggono mancano.
#[cfg(windows)]
pub fn processes() -> Vec<(u32, PathBuf)> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
            Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        },
    };
    let mut out = Vec::new();
    // SAFETY: la fotografia dei processi si chiude alla fine; la struttura ha la dimensione che la funzione chiede.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return out;
    }
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snap, &mut e) };
    let mut buf = vec![0u16; 32_768];
    while ok != 0 {
        let pid = e.th32ProcessID;
        // SAFETY: si chiede solo di leggere il nome dell'eseguibile; la maniglia si chiude subito.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if pid > 4 && !process.is_null() {
            let mut len = buf.len() as u32;
            if unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } != 0 {
                out.push((pid, PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))));
            }
        }
        if !process.is_null() {
            unsafe { CloseHandle(process) };
        }
        ok = unsafe { Process32NextW(snap, &mut e) };
    }
    unsafe { CloseHandle(snap) };
    out
}

/// Processi con il loro eseguibile, letti da `/proc`: solo quelli dell'utente si leggono.
#[cfg(unix)]
pub fn processes() -> Vec<(u32, PathBuf)> {
    let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
    dir.flatten()
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            Some((pid, std::fs::read_link(e.path().join("exe")).ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_and_outputs_follow_the_project_folder() {
        let project = Path::new("radice").join("App").join("App.csproj");
        let text = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputPath>..\uscita\</OutputPath><BaseOutputPath>$(Altro)\bin</BaseOutputPath></PropertyGroup>
            <ItemGroup><ProjectReference Include="..\Lib\Lib.csproj" /><ProjectReference Include="$(Radice)\X.csproj" /></ItemGroup></Project>"#;
        assert_eq!(references(&project, text), vec![Path::new("radice").join("Lib").join("Lib.csproj")]);
        assert_eq!(outputs(&project, text), vec![Path::new("radice").join("App").join("bin"), Path::new("radice").join("uscita")]);
    }

    #[test]
    fn a_program_inside_an_output_folder_is_found() {
        let base = std::env::temp_dir().join("fantino-holders");
        let bin = base.join("App").join("bin");
        let exe = bin.join("Debug").join("net10.0").join(if cfg!(windows) { "App.exe" } else { "App" });
        let other = base.join("App").join("binario").join("Altro");
        let processes = vec![(10, other), (11, exe.clone())];
        assert_eq!(holder(&[bin.clone()], &processes), Some(Holder { programma: exe.file_name().unwrap().to_string_lossy().into(), pid: 11 }));
        assert_eq!(holder(&[base.join("Lib").join("bin")], &processes), None);
        if cfg!(windows) {
            let upper = PathBuf::from(exe.to_string_lossy().to_uppercase());
            assert_eq!(holder(&[bin], &[(12, upper)]).map(|h| h.pid), Some(12));
        }
    }

    #[test]
    fn a_solution_includes_the_referenced_projects() {
        let base = std::env::temp_dir().join(format!("fantino-holders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("App")).unwrap();
        std::fs::create_dir_all(base.join("Lib")).unwrap();
        std::fs::write(base.join("S.slnx"), r#"<Solution><Project Path="App/App.csproj" /></Solution>"#).unwrap();
        std::fs::write(base.join("App/App.csproj"), r#"<Project><ItemGroup><ProjectReference Include="..\Lib\Lib.csproj" /></ItemGroup></Project>"#).unwrap();
        std::fs::write(base.join("Lib/Lib.csproj"), r#"<Project><ItemGroup><ProjectReference Include="..\App\App.csproj" /></ItemGroup></Project>"#).unwrap();
        let dirs = output_dirs(&base.join("S.slnx"));
        assert!(dirs.contains(&base.join("App").join("bin")) && dirs.contains(&base.join("Lib").join("bin")), "{dirs:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn this_process_is_listed() {
        let me = std::process::id();
        assert!(processes().iter().any(|(pid, exe)| *pid == me && exe.file_name().is_some()));
    }
}
