//! Runtime Python di techne (D48) su Monty. `monty` resta confinato in questo crate.

mod runtime;
#[cfg(test)]
mod tests;

pub use runtime::PythonRuntime;
