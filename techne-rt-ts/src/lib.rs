//! Runtime TypeScript di techne (D48): oxc toglie i tipi, QuickJS (rquickjs) esegue il JavaScript.
//! `rquickjs` e `oxc_*` restano confinati in questo crate.

mod runtime;
#[cfg(test)]
mod tests;

pub use runtime::TypeScriptRuntime;
