//! Un file Razor come classe C#: il componente con i membri di `@code`, le proprietà di `@inject`, i parametri di
//! `@typeparam` e un corpo con le parti C# del markup (REQ-541, REQ-542, REQ-546).
use super::build::Cancel;
use super::lex::{K, Tok};
use super::razor_scan::{Scan, Tag};
use super::syntax::{Body, Decl, Kind, NONE, Parser, Syntax, Using, UsingKind, m};
use super::typ::{parse_type, text};

/// Ciò che un file Razor aggiunge alla struttura C#.
#[derive(Debug, Default, Clone)]
pub(crate) struct RazorInfo {
    pub tags: Vec<Tag>,
    /// Intervalli di token in posizione di tipo: `@inherits`, `@implements`, `@layout`, `@model`, `@inject`.
    pub type_toks: Vec<(u32, u32)>,
    /// Token delle direttive `@using` e `@namespace`: nomi di namespace (REQ-558).
    pub ns_toks: Vec<(u32, u32)>,
    /// `@namespace` del file.
    pub namespace: Option<String>,
    /// Token del corpo della pagina.
    pub render: (u32, u32),
    /// Tipo di `@model` in un file `.cshtml`: è il tipo di `Model`.
    pub model: Option<String>,
}

/// Struttura di un file `.razor` (`component`) o `.cshtml`. `stem` è il nome del file senza estensione.
#[cfg(test)]
pub(crate) fn parse<'a>(src: &'a str, stem: &str, component: bool) -> (Syntax<'a>, RazorInfo) {
    parse_until(src, stem, component, None)
}

