//! Famiglia D: uno o due strumenti indipendenti. Il nativo deve restare migliore: misura il prezzo dell'ibrido.

use serde_json::Value;

use super::pool::{Scenario, scenarios};
use super::{backend, calls, split};
use crate::task::{NumberOracle, Oracle, Task};

/// Compito su una o più voci del pool, nell'ordine dato.
pub(super) fn from_scenarios(id: String, family: &str, idx: usize, parts: &[&Scenario], catalog: Vec<techne_core::ToolSpec>) -> Task {
    let rules = parts.iter().map(|s| (s.tool.name.as_str(), s.rule())).collect();
    let mut oracle = Oracle { max_turns: Some(4), ..Default::default() };
    for s in parts {
        oracle.chain.push(s.tool.name.clone());
        if let Some((value, tol)) = s.number {
            oracle.numbers.push(NumberOracle { value, tol });
        }
        if let Some(c) = s.contains {
            oracle.contains.push(c.to_string());
        }
    }
    let sol: Vec<(&str, Value)> = parts.iter().map(|s| (s.tool.name.as_str(), s.args.clone())).collect();
    Task {
        id,
        family: family.into(),
        split: split(idx),
        catalog,
        user: parts.iter().map(|s| s.user).collect::<Vec<_>>().join(" Inoltre: "),
        state: Value::Null,
        backend: backend(rules),
        oracle,
        solution: calls(&sol),
        answer: parts.iter().map(|s| s.answer).collect::<Vec<_>>().join(" "),
    }
}

pub(super) fn tasks() -> Vec<Task> {
    let pool = scenarios();
    let catalog: Vec<_> = pool.iter().map(|s| s.tool.clone()).collect();
    let n = pool.len();
    let singles = (0..n).map(|i| vec![&pool[i]]);
    let pairs = (0..n).map(|i| vec![&pool[i], &pool[(i + 5) % n]]);
    singles.chain(pairs).enumerate().map(|(idx, parts)| from_scenarios(format!("D-{:02}", idx + 1), "D", idx, &parts, catalog.clone())).collect()
}
