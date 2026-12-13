//! Adattatore Python su Monty (Pydantic, MIT): interprete in Rust puro, senza accesso ambientale; le
//! funzioni esterne sospendono lo script e l'host (qui il [`HostApi`]) risponde e lo riprende.
//!
//! Limiti ottenuti: ricorsione (`max_call_depth`) e tempo reale di esecuzione (derivato da
//! `max_operations`: 1 s ogni 2 milioni, Monty non ha un contatore di istruzioni) sono imposti
//! dall'interprete; la memoria no, perché Monty la limita solo con il suo allocatore globale
//! (`monty-alloc`), che una libreria non può installare; lo stdout è comunque limitato.

use std::sync::Arc;
use std::time::Duration;

use monty::{MontyRun, RunProgress};
use monty_types::{
    CallArgs, CompileOptions, ExcType, MontyException, MontyObject, ObjectRef, PrintWriter, ResourceLimits,
    ResourceTracker,
};
use serde_json::{Map, Number, Value};

use techne_core::{ErrorKind, HostApi, HostError, Lang, Limits, RawRun, ScriptError, ScriptRuntime};

const READ_FILE: &str = "leggi_file";
const WRITE_FILE: &str = "scrivi_file";
const SCRIPT_NAME: &str = "programma.py";
/// Operazioni dell'interprete che il tempo di esecuzione deve bastare a eseguire, per millisecondo.
const OPS_PER_MS: u64 = 2000;

pub struct PythonRuntime;

pub(crate) fn to_monty(v: &Value) -> MontyObject {
    match v {
        Value::Null => MontyObject::none(),
        Value::Bool(b) => MontyObject::bool(*b),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => MontyObject::int(i),
            (None, Some(f)) => MontyObject::float(f),
            _ => MontyObject::none(),
        },
        Value::String(s) => MontyObject::string(s.as_str()),
        Value::Array(a) => MontyObject::list(a.iter().map(to_monty)),
        Value::Object(o) => MontyObject::dict(o.iter().map(|(k, v)| (MontyObject::string(k.as_str()), to_monty(v)))),
    }
}

pub(crate) fn from_monty(v: ObjectRef<'_>) -> Value {
    if let Some(b) = v.as_bool() {
        return Value::Bool(b);
    }
    match v.type_name() {
        "NoneType" => Value::Null,
        "int" => v.as_int().map_or_else(|| Value::String(v.py_repr()), Value::from),
        "float" => v.as_float().and_then(Number::from_f64).map_or(Value::Null, Value::Number),
        "str" => Value::String(v.as_str().unwrap_or_default().to_string()),
        _ => {
            if let Some(pairs) = v.pairs() {
                let map: Map<String, Value> = pairs
                    .into_iter()
                    .map(|(k, v)| (k.as_str().map_or_else(|| k.py_repr(), str::to_string), from_monty(v)))
                    .collect();
                Value::Object(map)
            } else if let Some(items) = v.items() {
                Value::Array(items.into_iter().map(from_monty).collect())
            } else {
                Value::String(v.py_repr())
            }
        }
    }
}

/// `f(a=1)`, `f({"a": 1})` e `f()` sono lo stesso argomento di strumento.
fn tool_args(args: &CallArgs) -> Result<Value, String> {
    let positional: Vec<_> = args.args().collect();
    let kwargs: Vec<_> = args.kwargs().collect();
    match (positional.as_slice(), kwargs.is_empty()) {
        ([], true) => Ok(Value::Object(Map::new())),
        ([], false) => {
            let map: Map<String, Value> = kwargs
                .into_iter()
                .map(|(k, v)| (k.as_str().unwrap_or_default().to_string(), from_monty(v)))
                .collect();
            Ok(Value::Object(map))
        }
        ([one], true) if one.pairs().is_some() => Ok(from_monty(*one)),
        _ => Err("passa gli argomenti per nome, f(a=1), oppure un solo dict, f({\"a\": 1})".into()),
    }
}

fn file_args(args: &CallArgs, n: usize) -> Result<Vec<String>, String> {
    let all: Vec<ObjectRef<'_>> = args.args().chain(args.kwargs().map(|(_, v)| v)).collect();
    if all.len() != n {
        return Err(format!("servono {n} argomenti di tipo str"));
    }
    all.iter().map(|a| a.as_str().map(str::to_string).ok_or_else(|| "gli argomenti devono essere str".to_string())).collect()
}

fn answer(host: &dyn HostApi, name: &str, args: &CallArgs) -> Result<MontyObject, HostError> {
    let bad = |m: String| HostError::Tool(format!("{name}: {m}"));
    match name {
        READ_FILE => {
            let a = file_args(args, 1).map_err(bad)?;
            host.read_file(&a[0]).map(MontyObject::string)
        }
        WRITE_FILE => {
            let a = file_args(args, 2).map_err(bad)?;
            host.write_file(&a[0], &a[1]).map(|()| MontyObject::none())
        }
        _ => host.call(name, &tool_args(args).map_err(bad)?).map(|v| to_monty(&v)),
    }
}

