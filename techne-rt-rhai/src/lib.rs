//! Runtime Rhai di techne (D48): [`RhaiRuntime`] esegue un programma Rhai chiamando gli strumenti del
//! ponte come funzioni globali. `rhai` resta confinato in questo crate e in `athena-ext`, che ne riusa
//! l'engine ([`sandbox_engine`]).

mod engine;
mod runtime;
pub mod sandbox;
#[cfg(test)]
mod tests;

pub use engine::{EngineLimits, sandbox_engine};
pub use runtime::RhaiRuntime;
