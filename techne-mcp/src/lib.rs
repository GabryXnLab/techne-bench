//! Code Mode fuori da Rust: un server MCP stdio che carica un registro da `tools.json` (comandi esterni
//! o server MCP a monte) ed espone `cerca`, `firme` ed `esegui` a qualunque cliente.

mod backend;
mod registry;
mod server;
mod tools;
mod upstream;

pub use backend::RegistryBackend;
pub use registry::{CommandTool, Registry, RegistryError, RegistryFile, UpstreamConfig};
pub use server::{Options, TechneMcp, executor};
pub use tools::{CERCA, ESEGUI, FIRME, outcome_text, parse_lang};
pub use upstream::{Upstream, Watcher};
