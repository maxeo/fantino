//! Navigazione nel codice C# e Razor (fase 5, `docs/spec/srs-fase5.md`).
//!
//! L'indice tiene solo il progetto attivo; l'elenco dei file e i percorsi cambiati arrivano da fuori (nessun thread
//! di sorveglianza qui) e ogni operazione lunga riceve `cancel`, che la ferma quando restituisce vero.
//!
//! Indice (REQ-520 - REQ-535):
//! - `Index::load(dir, root)` legge l'indice salvato in `store_dir(data_dir, root)`; `LoadError::Invalid` vuol dire
//!   indice rovinato, già cancellato, da ricostruire. `Index::build(root, files, cancel, progress)` lo crea da zero.
//! - `changes(files, ...)` (elenco completo, per esempio dopo un cambio di branch) e `changes_for(paths, ...)` (solo i
//!   percorsi cambiati) leggono i file in parallelo senza toccare l'indice; `apply` li applica in un attimo, così la
//!   lettura può stare in un altro thread. `refresh` e `update` fanno le due cose insieme.
//! - `Throttle` raccoglie gli avvisi di file cambiati e dice quando rileggerli; `save(dir)` salva, `prune` cancella
//!   gli indici dei progetti non più recenti, `stats()` dà numeri e memoria.
//!
//! Comandi, con riga e colonna da 1 (colonna in unità UTF-16) e il testo delle schede non salvate (`Unsaved`):
//! - `declaration(path, line, column, unsaved) -> Lookup` per Ctrl+clic e Ctrl+B (REQ-560): `Found` con i risultati
//!   certi o possibili, `Declaration` se il nome è già una dichiarazione (si passa agli utilizzi), `None` con il
//!   messaggio per la barra di stato.
//! - `usages(path, line, column, unsaved, cancel, found) -> Result<Usages, Lookup>` per Alt+F7 (REQ-567 - REQ-570):
//!   `found` riceve le righe man mano; `Err` porta le dichiarazioni possibili da scegliere o il messaggio.
//! - `bases(...) -> Lookup` per Ctrl+U e `derived(..., cancel) -> Lookup` per Ctrl+Alt+B (REQ-571 - REQ-573).
//!
//! Ogni risultato è un `Target`: file, riga, colonna, lunghezza, testo della riga con la parte da evidenziare, genere
//! (`Kind`), certo o possibile con il motivo, progetto .NET e tipo che lo contiene.
mod api;
mod build;
mod ctx;
mod declare;
mod eval;
mod file;
mod hierarchy;
mod index;
mod infer;
mod intern;
mod lex;
mod lookup;
mod members;
mod nest;
mod overload;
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
mod tests_hierarchy;
#[cfg(test)]
mod tests_index;
#[cfg(test)]
mod tests_razor;
#[cfg(test)]
mod tests_razor_limits;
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
