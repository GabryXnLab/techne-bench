use super::*;
use crate::recupero::{recall_rows, recall_table};

fn task(user: &str, gold: &str) -> Task {
    let mut t = family("D").unwrap().remove(0);
    t.user = user.into();
    t.solution = vec![SolutionCall { tool: gold.into(), args: serde_json::Value::Null }];
    t
}

#[test]
fn recall_and_mrr_on_made_up_tasks() {
    let tasks = vec![
        task("Quanto fa 17 + 25 somma?", "somma"),
        task("zzz qqq", "somma"),
        task("Qual è la radice quadrata di 144?", "radice_quadrata"),
    ];
    let rows = recall_rows(&tasks, &[1, 5]);
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!((r.family.as_str(), r.tasks, r.catalog), ("D", 3, 12));
    assert_eq!(r.recall, [2.0 / 3.0, 2.0 / 3.0]);
    assert!((r.mrr - 2.0 / 3.0).abs() < 1e-12);
    assert!(recall_table(&rows, &[1, 5]).contains("| D | 12 | 3 | 66.7% | 66.7% | 0.667 |"));
}

#[test]
fn tasks_without_solution_are_skipped() {
    let mut t = task("x", "somma");
    t.solution.clear();
    assert!(recall_rows(&[t], &[5]).is_empty());
}

#[test]
fn family_a_recall_is_deterministic() {
    let a = family("A").unwrap();
    assert_eq!(recall_rows(&a, &[5, 10]), recall_rows(&a, &[5, 10]));
    assert_eq!(recall_rows(&a, &[5]).iter().map(|r| r.catalog).collect::<Vec<_>>(), [10, 50, 200, 500]);
}
