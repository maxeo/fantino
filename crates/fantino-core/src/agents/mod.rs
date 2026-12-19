//! Comandi per gli agenti (REQ-372 - REQ-404): riga di comando, server MCP e parti che non dipendono dall'interfaccia.
pub mod args;
pub mod cli;
pub mod confine;
pub mod diff;
pub mod find;
pub mod mcp;
pub mod outcome;
pub mod peer;
pub mod place;
pub mod queue;
pub mod read;
pub mod tour;
pub mod wire;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_mcp;
#[cfg(test)]
mod tests_safety;
