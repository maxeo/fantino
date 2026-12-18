use super::*;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fantino-refs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// REQ-449, REQ-455, REQ-456: versione fissa, fluttuante, in una proprietà, con condizione e su più righe.
#[test]
fn reads_references_properties_and_conditions() {
    let dir = folder("progetto");
    write(&dir, "src/App/App.csproj", "\u{feff}<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <AlfaVersion>1.0.0</AlfaVersion>\n  </PropertyGroup>\n  <ItemGroup>\n    <PackageReference Include=\"Alfa\" Version=\"$(AlfaVersion)\" />\n    <PackageReference Include=\"Beta\" Version=\"1.*\" />\n    <PackageReference Update=\"Beta\" PrivateAssets=\"all\" />\n    <PackageReference Include=\"Delta\">\n      <Version>[2.0,3.0)</Version>\n    </PackageReference>\n  </ItemGroup>\n  <ItemGroup Condition=\"'$(TargetFramework)' == 'net10.0-windows'\">\n    <PackageReference Include=\"Gamma\" Version=\"1.2.0\" Condition=\"'$(Os)' != ''\" />\n  </ItemGroup>\n</Project>\n");
    let p = read(&dir, "src/App/App.csproj");
    assert_eq!(p.name, "App");
    let ids: Vec<_> = p.references.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["Alfa", "Beta", "Delta", "Gamma"]);
    let alfa = &p.references[0];
    assert_eq!((alfa.written.as_deref(), alfa.version.as_deref(), alfa.property.as_deref()), (Some("$(AlfaVersion)"), Some("1.0.0"), Some("AlfaVersion")));
    assert_eq!(alfa.property_place, Some(Place { file: "src/App/App.csproj".into(), line: 3 }));
    assert_eq!(alfa.place.line, 6);
    assert_eq!(p.references[1].version.as_deref(), Some("1.*"));
    assert_eq!((p.references[2].version.as_deref(), p.references[2].version_place.as_ref().map(|v| v.line)), (Some("[2.0,3.0)"), Some(10)));
    assert_eq!(p.references[3].conditions, ["'$(TargetFramework)' == 'net10.0-windows'", "'$(Os)' != ''"]);
    assert!(p.packages_config.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-455: proprietà non trovata, definita solo sotto condizione o con altre espressioni.
#[test]
fn unknown_properties_have_no_version() {
    let dir = folder("proprieta");
    write(&dir, "A.csproj", r#"<Project><PropertyGroup Condition="'$(X)' == ''"><Solo>1.0.0</Solo><Doppia>$(Solo)-x</Doppia></PropertyGroup>
<ItemGroup><PackageReference Include="Uno" Version="$(Manca)" /><PackageReference Include="Due" Version="$(Solo)" /><PackageReference Include="Tre" Version="$(Solo).1" /></ItemGroup></Project>"#);
    let p = read(&dir, "A.csproj");
    for r in &p.references {
        assert_eq!(r.version, None, "{}", r.id);
        assert_eq!(r.property_place, None, "{}", r.id);
    }
    assert_eq!(p.references[0].property.as_deref(), Some("Manca"));
    assert_eq!(p.references[2].property, None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-470: gestione centralizzata, `VersionOverride`, proprietà nel `Directory.Build.props` e riferimenti nei file
/// importati da MSBuild.
#[test]
fn reads_central_versions_and_imported_files() {
    let dir = folder("centrale");
    write(&dir, "Directory.Build.props", "<Project>\n  <PropertyGroup>\n    <SerilogVersion>4.0.0</SerilogVersion>\n  </PropertyGroup>\n  <ItemGroup>\n    <PackageReference Include=\"Analisi\" />\n  </ItemGroup>\n</Project>\n");
    write(&dir, "Directory.Packages.props", "<Project>\n  <PropertyGroup>\n    <ManagePackageVersionsCentrally>true</ManagePackageVersionsCentrally>\n  </PropertyGroup>\n  <ItemGroup>\n    <PackageVersion Include=\"Serilog\" Version=\"$(SerilogVersion)\" />\n    <PackageVersion Include=\"Analisi\" Version=\"2.0.0\" />\n    <PackageVersion Include=\"Json\" Version=\"13.0.1\" />\n  </ItemGroup>\n</Project>\n");
    write(&dir, "src/Lib/Lib.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <PackageReference Include=\"serilog\" />\n    <PackageReference Include=\"Json\" VersionOverride=\"12.0.3\" />\n  </ItemGroup>\n</Project>\n");
    let p = read(&dir, "src/Lib/Lib.csproj");
    let by = |id: &str| p.references.iter().find(|r| r.id == id).unwrap();
    assert_eq!(by("Analisi").place.file, "Directory.Build.props");
    assert_eq!(by("Analisi").version.as_deref(), Some("2.0.0"));
    let serilog = by("serilog");
    assert_eq!((serilog.version.as_deref(), serilog.property.as_deref()), (Some("4.0.0"), Some("SerilogVersion")));
    assert_eq!(serilog.version_place, Some(Place { file: "Directory.Packages.props".into(), line: 6 }));
    assert_eq!(serilog.property_place, Some(Place { file: "Directory.Build.props".into(), line: 3 }));
    assert_eq!(by("Json").version.as_deref(), Some("12.0.3"));
    assert_eq!(by("Json").version_place.as_ref().map(|v| v.file.as_str()), Some("src/Lib/Lib.csproj"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// REQ-457: i pacchetti di `packages.config` si leggono a parte.
#[test]
fn reads_packages_config() {
    let dir = folder("classico");
    write(&dir, "Vecchio/Vecchio.csproj", r#"<Project ToolsVersion="15.0" xmlns="http://schemas.microsoft.com/developer/msbuild/2003"><ItemGroup><Compile Include="A.cs" /></ItemGroup></Project>"#);
    write(&dir, "Vecchio/packages.config", "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<packages>\n  <package id=\"Newtonsoft.Json\" version=\"12.0.3\" targetFramework=\"net48\" />\n</packages>\n");
    let p = read(&dir, "Vecchio/Vecchio.csproj");
    assert!(p.references.is_empty());
    assert_eq!(p.packages_config, Some(vec![ConfigPackage { id: "Newtonsoft.Json".into(), version: "12.0.3".into() }]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn paths_outside_the_project_stay_absolute() {
    let root = Path::new("/progetti/app");
    assert_eq!(shown(root, Path::new("/progetti/app/src/A.csproj")), "src/A.csproj");
    assert_eq!(shown(root, Path::new("/progetti/Directory.Build.props")), Path::new("/progetti/Directory.Build.props").to_string_lossy());
}
