use std::sync::{Arc, Mutex};

use serde_json::json;
use techne_core::testkit::{FakeBackend, policy, stop_after};
use techne_core::{Executor, Gate, Lang, Limits, RunOutcome, ToolSpec, Vfs};

use super::CheckedExecutor;

/// Registra i programmi che riceve e non esegue nulla.
#[derive(Default, Clone)]
struct Spy(Arc<Mutex<Vec<String>>>);

impl Executor for Spy {
    fn lang(&self) -> Lang {
        Lang::TypeScript
    }

    fn execute(&self, program: &str, _: &Arc<Gate>, _: &Limits) -> RunOutcome {
        self.0.lock().unwrap().push(program.to_string());
        RunOutcome {
            lang: Lang::TypeScript,
            stdout: "ok".into(),
            truncated: 0,
            value: None,
            calls: vec![],
            proposals: vec![],
            unverified: vec![],
            fixes: vec![],
            error: None,
        }
    }
}

fn catalog() -> Vec<ToolSpec> {
    let closed = |props: serde_json::Value, req: serde_json::Value| json!({"type": "object", "properties": props, "required": req, "additionalProperties": false});
    vec![
        ToolSpec::read("integra", "calcolo", "Integra.", closed(json!({"f": {"type": "string"}, "var": {"type": "string"}}), json!(["f"]))),
        ToolSpec::read("deriva", "calcolo", "Deriva.", closed(json!({"f": {"type": "string"}}), json!(["f"]))),
    ]
}

fn run(src: &str) -> (RunOutcome, Vec<String>) {
    let spy = Spy::default();
    let ex = CheckedExecutor::new(spy.clone(), catalog(), vec!["leggi_file".into()]);
    let limits = Limits::default();
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
    let out = ex.execute(src, &gate, &limits);
    let seen = spy.0.lock().unwrap().clone();
    (out, seen)
}

#[test]
fn clean_program_runs_untouched() {
    let src = "const r = integra({ f: \"x\" });  // commento\nconsole.log(r.risultato);";
    let (o, seen) = run(src);
    assert_eq!(seen, vec![src.to_string()]);
    assert!(o.ok() && o.fixes.is_empty());
}

#[test]
fn compile_errors_are_all_reported_without_running() {
    let (o, seen) = run("class A {}\nconst x = 1;\nimport y from \"z\";");
    assert!(seen.is_empty());
    let e = o.error.unwrap();
    assert!(e.message.contains("2 errori") && e.message.contains("riga 1") && e.message.contains("riga 3"), "{}", e.message);
    assert!(e.message.contains("forma ammessa"), "{}", e.message);
}

#[test]
fn issues_block_the_run_and_name_the_parameter() {
    let (o, seen) = run("integra({ f: \"x\", pippo: 1 });\nzzzzzz({});");
    assert!(seen.is_empty(), "nessuna esecuzione con issue");
    let m = o.error.unwrap().message;
    assert!(m.contains("pippo") && m.contains("zzzzzz"), "{m}");
    assert!(m.contains("integra"), "firma coinvolta: {m}");
    assert!(o.calls.is_empty());
}

#[test]
fn safe_fixes_are_applied_and_reported() {
    let (o, seen) = run("const r = integr({ f: \"x\" });\nconsole.log(r.risultato);");
    assert!(o.ok());
    assert_eq!(seen, vec!["const r = integra({ f: \"x\" });\nconsole.log(r.risultato);\n".to_string()]);
    assert_eq!(o.fixes, vec!["riga 1: strumento `integr` letto come `integra`".to_string()]);
}

#[test]
fn builtins_are_not_unknown_tools() {
    let (o, seen) = run("console.log(leggi_file(\"/a\"));");
    assert!(o.ok() && seen.len() == 1);
}
