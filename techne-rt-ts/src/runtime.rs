//! Adattatore TypeScript (CM.5, D47): oxc toglie i tipi, rquickjs (QuickJS-ng) esegue il JavaScript risultante.
//! Deroga a D1 limitata a questa sandbox. Niente moduli, `eval`, `Function`, std/os di QuickJS: il programma vede solo
//! le funzioni globali dello strumento, `leggi_file`/`scrivi_file` e `console.log`.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::{ParseOptions, Parser};
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};
use rquickjs::context::intrinsic;
use rquickjs::function::{Opt, Rest};
use rquickjs::{Context, Ctx, Exception, Function, Runtime, Value};
use serde_json::Value as Json;

use techne_core::{ErrorKind, HostApi, HostError, Lang, Limits, RawRun, ScriptError, ScriptRuntime};

/// L'interrupt di QuickJS scatta ogni ~10 000 salti/chiamate (`JS_INTERRUPT_COUNTER_INIT`).
const OPS_PER_TICK: u64 = 10_000;
/// Byte di stack C per livello di chiamata consentito.
const STACK_PER_DEPTH: usize = 8 << 10;

/// Nomi che, se chiamati senza essere definiti, sono un tentativo di uscire dalla sandbox e non uno strumento.
const NOT_TOOLS: [&str; 9] = ["require", "import", "eval", "process", "fetch", "console", "setTimeout", "setInterval", "undefined"];

const STOP_NONE: u8 = 0;
const STOP_HOST: u8 = 1;
const STOP_OPS: u8 = 2;

/// Toglie `eval`/`Function` (anche via `.constructor`): l'intrinseco Eval serve a noi per eseguire il programma.
const LOCKDOWN: &str = r#"(function(){
  const no = function () { throw new Error("eval e Function non sono disponibili"); };
  globalThis.eval = undefined;
  for (const f of [function(){}, async function(){}, function*(){}, async function*(){}]) {
    Object.defineProperty(Object.getPrototypeOf(f), "constructor", { value: no });
  }
  globalThis.Function = no;
})()"#;

pub struct TypeScriptRuntime;

impl ScriptRuntime for TypeScriptRuntime {
    fn lang(&self) -> Lang {
        Lang::TypeScript
    }

    fn run(&self, program: &str, host: Arc<dyn HostApi>, limits: &Limits) -> RawRun {
        let mut raw = RawRun::default();
        let stripped = match strip_types(program) {
            Ok(s) => s,
            Err(e) => {
                raw.error = Some(e);
                return raw;
            }
        };
        let reason = Arc::new(AtomicU8::new(STOP_NONE));
        let result = execute(&stripped, &host, limits, &reason, &mut raw);
        if let Err(mut e) = result {
            e.line = e.line.map(|l| stripped.original_line(l));
            raw.error = Some(e);
        }
        if let Some(f) = host.fatal() {
            raw.error = Some(ScriptError::new(f.kind(), f.to_string()));
        }
        if let Some(e) = raw.error.as_mut().filter(|e| e.kind == ErrorKind::Syntax) {
            e.hint.get_or_insert_with(|| "correggi la sintassi TypeScript alla riga indicata".into());
        }
        raw
    }
}

struct Stripped {
    code: String,
    /// Riga d'origine (1-based) di ogni riga generata (0-based).
    lines: Vec<u32>,
    /// Nomi mai dichiarati che il programma chiama: li legheremo al ponte, che li rifiuta con `ToolNotAllowed`.
    unknown_calls: Vec<String>,
}

impl Stripped {
    fn original_line(&self, generated: u32) -> u32 {
        let i = (generated.max(1) - 1) as usize;
        self.lines.get(i).or(self.lines.last()).copied().unwrap_or(generated)
    }
}

fn line_of(src: &str, offset: usize) -> u32 {
    src.as_bytes()[..offset.min(src.len())].iter().filter(|&&b| b == b'\n').count() as u32 + 1
}

