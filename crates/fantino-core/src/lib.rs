//! Logica di Fantino, indipendente dall'interfaccia.
pub mod blame;
pub mod branch;
pub mod build;
pub mod browse;
pub mod commit;
pub mod csproj;
pub mod discard;
pub mod document;
pub mod entries;
pub mod files;
pub mod git;
pub mod history;
pub mod info;
pub mod nav;
pub mod nuget;
pub mod preview;
pub mod process;
pub mod pull;
pub mod push;
pub mod recent;
pub mod repo;
pub mod search;
pub mod solution;
pub mod startup;
pub mod text;
pub mod trash;
#[cfg(test)]
mod testgit;
