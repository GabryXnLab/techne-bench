//! Esecutore TypeScript con controllo statico prima di eseguire (K4.2): un programma che non compila
//! o che chiama strumenti con nomi o argomenti sbagliati non parte (nessuna chiamata, nessun effetto) e
//! torna al modello con tutti i problemi e le firme; le correzioni sicure di K2.3 si applicano e il
//! programma corretto gira nello stesso giro.

use std::sync::Arc;

use techne_core::{ErrorKind, Executor, Gate, Lang, Limits, RunOutcome, ScriptError, ToolSpec};

use crate::check::{Fix, FixKind, check, render};
use crate::{CompileError, ErrorKind as CompileKind, compile_py, compile_ts, emit_js};

pub struct CheckedExecutor<E> {
    inner: E,
    tools: Vec<ToolSpec>,
    /// Funzioni globali dell'host che non sono strumenti (`leggi_file`…).
    builtins: Vec<String>,
}

impl<E: Executor> CheckedExecutor<E> {
    pub fn new(inner: E, tools: Vec<ToolSpec>, builtins: Vec<String>) -> Self {
        CheckedExecutor { inner, tools, builtins }
    }

    fn rejected(&self, kind: ErrorKind, message: String) -> RunOutcome {
        RunOutcome {
            lang: self.inner.lang(),
            stdout: String::new(),
            truncated: 0,
            value: None,
            calls: Vec::new(),
            proposals: Vec::new(),
            unverified: Vec::new(),
            fixes: Vec::new(),
            error: Some(ScriptError::new(kind, message)),
        }
    }
}

fn compile_message(errors: &[CompileError]) -> String {
    let lines: Vec<String> = errors.iter().map(|e| format!("- {e}")).collect();
    format!("Il programma non compila ({} errori):\n{}", errors.len(), lines.join("\n"))
}

/// Una correzione come la legge il modello.
pub fn fix_text(f: &Fix) -> String {
    let what = match &f.kind {
        FixKind::RenameTool { from, to } => format!("strumento `{from}` letto come `{to}`"),
        FixKind::RenameArg { from, to } => format!("parametro `{from}` di `{}` letto come `{to}`", f.tool),
    };
    format!("riga {}: {what}", f.line)
}

impl<E: Executor> Executor for CheckedExecutor<E> {
    fn lang(&self) -> Lang {
        self.inner.lang()
    }

    fn execute(&self, program: &str, gate: &Arc<Gate>, limits: &Limits) -> RunOutcome {
        let (ir, fixes) = match self.analyse(program) {
            Ok(x) => x,
            Err(o) => return *o,
        };
        if fixes.is_empty() {
            return self.inner.execute(program, gate, limits);
        }
        // Non c'è un generatore di Python dall'IR (solo `emit_js`): le correzioni non si applicano, tornano al
        // modello come proposte, che è comunque prima di qualunque chiamata.
        if self.inner.lang() == Lang::Python {
            let list: Vec<String> = fixes.iter().map(|f| format!("- {}", fix_text(f))).collect();
            return self.rejected(ErrorKind::ToolNotAllowed, format!("Il programma non è stato eseguito; correggi così:\n{}", list.join("\n")));
        }
        let mut out = self.inner.execute(&emit_js(&ir), gate, limits);
        out.fixes = fixes.iter().map(fix_text).collect();
        out
    }
}

impl<E: Executor> CheckedExecutor<E> {
    /// Compila e controlla: l'IR (con le correzioni sicure applicate) o l'esito di rifiuto.
    pub(crate) fn analyse(&self, program: &str) -> Result<(crate::Program, Vec<Fix>), Box<RunOutcome>> {
        let compiled = if self.inner.lang() == Lang::Python { compile_py(program) } else { compile_ts(program) };
        let mut ir = match compiled {
            Ok(p) => p,
            Err(errors) => {
                let all_syntax = errors.iter().all(|e| e.kind == CompileKind::Syntax);
                let kind = if all_syntax { ErrorKind::Syntax } else { ErrorKind::Unsupported };
                return Err(Box::new(self.rejected(kind, compile_message(&errors))));
            }
        };
        let builtins: Vec<&str> = self.builtins.iter().map(String::as_str).collect();
        let report = check(&mut ir, &self.tools, &builtins);
        if !report.issues.is_empty() {
            return Err(Box::new(self.rejected(ErrorKind::ToolNotAllowed, render(&report, &self.tools))));
        }
        Ok((ir, report.fixes))
    }

    pub(crate) fn inner(&self) -> &E {
        &self.inner
    }
}

#[cfg(test)]
#[path = "checked_tests.rs"]
mod tests;