fn strip_types(src: &str) -> Result<Stripped, ScriptError> {
    let allocator = Allocator::default();
    let source_type = SourceType::ts().with_script(true);
    let options = ParseOptions { allow_return_outside_function: true, ..ParseOptions::default() };
    let parsed = Parser::new(&allocator, src, source_type).with_options(options).parse();
    if let Some(d) = parsed.diagnostics.first() {
        let line = d.labels.first().map(|l| line_of(src, l.offset() as usize));
        let msg = d.message.to_string();
        let kind = if msg.contains("import") || msg.contains("export") { ErrorKind::Unsupported } else { ErrorKind::Syntax };
        let mut e = ScriptError::new(kind, msg);
        e.line = line;
        return Err(e);
    }
    let mut program = parsed.program;
    let scoping = SemanticBuilder::new().build(&program).semantic.into_scoping();
    let unresolved: Vec<String> = scoping.root_unresolved_references().keys().map(|k| k.as_str().to_string()).collect();
    let _ = Transformer::new(&allocator, Path::new("programma.ts"), &TransformOptions::default())
        .build_with_scoping(scoping, &mut program);
    let out = Codegen::new()
        .with_options(CodegenOptions { source_map_path: Some("programma.ts".into()), ..CodegenOptions::default() })
        .build(&program);
    let mut lines = vec![0u32; out.code.lines().count().max(1)];
    if let Some(map) = &out.map {
        let mut seen = vec![false; lines.len()];
        for t in map.get_tokens() {
            let d = t.get_dst_line() as usize;
            if d < lines.len() && !seen[d] {
                seen[d] = true;
                lines[d] = t.get_src_line() + 1;
            }
        }
    }
    let mut prev = 1;
    for l in &mut lines {
        if *l == 0 {
            *l = prev;
        }
        prev = *l;
    }
    let unknown_calls = unresolved
        .into_iter()
        .filter(|n| !NOT_TOOLS.contains(&n.as_str()) && n.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_'))
        .filter(|n| out.code.contains(&format!("{n}(")) || out.code.contains(&format!("{n} (")))
        .collect();
    Ok(Stripped { code: out.code, lines, unknown_calls })
}

fn js_err(e: &HostError, ctx: &Ctx<'_>) -> rquickjs::Error {
    Exception::throw_message(ctx, &e.to_string())
}

fn to_json<'js>(ctx: &Ctx<'js>, v: Value<'js>) -> Option<Json> {
    let s = ctx.json_stringify(v).ok()??.to_string().ok()?;
    serde_json::from_str(&s).ok()
}

fn from_json<'js>(ctx: &Ctx<'js>, v: &Json) -> rquickjs::Result<Value<'js>> {
    ctx.json_parse(v.to_string())
}

fn display<'js>(ctx: &Ctx<'js>, v: Value<'js>) -> String {
    if let Some(s) = v.as_string() {
        return s.to_string().unwrap_or_default();
    }
    match ctx.json_stringify(v) {
        Ok(Some(s)) => s.to_string().unwrap_or_default(),
        _ => "undefined".into(),
    }
}

fn install<'js>(ctx: &Ctx<'js>, host: &Arc<dyn HostApi>, extra: &[String], out: &Arc<std::sync::Mutex<String>>) -> rquickjs::Result<()> {
    let g = ctx.globals();
    for name in host.tools().into_iter().chain(extra.iter().filter(|n| !host.tools().contains(n)).cloned()) {
        let h = host.clone();
        let tool = name.clone();
        let f = Function::new(ctx.clone(), move |ctx: Ctx<'js>, args: Opt<Value<'js>>| -> rquickjs::Result<Value<'js>> {
            let a = args.0.and_then(|v| to_json(&ctx, v)).unwrap_or_else(|| serde_json::json!({}));
            match h.call(&tool, &a) {
                Ok(v) => from_json(&ctx, &v),
                Err(e) => Err(js_err(&e, &ctx)),
            }
        })?;
        g.set(name, f)?;
    }
    let h = host.clone();
    g.set(
        "leggi_file",
        Function::new(ctx.clone(), move |ctx: Ctx<'js>, p: String| -> rquickjs::Result<String> {
            h.read_file(&p).map_err(|e| js_err(&e, &ctx))
        })?,
    )?;
    let h = host.clone();
    g.set(
        "scrivi_file",
        Function::new(ctx.clone(), move |ctx: Ctx<'js>, p: String, t: String| -> rquickjs::Result<()> {
            h.write_file(&p, &t).map_err(|e| js_err(&e, &ctx))
        })?,
    )?;
    let o = out.clone();
    let log = Function::new(ctx.clone(), move |ctx: Ctx<'js>, args: Rest<Value<'js>>| {
        let line = args.0.into_iter().map(|v| display(&ctx, v)).collect::<Vec<_>>().join(" ");
        if let Ok(mut s) = o.lock() {
            s.push_str(&line);
            s.push('\n');
        }
    })?;
    let console = rquickjs::Object::new(ctx.clone())?;
    console.set("log", log.clone())?;
    console.set("info", log.clone())?;
    console.set("error", log)?;
    g.set("console", console)?;
    Ok(())
}