/// Come `parse`, fermandosi presto con `stop`: allora il risultato è parziale e va scartato.
pub(crate) fn parse_until<'a>(src: &'a str, stem: &str, component: bool, stop: Option<Cancel<'a>>) -> (Syntax<'a>, RazorInfo) {
    let sc = Scan::new(src, !component).until(stop).run();
    let mut toks: Vec<Tok<'a>> = sc.head;
    let synth = |t: &'static str, p: usize| Tok { k: K::Punct, t, s: p as u32, e: p as u32, cond: 0 };
    let open = toks.len();
    toks.push(synth("{", 0));
    toks.extend(sc.members);
    let members_end = toks.len();
    toks.push(synth("{", src.len()));
    toks.extend(sc.render);
    let render_end = toks.len();
    toks.push(synth("}", src.len()));
    toks.push(synth("}", src.len()));
    let mut info = RazorInfo { tags: sc.tags, render: (members_end as u32 + 1, render_end as u32), ..Default::default() };
    let mut p = Parser::new(toks);
    let comp = p.push_decl(Decl {
        name: if component { stem.to_string() } else { String::new() },
        kind: if component { Kind::Component } else { Kind::Class },
        tok: NONE,
        pos: 0,
        parent: NONE,
        ns: String::new(),
        mods: m::PARTIAL,
        arity: 0,
        ty: String::new(),
        bases: vec![],
        params: vec![],
        cond: 0,
        span: (0, p.s.toks.len() as u32),
        body: (open as u32, p.s.toks.len() as u32 - 1),
        end: 0,
    });
    let mut bases: (Option<String>, Vec<String>) = (None, vec![]);
    let mut injects = vec![];
    for &(w, from, to) in &sc.directives {
        let (from, to) = (from as usize, to as usize);
        if from >= to {
            continue;
        }
        let t = &p.s.toks;
        // Il `;` che può chiudere la direttiva (`@using Madre = N.Base;`) non fa parte del nome.
        let to = if to > from + 1 && t[to - 1].is(";") { to - 1 } else { to };
        match w {
            "using" => {
                info.ns_toks.push((from as u32, to as u32));
                let (kind, alias, start) = if t[from].is("static") {
                    (UsingKind::Static, String::new(), from + 1)
                } else if t[from].ident() && t.get(from + 1).is_some_and(|x| x.is("=")) {
                    (UsingKind::Alias, t[from].t.to_string(), from + 2)
                } else {
                    (UsingKind::Namespace, String::new(), from)
                };
                let target = text(t, start, to);
                p.s.usings.push(Using { kind, global: false, alias, target, tok: start as u32 });
            }
            "namespace" => {
                info.ns_toks.push((from as u32, to as u32));
                info.namespace = Some(text(t, from, to));
            }
            "inherits" => {
                info.type_toks.push((from as u32, to as u32));
                bases.0 = Some(text(t, from, to));
            }
            "implements" => {
                info.type_toks.push((from as u32, to as u32));
                let mut k = from;
                while let Some(e) = parse_type(t, k).filter(|&e| e <= to) {
                    bases.1.push(text(t, k, e));
                    k = e + 1;
                }
            }
            "layout" => info.type_toks.push((from as u32, to as u32)),
            "model" => {
                info.type_toks.push((from as u32, to as u32));
                info.model = Some(text(t, from, to));
            }
            "inject" => {
                if let Some(e) = parse_type(t, from).filter(|&e| e < to && t[e].ident()) {
                    info.type_toks.push((from as u32, e as u32));
                    injects.push((e, text(t, from, e), from));
                }
            }
            "typeparam" => {
                // I vincoli `where T : Tipo` sono usi di tipi.
                if let Some(w) = (from..to).find(|&k| t[k].is(":")) {
                    info.type_toks.push((w as u32 + 1, to as u32));
                }
                if t[from].ident() {
                    let d = p.decl(from, Kind::TypeParameter, comp, "", 0, from);
                    p.push_decl(d);
                    p.s.decls[comp as usize].arity += 1;
                }
            }
            _ => {}
        }
    }
    for (name, ty, start) in injects {
        let mut d = p.decl(name, Kind::Property, comp, "", m::INJECT, start);
        d.ty = ty;
        d.end = p.s.decls.len() as u32 + 1;
        p.push_decl(d);
    }
    p.members_of(open + 1, members_end, comp, "");
    let n = p.s.decls.len() as u32;
    let c = &mut p.s.decls[comp as usize];
    c.end = n;
    c.bases = bases.0.into_iter().chain(bases.1).collect();
    p.s.bodies.push(Body { owner: comp, from: info.render.0, to: info.render.1 });
    (p.s, info)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(s: &Syntax) -> Vec<String> {
        s.decls.iter().map(|d| format!("{:?} {}", d.kind, d.name)).collect()
    }

    #[test]
    fn reads_members_directives_and_tags() {
        let src = r#"@page "/ordini"
@using Sistema.Ordini
@inherits BaseOrdini<int>
@implements IDisposable
@inject IServizio Servizio
@typeparam TElemento where TElemento : class
<h1 class="titolo">Ordini @Titolo</h1>
@if (mostra) {
    <Riepilogo Totale="@totale" Titolo="Ciao" Elementi="lista" @bind-Valore="valore" OnSalva="Salva">
        <Intestazione>@context.Nome</Intestazione>
    </Riepilogo>
}
@code {
    [Parameter] public string Titolo { get; set; } = "";
    private int totale;
    void Salva() { var x = 1; }
}
"#;
        let (s, info) = parse(src, "Ordini", true);
        assert_eq!(names(&s), ["Component Ordini", "TypeParameter TElemento", "Property Servizio", "Property Titolo", "Field totale", "Method Salva"]);
        assert_eq!(s.decls[0].bases, ["BaseOrdini<int>", "IDisposable"]);
        assert_eq!(s.decls[3].mods & m::PARAMETER, m::PARAMETER);
        assert_eq!(s.usings[0].target, "Sistema.Ordini");
        let tags: Vec<_> = info.tags.iter().map(|t| (t.name.as_str(), t.parent)).collect();
        assert_eq!(tags, [("Riepilogo", NONE), ("Intestazione", 0)]);
        let attrs: Vec<_> = info.tags[0].attrs.iter().map(|a| (a.name.as_str(), a.value.is_some())).collect();
        assert_eq!(attrs, [("Totale", false), ("Titolo", true), ("Elementi", true), ("Valore", false), ("OnSalva", true)]);
        assert_eq!(&src[info.tags[0].attrs[3].pos as usize..][..6], "Valore");
        // Le parti C# del markup sono token del corpo.
        let render: Vec<&str> = s.toks[info.render.0 as usize..info.render.1 as usize].iter().filter(|t| !t.synth()).map(|t| t.t).collect();
        assert!(render.starts_with(&["Titolo", "if", "(", "mostra", ")", "{", "totale"]), "{render:?}");
        assert!(render.contains(&"context") && render.contains(&"valore") && !render.contains(&"titolo"));
    }

    #[test]
    fn block_braces_and_markup_in_code() {
        let src = "@{ var a = 1; }\n<p>@a</p>\n@foreach (var x in Elenco) { <li>@x.Nome</li> @{ var y = x; } }\n@code { RenderFragment F => @<b>@Nome</b>; }";
        let (s, info) = parse(src, "P", true);
        let render: Vec<&str> = s.toks[info.render.0 as usize..info.render.1 as usize].iter().map(|t| t.t).collect();
        assert_eq!(render.join(" "), "var a = 1 ; a ; foreach ( var x in Elenco ) { x . Nome ; ; { var y = x ; } }");
        assert_eq!(names(&s), ["Component P", "Property F"]);
    }
}
