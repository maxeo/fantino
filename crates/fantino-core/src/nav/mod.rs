//! Navigazione nel codice C# e Razor (fase 5).
mod api;
mod build;
mod ctx;
mod eval;
mod file;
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

pub use api::Unsaved;
pub use build::{Cancel, Changes, Progress, Throttle};
pub use index::{Index, Stats};
pub use result::{Lookup, Target};
pub use store::{LoadError, prune, store_dir};
pub use syntax::Kind;

#[cfg(test)]
mod tests_resolve;
#[cfg(test)]
mod tests_syntax;
#[cfg(test)]
mod tests_util;