fn runtime_error<'js>(ctx: &Ctx<'js>, reason: &AtomicU8, caught: Value<'js>) -> ScriptError {
    match reason.load(Ordering::Relaxed) {
        STOP_HOST => return ScriptError::new(ErrorKind::TimedOut, "esecuzione interrotta"),
        STOP_OPS => return ScriptError::new(ErrorKind::Limit, "troppe operazioni: il programma non termina o è troppo lungo"),
        _ => {}
    }
    let v = caught;
    let (name, message, line) = match v.as_object() {
        Some(o) => {
            let name: String = o.get("name").unwrap_or_default();
            let message: String = o.get("message").unwrap_or_default();
            let stack: String = o.get("stack").unwrap_or_default();
            let line = stack
                .split("eval_script:")
                .nth(1)
                .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|n| n.parse().ok())
                .or_else(|| o.get::<_, u32>("lineNumber").ok());
            (name, message, line)
        }
        None => (String::new(), display(ctx, v), None),
    };
    let lower = message.to_lowercase();
    let kind = if name == "SyntaxError" {
        ErrorKind::Syntax
    } else if lower.contains("out of memory") || lower.contains("stack size") {
        ErrorKind::Limit
    } else if lower.contains("eval e function")
        || (lower.contains("is not defined") && ["require", "process", "fetch", "import"].iter().any(|w| message.starts_with(w)))
    {
        ErrorKind::Unsupported
    } else {
        ErrorKind::Runtime
    };
    let mut e = ScriptError::new(kind, if name.is_empty() { message } else { format!("{name}: {message}") });
    e.line = line;
    e
}

fn execute(
    stripped: &Stripped,
    host: &Arc<dyn HostApi>,
    limits: &Limits,
    reason: &Arc<AtomicU8>,
    raw: &mut RawRun,
) -> Result<(), ScriptError> {
    let internal = |e: rquickjs::Error| ScriptError::new(ErrorKind::Runtime, format!("motore TypeScript: {e}"));
    let rt = Runtime::new().map_err(internal)?;
    rt.set_memory_limit(limits.max_memory);
    rt.set_max_stack_size(limits.max_call_depth * STACK_PER_DEPTH);
    let ticks = Arc::new(AtomicU64::new(0));
    {
        let (host, reason, ticks) = (host.clone(), reason.clone(), ticks.clone());
        let max_ticks = (limits.max_operations / OPS_PER_TICK).max(1);
        rt.set_interrupt_handler(Some(Box::new(move || {
            if host.should_stop() {
                reason.store(STOP_HOST, Ordering::Relaxed);
                return true;
            }
            if ticks.fetch_add(1, Ordering::Relaxed) + 1 > max_ticks {
                reason.store(STOP_OPS, Ordering::Relaxed);
                return true;
            }
            false
        })));
    }
    let ctx = Context::builder()
        .with::<intrinsic::Eval>()
        .with::<intrinsic::Date>()
        .with::<intrinsic::RegExpCompiler>()
        .with::<intrinsic::RegExp>()
        .with::<intrinsic::Json>()
        .with::<intrinsic::Proxy>()
        .with::<intrinsic::MapSet>()
        .with::<intrinsic::TypedArrays>()
        .with::<intrinsic::Promise>()
        .build(&rt)
        .map_err(internal)?;
    let out = Arc::new(std::sync::Mutex::new(String::new()));
    let result = ctx.with(|ctx| -> Result<Option<Json>, ScriptError> {
        let fail = |ctx: &Ctx<'_>| runtime_error(ctx, reason, ctx.catch());
        install(&ctx, host, &stripped.unknown_calls, &out).map_err(|_| fail(&ctx))?;
        ctx.eval::<(), _>(LOCKDOWN).map_err(|_| fail(&ctx))?;
        let code = &stripped.code;
        let mut r = ctx.eval::<Value, _>(code.as_str());
        if r.is_err() {
            let caught = ctx.catch();
            // `return` a livello top non è valido in uno script: la compilazione è fallita, nulla è ancora girato.
            let is_return = caught.as_object().and_then(|o| o.get::<_, String>("message").ok()).is_some_and(|m| m.contains("return"));
            if !is_return {
                return Err(runtime_error(&ctx, reason, caught));
            }
            r = ctx.eval::<Value, _>(format!("(function(){{{code}\n}})()"));
        }
        match r {
            Ok(v) => Ok(to_json(&ctx, v).filter(|j| !j.is_null())),
            Err(_) => Err(fail(&ctx)),
        }
    });
    raw.stdout = out.lock().map(|s| s.clone()).unwrap_or_default();
    match result {
        Ok(v) => {
            raw.value = v;
            Ok(())
        }
        Err(e) => Err(e),
    }
}
