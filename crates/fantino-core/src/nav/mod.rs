//! Navigazione nel codice C# e Razor (fase 5).
mod api;
mod build;
mod ctx;
mod eval;
mod file;
mod hierarchy;
mod index;
mod intern;
mod lex;
mod lookup;
mod members;
mod project;
mod razor;
mod razor_scan;
mod resolve;
mod resolve_razor;
mod result;
mod scope;
mod store;
mod syntax;
mod typ;
mod usages;

pub use api::Unsaved;
pub use build::{Cancel, Changes, Progress, Throttle};
pub use index::{Index, Stats};
pub use result::{Lookup, Target};
pub use store::{LoadError, prune, store_dir};
pub use syntax::Kind;
pub use usages::Usages;

#[cfg(test)]
mod tests_resolve;
#[cfg(test)]
mod tests_syntax;
#[cfg(test)]
mod tests_usages;
#[cfg(test)]
mod tests_util;

/// Token C# di un file con riga e locali, per capire un caso sbagliato nello strumento di prova.
#[doc(hidden)]
pub fn debug_tokens(path: &str, text: &str) -> String {
    let Some(lang) = file::Lang::of(path) else { return String::new() };
    let (s, _) = file::syntax(path, lang, text);
    let locals = scope::locals(&s);
    let mut out = String::new();
    for (i, t) in s.toks.iter().enumerate() {
        let line = text[..t.s as usize].matches('\n').count() + 1;
        let local = locals.iter().find(|l| l.tok as usize == i).map(|l| format!(" [locale {:?} {:?}]", l.scope, l.ty)).unwrap_or_default();
        out.push_str(&format!("{i} r{line} {}{}{local}\n", t.t, if t.synth() { "*" } else { "" }));
    }
    out
}
