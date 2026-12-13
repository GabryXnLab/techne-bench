//! Compilatore di Code Mode (D49, K2): il programma che un agente scrive in una lingua familiare
//! (sottoinsieme di TypeScript; Python in K2.6) diventa un IR di chiamate e valori, su cui il
//! controllo contro le firme (K2.3), il flusso e la provenienza (K2.4) lavorano prima di eseguire.
//! Puro: niente I/O né orologio.

pub mod check;
mod check_render;
mod check_schema;
pub mod flow;
mod flow_eval;
mod checked;
pub mod diff;
mod repl;
pub mod emit_js;
pub mod ir;
mod lower;
mod lower_py;
pub mod prov;
mod prov_expr;
mod prov_stmt;
mod prov_val;
mod scan;
pub mod visit;
pub mod visit_mut;

use std::fmt;

pub use check::{CheckReport, Fix, FixKind, Issue, IssueKind, check, render};
pub use checked::{CheckedExecutor, fix_text};
pub use diff::{Change, diff};
pub use repl::ReplState;
pub use emit_js::emit_js;
pub use ir::Program;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Il parser non capisce il testo.
    Syntax,
    /// Costrutto valido nella lingua ma fuori dal sottoinsieme.
    Unsupported,
    /// Nome usato come valore senza essere dichiarato né globale.
    Unbound,
}

/// Un errore con la riga (da 1) e, per i costrutti fuori sottoinsieme, la forma ammessa da usare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub line: u32,
    pub kind: ErrorKind,
    pub message: String,
    pub allowed: Option<&'static str>,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "riga {}: {}", self.line, self.message)?;
        if let Some(a) = self.allowed {
            write!(f, " (forma ammessa: {a})")?;
        }
        Ok(())
    }
}

impl std::error::Error for CompileError {}

/// Compila un programma TypeScript; gli errori sono tutti quelli trovati, in ordine di riga.
pub fn compile_ts(src: &str) -> Result<Program, Vec<CompileError>> {
    lower::typescript(src)
}

/// Compila un programma Python (sottoinsieme, K2.6) nello stesso IR di `compile_ts`: gli argomenti per
/// nome di `strumento(x=1)` diventano l'unico oggetto `{x: 1}` che TypeScript scrive per `strumento({x: 1})`.
pub fn compile_py(src: &str) -> Result<Program, Vec<CompileError>> {
    lower_py::python(src)
}

#[cfg(test)]
mod diff_tests;
#[cfg(test)]
mod python_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod repl_tests;
#[cfg(test)]
mod prov_tests;
#[cfg(test)]
mod tests;
