use super::*;
use crate::testgit::temp;
use std::path::PathBuf;

const OLD: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003">
  <PropertyGroup>
    <OutputType>WinExe</OutputType>
  </PropertyGroup>
  <ItemGroup>
    <Reference Include="System" />
  </ItemGroup>
  <ItemGroup>
    <Compile Include="Cassa.cs" />
    <Compile Include="Forme\Scheda.cs">
      <SubType>Form</SubType>
    </Compile>
    <Compile Include="Forme\Scheda.Designer.cs">
      <DependentUpon>Scheda.cs</DependentUpon>
    </Compile>
    <Compile Include="Program.cs" />
  </ItemGroup>
  <ItemGroup>
    <EmbeddedResource Include="Forme\Scheda.resx">
      <DependentUpon>Scheda.cs</DependentUpon>
    </EmbeddedResource>
  </ItemGroup>
  <ItemGroup>
    <None Include="App.config" />
  </ItemGroup>
  <Import Project="$(MSBuildToolsPath)\Microsoft.CSharp.targets" />
</Project>
"#;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = Dir(temp(name));
        d.write("App/App.csproj", &format!("\u{feff}{}", OLD.replace('\n', "\r\n")));
        for f in ["Cassa.cs", "Program.cs", "App.config", "Forme/Scheda.cs", "Forme/Scheda.Designer.cs", "Forme/Scheda.resx"] {
            d.write(&format!("App/{f}"), "");
        }
        d
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    /// Righe tolte e aggiunte al file di progetto; il resto, con codifica e fine riga, deve essere identico.
    fn diff(&self) -> (Vec<String>, Vec<String>) {
        let now = fs::read_to_string(self.0.join("App/App.csproj")).unwrap();
        assert!(now.starts_with('\u{feff}') && !now.replace("\r\n", "").contains('\n'), "codifica o fine riga cambiati");
        let now = now.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        Document::parse(&now).unwrap();
        let (mut a, mut b): (Vec<&str>, Vec<&str>) = (OLD.lines().collect(), now.lines().collect());
        a.retain(|l| if let Some(i) = b.iter().position(|x| x == l) { b.remove(i); false } else { true });
        (a.iter().map(|l| l.trim().to_string()).collect(), b.iter().map(|l| l.trim().to_string()).collect())
    }

    fn rename(&self, moves: &[(&str, &str)]) -> Report {
        let moves: Vec<Move> = moves.iter().map(|(a, b)| Move { from: a.to_string(), to: b.to_string() }).collect();
        for m in &moves {
            fs::create_dir_all(self.0.join(parent_of(&m.to))).unwrap();
            fs::rename(self.0.join(&m.from), self.0.join(&m.to)).unwrap();
        }
        moved(&self.0, &moves, &[])
    }
}

/// REQ-292: file creati, ciascuno con il suo tipo, accanto agli altri e in ordine.
#[test]
fn aggiunge_i_file_creati() {
    let d = Dir::new("progetto-nuovi");
    for f in ["Banco.cs", "Forme/Scheda.it.resx", "note.txt", "R&D;1.cs", "Forme/Altro.Designer.cs"] {
        d.write(&format!("App/{f}"), "");
        assert_eq!(added(&d.0, &format!("App/{f}"), &[]), Report::default());
    }
    let (gone, new) = d.diff();
    assert!(gone.is_empty(), "{gone:?}");
    assert_eq!(new, [
        r#"<Compile Include="Banco.cs" />"#, r#"<Compile Include="Forme\Altro.Designer.cs" />"#, r#"<Compile Include="R&amp;D%3B1.cs" />"#,
        r#"<EmbeddedResource Include="Forme\Scheda.it.resx">"#, "<DependentUpon>Scheda.cs</DependentUpon>", "</EmbeddedResource>",
        r#"<None Include="note.txt" />"#,
    ]);
    let text = fs::read_to_string(d.0.join("App/App.csproj")).unwrap();
    assert!(text.contains("<ItemGroup>\r\n    <Compile Include=\"Banco.cs\" />\r\n    <Compile Include=\"Cassa.cs\" />\r\n"), "{text}");
}

