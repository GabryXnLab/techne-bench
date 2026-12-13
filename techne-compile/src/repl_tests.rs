use serde_json::json;
use techne_core::testkit::{FakeBackend, policy, stop_after};
use techne_core::{ErrorKind, Gate, Limits, RunOutcome, Vfs};
use techne_rt_ts::TypeScriptRuntime;

use crate::{CheckedExecutor, ReplState};

fn step(state: &ReplState, src: &str) -> RunOutcome {
    let ex = CheckedExecutor::new(TypeScriptRuntime, vec![], vec!["leggi_file".into(), "scrivi_file".into()]);
    let limits = Limits::default();
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
    ex.execute_with_state(src, &gate, &limits, state)
}

#[test]
fn variables_survive_and_are_reported() {
    let st = ReplState::new();
    let o = step(&st, "const x = 2;\nlet y = [1, 2];\nconsole.log('a');");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert!(o.stdout.contains("[variabili conservate per il prossimo programma: x, y]"));
    let o = step(&st, "y.push(x * 5);\nconsole.log(JSON.stringify(y));");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert!(o.stdout.starts_with("[1,2,10]\n"));
    assert_eq!(st.get("y"), Some(json!([1, 2, 10])));
}

#[test]
fn redeclaring_replaces_the_stored_value() {
    let st = ReplState::new();
    step(&st, "const x = 1;");
    let o = step(&st, "const x = 7;\nconsole.log(x);");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(st.get("x"), Some(json!(7)));
}

#[test]
fn destructured_names_are_kept_and_functions_are_not() {
    let st = ReplState::new();
    let o = step(&st, "const { a, b: [c] } = { a: 1, b: [2] };\nfunction f() { return 1; }\nconst g = () => 1;");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(st.names(), ["a", "c"]);
}

#[test]
fn final_expression_value_is_unchanged() {
    let st = ReplState::new();
    let o = step(&st, "const x = 20;\nx + 22");
    assert_eq!(o.value, Some(json!(42)));
    let o = step(&st, "x + 1");
    assert_eq!(o.value, Some(json!(21)));
}

#[test]
fn error_line_is_unchanged_by_the_prelude() {
    let st = ReplState::new();
    step(&st, "const x = 1;");
    let o = step(&st, "const a = 1;\nconst b = 2;\nthrow new Error('boom ' + x);");
    let e = o.error.expect("errore");
    assert_eq!(e.kind, ErrorKind::Runtime);
    assert_eq!(e.line, Some(3), "{e:?}");
}

#[test]
fn failed_program_keeps_the_old_state() {
    let st = ReplState::new();
    step(&st, "const x = 1;");
    let o = step(&st, "const x = 99;\nconst z = 3;\nthrow new Error('no');");
    assert!(o.error.is_some());
    assert_eq!(st.get("x"), Some(json!(1)));
    assert_eq!(st.get("z"), None);
}

#[test]
fn top_level_return_skips_the_tail_and_keeps_the_old_state() {
    let st = ReplState::new();
    step(&st, "const x = 1;");
    let o = step(&st, "const x2 = 5;\nreturn x2;");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(st.get("x"), Some(json!(1)));
    assert_eq!(st.get("x2"), None);
}

#[test]
fn functions_and_cycles_lose_only_themselves() {
    let st = ReplState::new();
    let o = step(&st, "const ok = 3;\nconst f = [function () {}];\nconst c: any = {};\nc.self = c;\nconst u = undefined;\nconsole.log('fine');");
    assert!(o.error.is_none(), "{:?}", o.error);
    assert_eq!(st.get("ok"), Some(json!(3)));
    assert_eq!(st.get("c"), None);
    assert_eq!(st.get("u"), None);
    assert!(o.stdout.starts_with("fine\n"));
}

#[test]
fn oversized_variable_is_dropped() {
    let st = ReplState::new();
    step(&st, "const big = 'x'.repeat(300000);\nconst small = 1;");
    assert_eq!(st.get("big"), None);
    assert_eq!(st.get("small"), Some(json!(1)));
}

#[test]
fn state_function_is_inert_without_the_option() {
    let o = {
        let ex = CheckedExecutor::new(TypeScriptRuntime, vec![], vec![]);
        let limits = Limits::default();
        let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
        techne_core::Executor::execute(&ex, "const x = 1;\nconsole.log(typeof __techne_stato);", &gate, &limits)
    };
    assert!(o.error.is_none() || o.stdout.is_empty());
    assert!(!o.stdout.contains("function"));
}
