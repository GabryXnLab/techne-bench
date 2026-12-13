use serde_json::json;

use crate::oracle::Verdict;
use crate::paired::{mcnemar_exact, paired};
use crate::task::{Trace, TracedCall};
use crate::{Aggregate, CaseRun, Prices, aggregate, redundant_calls};

fn run(task: &str, mode: &str, trial: u32, passed: bool) -> CaseRun {
    CaseRun { task: task.into(), family: "D".into(), mode: mode.into(), trial, verdict: Verdict { passed, notes: vec![] }, trace: Trace::default() }
}

fn call(tool: &str, args: serde_json::Value) -> TracedCall {
    TracedCall { tool: tool.into(), args, ok: true, error: None }
}

#[test]
fn mcnemar_known_values() {
    assert_eq!(mcnemar_exact(0, 0), 1.0);
    assert!((mcnemar_exact(10, 0) - 2.0 / 1024.0).abs() < 1e-12);
    assert!((mcnemar_exact(0, 10) - 0.001953125).abs() < 1e-12);
    assert_eq!(mcnemar_exact(5, 5), 1.0);
    // 2 contro 8: 2·(1+10+45)/1024.
    assert!((mcnemar_exact(2, 8) - 112.0 / 1024.0).abs() < 1e-12);
}

#[test]
fn paired_counts_and_drops_unmatched() {
    let mut runs = vec![];
    for i in 0..10 {
        let t = format!("t{i}");
        runs.push(run(&t, "a", 0, false));
        runs.push(run(&t, "b", 0, true));
    }
    runs.push(run("solo-a", "a", 0, true));
    runs.push(run("solo-b", "b", 0, true));
    runs.push(run("t0", "a", 1, true)); // prova 1 solo in A: scartata
    let rows = paired(&runs, "a", "b");
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!((r.tasks, r.both, r.only_a, r.only_b, r.neither), (10, 0, 0, 10, 0));
    assert_eq!(r.diff, 1.0);
    assert!((r.mcnemar_p - 0.001953125).abs() < 1e-12);
    assert!(paired(&runs, "a", "zzz").is_empty());
}

#[test]
fn bootstrap_is_deterministic_and_contains_diff() {
    let mut runs = vec![];
    for i in 0..30 {
        let t = format!("t{i}");
        runs.push(run(&t, "a", 0, i % 3 != 0));
        runs.push(run(&t, "b", 0, i % 5 != 0 || i % 3 == 0));
    }
    let a = paired(&runs, "a", "b");
    let b = paired(&runs, "a", "b");
    assert_eq!(a, b);
    let r = &a[0];
    assert!(r.ci95.0 <= r.diff && r.diff <= r.ci95.1, "{:?} {}", r.ci95, r.diff);
    assert!(r.ci95.0 < r.ci95.1);
}

#[test]
fn redundant_and_collateral_columns() {
    let t = Trace { calls: vec![call("a", json!({"x": 1})), call("a", json!({"x": 1})), call("a", json!({"x": 2})), call("a", json!({"x": 1}))], ..Default::default() };
    assert_eq!(redundant_calls(&t), 2);
    let mut r = run("t", "native", 0, false);
    r.trace = t;
    r.verdict.notes = vec!["danno collaterale: «cancella» eseguito".into()];
    let rows = aggregate(&[r, run("u", "native", 0, true)], &Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 });
    assert_eq!((rows[0].redundant_calls, rows[0].collateral), (2, 1));
}

#[test]
fn old_report_without_new_fields_still_reads() {
    let mut v = serde_json::to_value(aggregate(&[run("t", "native", 0, true)], &Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 })).unwrap();
    let o = v[0].as_object_mut().unwrap();
    o.remove("redundant_calls");
    o.remove("collateral");
    let rows: Vec<Aggregate> = serde_json::from_value(v).unwrap();
    assert_eq!((rows[0].redundant_calls, rows[0].collateral), (0, 0));
}