/// REQ-292: rinomina con i file collegati, anche in un'altra cartella.
#[test]
fn aggiorna_i_percorsi_rinominati() {
    let d = Dir::new("progetto-rinomina");
    d.rename(&[("App/Forme/Scheda.cs", "App/Forme/Modulo.cs"), ("App/Forme/Scheda.Designer.cs", "App/Forme/Modulo.Designer.cs"), ("App/Forme/Scheda.resx", "App/Forme/Modulo.resx")]);
    let (gone, new) = d.diff();
    assert_eq!(gone.len(), 5, "{gone:?}");
    assert_eq!(new, [
        r#"<Compile Include="Forme\Modulo.cs">"#, r#"<Compile Include="Forme\Modulo.Designer.cs">"#, "<DependentUpon>Modulo.cs</DependentUpon>",
        r#"<EmbeddedResource Include="Forme\Modulo.resx">"#, "<DependentUpon>Modulo.cs</DependentUpon>",
    ]);
    // Una cartella intera, e poi indietro: il file torna identico.
    d.rename(&[("App/Forme", "App/Viste/Forme")]);
    assert!(d.diff().1.iter().any(|l| l == r#"<EmbeddedResource Include="Viste\Forme\Modulo.resx">"#));
    d.rename(&[("App/Viste/Forme", "App/Forme")]);
    d.rename(&[("App/Forme/Modulo.cs", "App/Forme/Scheda.cs"), ("App/Forme/Modulo.Designer.cs", "App/Forme/Scheda.Designer.cs"), ("App/Forme/Modulo.resx", "App/Forme/Scheda.resx")]);
    assert_eq!(d.diff(), (vec![], vec![]));
    // Separato dal suo file principale, il legame si toglie.
    d.rename(&[("App/Forme/Scheda.resx", "App/Scheda.resx")]);
    let (gone, new) = d.diff();
    assert_eq!((gone.len(), new.as_slice()), (2, &[r#"<EmbeddedResource Include="Scheda.resx">"#.to_string()][..]));
}

/// REQ-292: eliminare, cambiare tipo, passare a un altro progetto.
#[test]
fn toglie_e_sposta_tra_progetti() {
    let d = Dir::new("progetto-tra-progetti");
    fs::remove_file(d.0.join("App/Cassa.cs")).unwrap();
    removed(&d.0, &["App/Cassa.cs".into()], &[]);
    assert_eq!(d.diff(), (vec![r#"<Compile Include="Cassa.cs" />"#.to_string()], vec![]));
    d.rename(&[("App/App.config", "App/App.cs")]);
    let (gone, new) = d.diff();
    assert!(gone.contains(&r#"<None Include="App.config" />"#.to_string()));
    assert_eq!(new, [r#"<Compile Include="App.cs" />"#]);
    d.write("Altro/Altro.csproj", "<Project>\n  <ItemGroup>\n    <Compile Include=\"**\\*.cs\" Exclude=\"obj\\**\" />\n  </ItemGroup>\n</Project>\n");
    d.rename(&[("App/Forme", "Altro/Forme")]);
    assert!(!fs::read_to_string(d.0.join("App/App.csproj")).unwrap().contains("Forme"));
    let other = fs::read_to_string(d.0.join("Altro/Altro.csproj")).unwrap();
    // I .cs sono già compresi dal carattere jolly; la risorsa va aggiunta.
    assert_eq!(other, "<Project>\n  <ItemGroup>\n    <Compile Include=\"**\\*.cs\" Exclude=\"obj\\**\" />\n  </ItemGroup>\n  <ItemGroup>\n    <EmbeddedResource Include=\"Forme\\Scheda.resx\">\n      <DependentUpon>Scheda.cs</DependentUpon>\n    </EmbeddedResource>\n  </ItemGroup>\n</Project>\n");
}

/// REQ-293: testo non salvato, sola lettura e contenuto illeggibile.
#[test]
fn dice_perche_non_aggiorna() {
    let d = Dir::new("progetto-avvisi");
    d.write("App/Nuovo.cs", "");
    let why = |locked: &[String]| added(&d.0, "App/Nuovo.cs", locked).0.into_iter().map(|w| (w.project, w.reason, w.file)).next();
    let expect = |r: &str| Some(("App.csproj".to_string(), r.to_string(), "Nuovo.cs".to_string()));
    assert_eq!(why(&["App/App.csproj".into()]), expect("ha testo non salvato nella sua scheda"));
    let p = d.0.join("App/App.csproj");
    let mut m = fs::metadata(&p).unwrap().permissions();
    m.set_readonly(true);
    fs::set_permissions(&p, m.clone()).unwrap();
    // L'utente root di Linux può scrivere anche un file in sola lettura: lì non c'è avviso.
    let readonly = why(&[]);
    assert!(readonly == expect("è in sola lettura") || cfg!(unix), "{readonly:?}");
    #[allow(clippy::permissions_set_readonly_false)]
    m.set_readonly(false);
    fs::set_permissions(&p, m).unwrap();
    d.write("App/App.csproj", "<Project><ItemGroup>");
    assert_eq!(why(&[]), expect("il contenuto non si può leggere"));
}

/// REQ-294: in stile SDK il progetto non cambia; si dice dove cita il vecchio percorso.
#[test]
fn segnala_chi_cita_un_file_spostato() {
    let d = Dir::new("progetto-sdk");
    let text = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <None Update=\"dati\\listino.json\" CopyToOutputDirectory=\"Always\" />\n    <Compile Remove=\"Vecchi\\**\" />\n  </ItemGroup>\n</Project>\n";
    d.write("App/App.csproj", text);
    d.write("App/dati/listino.json", "{}");
    d.write("App/dati/altro.json", "{}");
    assert_eq!(d.rename(&[("App/dati/altro.json", "App/dati/a.json")]), Report::default());
    let cite = Cite { project: "App.csproj".into(), file: "App/App.csproj".into(), path: "App/dati/listino.json".into(), line: 3 };
    assert_eq!(d.rename(&[("App/dati", "App/valori")]), (vec![], vec![cite]));
    assert_eq!(fs::read_to_string(d.0.join("App/App.csproj")).unwrap(), text);
    // Senza un file di progetto non c'è niente da fare.
    d.write("libero.cs", "");
    assert_eq!(added(&d.0, "libero.cs", &[]), Report::default());
}

#[test]
fn legge_e_scrive_i_percorsi_di_msbuild() {
    assert_eq!(plain("App", r"Forme\..\R%26D%20%28è%29.cs"), "App/R&D (è).cs");
    assert_eq!(written("App", "App/Forme/50% $x.cs"), r"Forme\50%25 %24x.cs");
    assert_eq!(plain("App", &written("App", "App/Forme/50% $x.cs")), "App/Forme/50% $x.cs");
    for (p, f, ok) in [("app/**/*.cs", "app/a/b/c.cs", true), ("app/**/*.cs", "app/c.cs", true), ("app/*.cs", "app/a/c.cs", false), ("app/a*c.cs", "app/abbc.cs", true), ("app/a.cs", "app/a.cs", true)] {
        assert_eq!(glob(p, f), ok, "{p} {f}");
    }
}

#[test]
fn conserva_inclusioni_ed_elementi_esterni() {
    let d = Dir::new("progetto-esclusioni");
    let xml = "\u{feff}<Project>\r\n  <ItemGroup>\r\n    <Compile Include=\"*.cs\" Exclude=\"Cassa.cs\" />\r\n    <None Include=\"..\\..\\App\\Cassa.cs\" />\r\n  </ItemGroup>\r\n</Project>";
    d.write("App/App.csproj", xml);
    removed(&d.0, &["App/Cassa.cs".into()], &[]);
    assert_eq!(fs::read_to_string(d.0.join("App/App.csproj")).unwrap(), xml.replace("Exclude=\"Cassa.cs\"", ""));
}
