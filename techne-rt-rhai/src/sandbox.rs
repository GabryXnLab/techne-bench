//! Sandbox Rhai generica: l'engine di [`crate::sandbox_engine`] (limiti, niente moduli né `eval`, stop)
//! con funzioni globali registrate dal chiamante per nome. I valori passano come `serde_json::Value`.

use std::sync::Arc;

use rhai::{Dynamic, EvalAltResult, ParseErrorType, Position, Scope};
use serde_json::Value;

use techne_core::StopFn;

use crate::{EngineLimits, sandbox_engine};

pub type Fn1 = Arc<dyn Fn(Value) -> Result<Value, String> + Send + Sync>;
pub type FnStr1 = Arc<dyn Fn(&str) -> Result<Value, String> + Send + Sync>;
pub type FnStr2 = Arc<dyn Fn(&str, &str) -> Result<Value, String> + Send + Sync>;

pub type FnUnknown = Arc<dyn Fn(&str, Value) -> Result<Value, String> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxErrorKind {
    Syntax,
    Runtime,
    /// Operazioni, profondità, dimensione dei dati.
    Limit,
    /// Fermato da `should_stop`.
    Stopped,
    /// Moduli, `eval` e simili.
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxError {
    pub kind: SandboxErrorKind,
    pub message: String,
    /// 1-based.
    pub line: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SandboxRun {
    pub stdout: String,
    /// Valore finale, se non unit.
    pub value: Option<Value>,
    pub error: Option<SandboxError>,
}

/// Funzioni globali dello script: un argomento mappa/valore, una o due stringhe.
#[derive(Default, Clone)]
pub struct SandboxFns {
    pub value_fns: Vec<(String, Fn1)>,
    pub str1_fns: Vec<(String, FnStr1)>,
    pub str2_fns: Vec<(String, FnStr2)>,
    /// Chiamata `nome(#{...})` a una funzione non registrata: invece di «funzione non trovata»
    /// (catturabile e muta) arriva qui con nome e argomenti. Serve a far rifiutare dal ponte i nomi
    /// fuori whitelist.
    pub unknown: Option<FnUnknown>,
}

fn thrown(msg: String) -> Box<EvalAltResult> {
    EvalAltResult::ErrorRuntime(Dynamic::from(msg), Position::NONE).into()
}

fn to_dyn(r: Result<Value, String>) -> Result<Dynamic, Box<EvalAltResult>> {
    match r {
        Ok(v) => rhai::serde::to_dynamic(&v),
        Err(m) => Err(thrown(m)),
    }
}

fn classify(e: &EvalAltResult) -> (SandboxErrorKind, String) {
    use SandboxErrorKind::*;
    match e {
        EvalAltResult::ErrorTooManyOperations(_) => (Limit, "troppe operazioni".into()),
        EvalAltResult::ErrorStackOverflow(_) => (Limit, "ricorsione troppo profonda".into()),
        EvalAltResult::ErrorDataTooLarge(what, _) => (Limit, format!("dati troppo grandi: {what}")),
        EvalAltResult::ErrorTerminated(..) => (Stopped, "esecuzione interrotta".into()),
        EvalAltResult::ErrorParsing(ParseErrorType::ExprTooDeep, _) => (Limit, "espressione troppo annidata".into()),
        EvalAltResult::ErrorParsing(ParseErrorType::LiteralTooLarge(..), _) => (Limit, e.to_string()),
        EvalAltResult::ErrorParsing(..) => (Syntax, e.to_string()),
        EvalAltResult::ErrorModuleNotFound(..) => (Unsupported, e.to_string()),
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => classify(inner),
        other => (Runtime, other.to_string()),
    }
}

/// Esegue `script` con le funzioni date. `print` finisce in `stdout`. Un'eccezione sollevata da una
/// funzione (`Err(msg)`) è catturabile con try/catch e `msg` è il valore catturato.
pub fn run_script(script: &str, limits: &EngineLimits, should_stop: StopFn, fns: SandboxFns) -> SandboxRun {
    let mut engine = sandbox_engine(limits, should_stop);
    let out = Arc::new(std::sync::Mutex::new(String::new()));
    let out_p = Arc::clone(&out);
    engine.on_print(move |s| {
        if let Ok(mut o) = out_p.lock() {
            o.push_str(s);
            o.push('\n');
        }
    });
    for (name, f) in fns.value_fns {
        engine.register_fn(name, move |args: Dynamic| {
            let json: Value = rhai::serde::from_dynamic(&args)?;
            to_dyn(f(json))
        });
    }
    for (name, f) in fns.str1_fns {
        engine.register_fn(name, move |a: &str| to_dyn(f(a)));
    }
    for (name, f) in fns.str2_fns {
        engine.register_fn(name, move |a: &str, b: &str| to_dyn(f(a, b)));
    }

    if let Some(f) = fns.unknown {
        #[allow(deprecated)] // «volatile», non deprecata (rhai); serve la feature `internals`
        engine.on_missing_function(move |name, args, is_method, _| match args {
            [one] if !is_method && one.is_map() => {
                let json: Value = rhai::serde::from_dynamic(one)?;
                to_dyn(f(name, json)).map(Some)
            }
            _ => Ok(None),
        });
    }

    let result = engine.eval_with_scope::<Dynamic>(&mut Scope::new(), script);
    drop(engine);
    let stdout = out.lock().map(|o| o.clone()).unwrap_or_default();
    match result {
        Ok(v) if v.is_unit() => SandboxRun { stdout, ..Default::default() },
        Ok(v) => match rhai::serde::from_dynamic::<Value>(&v) {
            Ok(value) => SandboxRun { stdout, value: Some(value), error: None },
            Err(e) => SandboxRun {
                stdout,
                value: None,
                error: Some(SandboxError { kind: SandboxErrorKind::Runtime, message: e.to_string(), line: None }),
            },
        },
        Err(e) => {
            let (kind, message) = classify(&e);
            let line = e.position().line().and_then(|l| u32::try_from(l).ok());
            SandboxRun { stdout, value: None, error: Some(SandboxError { kind, message, line }) }
        }
    }
}