fn line_of(e: &MontyException) -> Option<u32> {
    e.traceback().iter().rev().find(|f| f.filename == SCRIPT_NAME).map(|f| f.start.line)
}

fn convert_error(e: &MontyException) -> ScriptError {
    let msg = e.message().unwrap_or_default();
    let (kind, message) = match e.exc_type() {
        ExcType::SyntaxError => (ErrorKind::Syntax, msg.to_string()),
        ExcType::MemoryError | ExcType::RecursionError => (ErrorKind::Limit, e.summary()),
        ExcType::TimeoutError => (ErrorKind::TimedOut, e.summary()),
        _ if msg.contains("time limit exceeded") => (ErrorKind::TimedOut, msg.to_string()),
        t => (ErrorKind::Runtime, format!("{t}: {msg}")),
    };
    let mut err = ScriptError::new(kind, message);
    err.line = line_of(e);
    if kind == ErrorKind::Syntax {
        err.hint = Some("controlla parentesi, due punti e indentazione".into());
    }
    err
}

fn fatal_error(f: &HostError, e: &MontyException) -> ScriptError {
    let mut err = ScriptError::new(f.kind(), f.to_string());
    err.line = line_of(e);
    err
}

fn tracker(limits: &Limits) -> ResourceTracker {
    let turn = Duration::from_millis((limits.max_operations / OPS_PER_MS).max(1));
    ResourceTracker::new(ResourceLimits {
        max_turn_duration: Some(turn),
        max_feed_duration: Some(turn * 5),
        max_recursion_depth: limits.max_call_depth,
        max_suspensions: limits.max_calls as usize + 64,
        ..ResourceLimits::default()
    })
}

impl ScriptRuntime for PythonRuntime {
    fn lang(&self) -> Lang {
        Lang::Python
    }

    fn run(&self, program: &str, host: Arc<dyn HostApi>, limits: &Limits) -> RawRun {
        let mut names = host.tools();
        names.extend([READ_FILE.to_string(), WRITE_FILE.to_string()]);
        let inputs: Vec<MontyObject> = names.iter().map(|n| MontyObject::function(n.as_str(), None)).collect();
        let mut out = RawRun::default();
        let cap = limits.max_stdout.max(1 << 16).saturating_mul(4);

        let runner = match MontyRun::new(program.to_string(), SCRIPT_NAME, names.clone(), CompileOptions::default()) {
            Ok(r) => r,
            Err(e) => {
                out.error = Some(convert_error(&e));
                return out;
            }
        };
        let mut unsupported: Option<ScriptError> = None;
        let result = (|| {
            let mut progress = runner.start(inputs, tracker(limits), PrintWriter::CollectString(&mut out.stdout, Some(cap)))?;
            loop {
                progress = match progress {
                    RunProgress::Complete(v) => return Ok(v),
                    RunProgress::FunctionCall(call) => {
                        let print = PrintWriter::CollectString(&mut out.stdout, Some(cap));
                        if host.should_stop() {
                            call.abort(MontyException::new(ExcType::TimeoutError, Some("esecuzione interrotta".into())), print)?
                        } else {
                            match answer(host.as_ref(), &call.function_name, &call.args) {
                                Ok(v) => call.resume(v, print)?,
                                Err(e) => {
                                    let exc = MontyException::new(ExcType::RuntimeError, Some(e.to_string()));
                                    if e.is_fatal() { call.abort(exc, print)? } else { call.resume(exc, print)? }
                                }
                            }
                        }
                    }
                    RunProgress::NameLookup(lookup) => {
                        let print = PrintWriter::CollectString(&mut out.stdout, Some(cap));
                        // Un nome ignoto è quasi sempre uno strumento sbagliato: chiamandolo il ponte risponde con il
                        // permesso negato e il suggerimento del nome più vicino, invece di un NameError muto.
                        let f = MontyObject::function(lookup.name.as_str(), None);
                        lookup.resume(f, print)?
                    }
                    RunProgress::OsCall(os) => {
                        let print = PrintWriter::CollectString(&mut out.stdout, Some(cap));
                        let what = os.function_call.to_string();
                        unsupported = Some(ScriptError::new(
                            ErrorKind::Unsupported,
                            format!("«{what}» non è disponibile nella sandbox"),
                        ));
                        os.abort(MontyException::new(ExcType::ImportError, Some(format!("{what} non disponibile"))), print)?
                    }
                    RunProgress::ResolveFutures(f) => {
                        let print = PrintWriter::CollectString(&mut out.stdout, Some(cap));
                        f.abort(MontyException::new(ExcType::RuntimeError, Some("async non disponibile".into())), print)?
                    }
                };
            }
        })();
        match result {
            Ok(v) => {
                let json = from_monty(v.as_ref());
                out.value = (!json.is_null()).then_some(json);
            }
            Err(e) => {
                out.error = Some(match (host.fatal(), unsupported) {
                    (Some(f), _) => fatal_error(&f, &e),
                    (None, Some(mut u)) => {
                        u.line = line_of(&e);
                        u
                    }
                    (None, None) => convert_error(&e),
                });
            }
        }
        out
    }
}
