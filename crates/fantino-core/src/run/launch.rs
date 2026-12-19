//! Profili di `Properties/launchSettings.json` (REQ-342, REQ-344). Come `dotnet run`, il file può avere commenti e
//! virgole finali.
use serde_json::Value;

/// Profilo di tipo `Project`, con i valori come sono scritti.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    pub args: String,
    pub workdir: String,
    pub env: Vec<(String, String)>,
    pub application_url: String,
    pub browser: bool,
    pub launch_url: String,
}

/// I profili `Project` nell'ordine del file, o il motivo per cui il file non è valido.
pub fn parse(text: &str) -> Result<Vec<Profile>, String> {
    let json: Value = serde_json::from_str(&relax(text.trim_start_matches('\u{feff}')))
        .map_err(|e| format!("riga {}, colonna {}: JSON non valido", e.line(), e.column()))?;
    let Some(profiles) = json.get("profiles") else { return Ok(Vec::new()) };
    let profiles = profiles.as_object().ok_or("«profiles» non è un oggetto")?;
    let text = |p: &Value, key: &str| p.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut found = Vec::new();
    for (name, p) in profiles {
        if p.get("commandName").and_then(Value::as_str) != Some("Project") {
            continue;
        }
        let env = match p.get("environmentVariables") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Object(vars)) => vars.iter().map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), String::from))).collect(),
            Some(_) => return Err(format!("«environmentVariables» del profilo {name} non è un oggetto")),
        };
        found.push(Profile {
            name: name.clone(),
            args: text(p, "commandLineArgs"),
            workdir: text(p, "workingDirectory"),
            env,
            application_url: text(p, "applicationUrl"),
            browser: p.get("launchBrowser").and_then(Value::as_bool).unwrap_or(false),
            launch_url: text(p, "launchUrl"),
        });
    }
    Ok(found)
}

/// Toglie i commenti e le virgole prima di `}` e `]`, fuori dalle stringhe; le righe restano al loro posto.
fn relax(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    // Posizione in `out` dell'ultima virgola, finché dopo ci sono solo spazi.
    let mut comma: Option<usize> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '"' => {
                comma = None;
                out.push(c);
                i += 1;
                while i < chars.len() {
                    out.push(chars[i]);
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        out.push(chars[i + 1]);
                        i += 1;
                    } else if chars[i] == '"' {
                        break;
                    }
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    if chars[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
                i += 2;
                continue;
            }
            '}' | ']' => {
                if let Some(at) = comma.take() {
                    out.replace_range(at..at + 1, " ");
                }
                out.push(c);
            }
            ',' => {
                comma = Some(out.len());
                out.push(c);
            }
            c if c.is_whitespace() => out.push(c),
            _ => {
                comma = None;
                out.push(c);
            }
        }
        i += 1;
    }
    out
}
