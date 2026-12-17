//! File di progetto .NET e `Directory.Build.props` (REQ-525): nome, namespace, riferimenti e `using` del progetto.
//! MSBuild non si valuta: le proprietà con `$(...)` restano scritte e le condizioni valgono come vere.

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ProjectFile {
    pub root_ns: Option<String>,
    pub assembly: Option<String>,
    /// Progetti referenziati, come percorsi relativi alla root con `/`.
    pub refs: Vec<String>,
    /// Elementi `<Using>`: (namespace o tipo, alias, statico).
    pub usings: Vec<(String, String, bool)>,
    pub implicit: bool,
    /// SDK del progetto, per esempio `Microsoft.NET.Sdk.Web`, senza versione.
    pub sdk: String,
}

/// Namespace di `ImplicitUsings` secondo l'SDK: sono di .NET, ma il codice del progetto dichiara spesso classi di
/// estensione in questi namespace (per esempio `Microsoft.Extensions.DependencyInjection`), quindi servono (REQ-538).
pub(crate) fn implicit_usings(sdk: &str) -> Vec<&'static str> {
    let mut v = vec!["System", "System.Collections.Generic", "System.IO", "System.Linq", "System.Net.Http", "System.Threading", "System.Threading.Tasks"];
    let hosting = ["Microsoft.Extensions.Configuration", "Microsoft.Extensions.DependencyInjection", "Microsoft.Extensions.Hosting", "Microsoft.Extensions.Logging"];
    match sdk {
        "Microsoft.NET.Sdk.Web" => {
            v.extend(["System.Net.Http.Json", "Microsoft.AspNetCore.Builder", "Microsoft.AspNetCore.Hosting", "Microsoft.AspNetCore.Http", "Microsoft.AspNetCore.Routing"]);
            v.extend(hosting);
        }
        "Microsoft.NET.Sdk.Worker" => v.extend(hosting),
        "Microsoft.NET.Sdk.BlazorWebAssembly" => {
            v.extend(["System.Net.Http.Json", "Microsoft.AspNetCore.Components.Forms", "Microsoft.AspNetCore.Components.Routing", "Microsoft.AspNetCore.Components.Web"]);
            v.extend(["Microsoft.AspNetCore.Components.Web.Virtualization", "Microsoft.AspNetCore.Components.WebAssembly.Http", "Microsoft.JSInterop"]);
            v.extend(["Microsoft.Extensions.Configuration", "Microsoft.Extensions.DependencyInjection", "Microsoft.Extensions.Logging"]);
        }
        _ => {}
    }
    v
}

/// Normalizza `a/b/../c` in `a/c`; `None` se esce dalla root.
pub(crate) fn normalize(path: &str) -> Option<String> {
    let mut out: Vec<&str> = vec![];
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            p => out.push(p),
        }
    }
    Some(out.join("/"))
}

/// Cartella di un percorso relativo, `""` per la root.
pub(crate) fn dir_of(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |x| x.0)
}

/// Legge un file di progetto o di proprietà; `rel` è il suo percorso relativo alla root.
pub(crate) fn parse(rel: &str, text: &str) -> ProjectFile {
    let mut p = ProjectFile::default();
    let Ok(doc) = roxmltree::Document::parse_with_options(text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }) else {
        return p;
    };
    let dir = dir_of(rel);
    let sdk_of = |s: &str| s.split(';').next().unwrap_or("").split('/').next().unwrap_or("").trim().to_string();
    p.sdk = doc.root_element().attribute("Sdk").map(sdk_of).unwrap_or_default();
    for n in doc.descendants().filter(|n| n.is_element()) {
        if p.sdk.is_empty() && matches!(n.tag_name().name(), "Sdk" | "Import") {
            if let Some(s) = n.attribute("Name").or(n.attribute("Sdk")) {
                p.sdk = sdk_of(s);
            }
        }
        let value = || n.text().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
        match n.tag_name().name() {
            "RootNamespace" => p.root_ns = value().or(p.root_ns.take()),
            "AssemblyName" => p.assembly = value().or(p.assembly.take()),
            "ImplicitUsings" => p.implicit = value().is_some_and(|v| v.eq_ignore_ascii_case("enable") || v.eq_ignore_ascii_case("true")),
            "ProjectReference" => {
                if let Some(inc) = n.attribute("Include") {
                    let joined = if dir.is_empty() { inc.to_string() } else { format!("{dir}/{inc}") };
                    if let Some(r) = normalize(&joined) {
                        p.refs.push(r);
                    }
                }
            }
            "Using" => {
                if let Some(inc) = n.attribute("Include") {
                    let alias = n.attribute("Alias").unwrap_or("").to_string();
                    let stat = n.attribute("Static").is_some_and(|s| s.eq_ignore_ascii_case("true"));
                    p.usings.push((inc.trim().to_string(), alias, stat));
                }
            }
            _ => {}
        }
    }
    p
}

/// Vero per i file di progetto .NET letti dall'indice.
pub(crate) fn is_project(rel: &str) -> bool {
    let l = rel.to_ascii_lowercase();
    l.ends_with(".csproj")
}

pub(crate) fn is_props(rel: &str) -> bool {
    rel.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case("Directory.Build.props"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legge_un_file_di_progetto() {
        let t = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <RootNamespace>Sistema.Web</RootNamespace>
    <AssemblyName>$(MSBuildProjectName).Dll</AssemblyName>
    <ImplicitUsings>enable</ImplicitUsings>
  </PropertyGroup>
  <ItemGroup Condition="'$(X)' == 'Y'">
    <ProjectReference Include="..\Sistema.Dati\Sistema.Dati.csproj" />
    <Using Include="Sistema.Comune" />
    <Using Include="Sistema.Calcoli.Iva" Static="true" />
    <Using Include="System.Text.Json.JsonSerializer" Alias="Json" />
  </ItemGroup>
</Project>"#;
        let p = parse("src/Sistema.Web/Sistema.Web.csproj", t);
        assert_eq!(p.root_ns.as_deref(), Some("Sistema.Web"));
        assert_eq!(p.assembly.as_deref(), Some("$(MSBuildProjectName).Dll"));
        assert!(p.implicit);
        assert_eq!(p.sdk, "Microsoft.NET.Sdk");
        assert_eq!(p.refs, ["src/Sistema.Dati/Sistema.Dati.csproj"]);
        assert_eq!(p.usings[1], ("Sistema.Calcoli.Iva".into(), "".into(), true));
        assert_eq!(p.usings[2].1, "Json");
        assert_eq!(parse("a.csproj", "<non xml"), ProjectFile::default());
        assert_eq!(normalize("a/../../b"), None);
    }
}
