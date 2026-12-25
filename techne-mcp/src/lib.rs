//! Code Mode fuori da Rust: un server MCP stdio che carica un registro da `tools.json` (comandi esterni
//! o server MCP a monte) ed espone `cerca`, `firme` ed `esegui` a qualunque cliente; con una cartella dei
//! lavori anche `avvia`, `stato`, `interrompi` ed `elenca`.

mod backend;
mod jobs;
mod proc;
mod registry;
mod run;
mod server;
mod tools;
mod untrusted;
mod upstream;

pub use backend::RegistryBackend;
pub use jobs::{JobsConfig, JobsError};
pub use registry::{CommandTool, Registry, RegistryError, RegistryFile, UpstreamConfig};
pub use server::{Options, TechneMcp, executor};
pub use tools::{AVVIA, CERCA, ELENCA, ESEGUI, FIRME, INTERROMPI, STATO, outcome_text, parse_lang};
pub use upstream::{Upstream, Watcher};
