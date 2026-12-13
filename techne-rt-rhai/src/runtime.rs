//! Runtime Rhai (CM.3): `RhaiRuntime` lega gli strumenti del ponte come funzioni globali sulla sandbox
//! di questo crate.

use std::sync::{Arc, Mutex};

use techne_core::{ErrorKind, HostApi, HostError, Lang, Limits, RawRun, ScriptError, ScriptRuntime};

use crate::EngineLimits;
use crate::sandbox::{SandboxErrorKind, SandboxFns, run_script};

#[derive(Debug, Default, Clone, Copy)]
pub struct RhaiRuntime;

/// Profondità delle espressioni: fissa, non è fra i limiti del core.
const MAX_EXPR_DEPTH: usize = 128;
const MAX_COLLECTION: usize = 1_000_000;

fn engine_limits(l: &Limits) -> EngineLimits {
    EngineLimits {
        max_operations: l.max_operations,
        max_call_depth: l.max_call_depth,
        max_expr_depth: MAX_EXPR_DEPTH,
        // Un file e una stringa non possono superare il tetto dei file; array e mappe sono limitati
        // dalla memoria richiesta, a ~16 byte per elemento.
        max_string_size: l.max_file_bytes,
        max_array_size: (l.max_memory / 16).min(MAX_COLLECTION),
        max_map_size: (l.max_memory / 16).min(MAX_COLLECTION),
    }
}

impl ScriptRuntime for RhaiRuntime {
    fn lang(&self) -> Lang {
        Lang::Rhai
    }

    fn run(&self, program: &str, host: Arc<dyn HostApi>, limits: &Limits) -> RawRun {
        let mut fns = SandboxFns::default();
        // Ultimo errore di uno strumento: se arriva allo script come eccezione non gestita, l'esito è `Tool`.
        let last_tool: Arc<Mutex<Option<String>>> = Arc::default();
        let call = |h: Arc<dyn HostApi>, last: Arc<Mutex<Option<String>>>| {
            move |name: &str, args: serde_json::Value| {
                h.call(name, &args).map_err(|e| {
                    let msg = e.to_string();
                    if let (HostError::Tool(_), Ok(mut l)) = (&e, last.lock()) {
                        *l = Some(msg.clone());
                    }
                    msg
                })
            }
        };
        for name in host.tools() {
            let f = call(Arc::clone(&host), Arc::clone(&last_tool));
            let n = name.clone();
            fns.value_fns.push((name, Arc::new(move |args| f(&n, args))));
        }
        fns.unknown = Some(Arc::new(call(Arc::clone(&host), Arc::clone(&last_tool))));
        let h = Arc::clone(&host);
        fns.str1_fns.push((
            "leggi_file".into(),
            Arc::new(move |p| h.read_file(p).map(serde_json::Value::String).map_err(|e| e.to_string())),
        ));
        let h = Arc::clone(&host);
        fns.str2_fns.push((
            "scrivi_file".into(),
            Arc::new(move |p, t| h.write_file(p, t).map(|()| serde_json::Value::Null).map_err(|e| e.to_string())),
        ));

        let h = Arc::clone(&host);
        let run = run_script(program, &engine_limits(limits), Arc::new(move || h.should_stop()), fns);
        let error = run.error.map(|e| {
            let tool_msg = last_tool.lock().ok().and_then(|l| l.clone());
            let from_tool = tool_msg.is_some_and(|m| e.message.contains(&m));
            let kind = match e.kind {
                SandboxErrorKind::Runtime if from_tool => ErrorKind::Tool,
                SandboxErrorKind::Syntax => ErrorKind::Syntax,
                SandboxErrorKind::Runtime => ErrorKind::Runtime,
                SandboxErrorKind::Limit => ErrorKind::Limit,
                SandboxErrorKind::Stopped => ErrorKind::TimedOut,
                SandboxErrorKind::Unsupported => ErrorKind::Unsupported,
            };
            ScriptError { kind, message: e.message, line: e.line, hint: None }
        });
        RawRun { stdout: run.stdout, value: run.value, error }
    }
}
