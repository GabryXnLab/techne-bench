use serde_json::json;

use crate::errors::{compact, error_class, errors_in};
use crate::metrics::{Aggregate, CaseRun, Prices, aggregate};
use crate::oracle::Verdict;
use crate::task::{Trace, TracedCall};

#[test]
fn classes_on_corpus_messages() {
    let cases = [
        ("tool_not_allowed: strumento «leggi_firme» non disponibile in questo ruolo", "nome strumento"),
        ("errore tool_not_allowed: strumento «x» non disponibile", "nome strumento"),
        ("syntax: unexpected token", "sintassi"),
        ("unsupported: import non ammesso", "fuori sottoinsieme"),
        ("limit: troppe operazioni", "fuori sottoinsieme"),
        ("runtime: Error: parametro `/op`: value is not of type \"string\" (suggerimento: correggi)", "tipo"),
        ("tool: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro)", "argomento"),
        ("runtime: Error: parametro `/op`: \"op\" is a required property", "argomento"),
        ("runtime: Error: parametro `/op`: value is not one of \"det\", \"inversa\" or 16 other candidates", "argomento"),
        ("runtime: Error: manca «a» (suggerimento: un vettore si scrive (1,2,3))", "argomento"),
        ("runtime: Error: matrice non leggibile: «a×b = (-1» non è un numero razionale", "tipo"),
        ("runtime: TypeError: cannot read properties of undefined", "campo esito"),
        ("tool: parametri non fisici: serve da < a (suggerimento: parametri di molla)", "dato a runtime"),
        ("runtime: RuntimeError: «cauchy» richiede almeno «y0» = y(x0)", "dato a runtime"),
        ("qualcosa di strano", "altro"),
    ];
    for (msg, want) in cases {
        assert_eq!(error_class(msg), want, "{msg}");
    }
}

fn call(tool: &str, error: Option<&str>) -> TracedCall {
    TracedCall { tool: tool.into(), args: json!({}), ok: error.is_none(), error: error.map(String::from) }
}

fn run(mode: &str, trace: Trace) -> CaseRun {
    CaseRun { task: "t".into(), family: "D".into(), mode: mode.into(), trial: 0, verdict: Verdict { passed: false, notes: vec![] }, trace }
}

#[test]
fn aggregates_errors_without_double_counting() {
    let native = Trace {
        calls: vec![
            call("a", Some("parametro `/x`: \"x\" is a required property")),
            call("a", Some("parametri non fisici: serve da < a")),
            call("a", None),
        ],
        ..Default::default()
    };
    let msg = "parametro `/op`: value is not of type \"string\"";
    let code = Trace {
        calls: vec![call("b", Some(msg))],
        program_errors: vec![format!("runtime: Error: {msg}")],
        ..Default::default()
    };
    let rows = aggregate(&[run("native", native), run("code:rhai", code)], &Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 });
    let n = rows.iter().find(|r| r.mode == "native").unwrap();
    assert_eq!(n.errors_by_class.get("argomento"), Some(&1));
    assert_eq!(n.errors_by_class.get("dato a runtime"), Some(&1));
    let c = rows.iter().find(|r| r.mode == "code:rhai").unwrap();
    assert_eq!(c.errors_by_class.len(), 1);
    assert_eq!(c.errors_by_class.get("tipo"), Some(&1));
    assert_eq!(errors_in(&Trace::default()).len(), 0);
    assert_eq!(compact(&n.errors_by_class), "argomento 1, dato a runtime 1");
    assert_eq!(compact(&Default::default()), "-");
}

#[test]
fn old_reports_still_read() {
    let call: TracedCall = serde_json::from_value(json!({"tool": "a", "args": {}, "ok": true})).unwrap();
    assert_eq!(call.error, None);
    let trace: Trace = serde_json::from_value(json!({
        "calls": [], "text": "", "state": null, "turns": 1, "llm_calls": 1,
        "usage": {"prompt_tokens": 0, "completion_tokens": 0, "cache_hit_tokens": 0},
        "latency_ms": 0, "compile_rejects": 0, "auto_fixes": 0, "invented_tools": 0
    }))
    .unwrap();
    assert!(trace.program_errors.is_empty());
    let mut agg = serde_json::to_value(aggregate(&[run("native", Trace::default())], &Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 }).remove(0)).unwrap();
    agg.as_object_mut().unwrap().remove("errors_by_class");
    let old: Aggregate = serde_json::from_value(agg).unwrap();
    assert!(old.errors_by_class.is_empty());
}
