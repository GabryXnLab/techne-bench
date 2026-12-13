//! Famiglia A: lo stesso compito con 10, 50, 200 e 500 strumenti visibili (curva precisione/costo).

use super::d::from_scenarios;
use super::pool::{distractors, scenarios};
use crate::task::Task;

pub const SIZES: [usize; 4] = [10, 50, 200, 500];

pub(super) fn tasks() -> Vec<Task> {
    let pool = scenarios();
    let mut out = Vec::new();
    for base in 0..pool.len() / 2 {
        let parts = [&pool[2 * base], &pool[2 * base + 1]];
        for size in SIZES {
            let mut catalog: Vec<_> = parts.iter().map(|s| s.tool.clone()).collect();
            catalog.extend(distractors(size - catalog.len(), &catalog));
            catalog.sort_by(|a, b| a.name.cmp(&b.name));
            let idx = out.len();
            out.push(from_scenarios(format!("A-{:02}-{size}", base + 1), "A", idx, &parts, catalog));
        }
    }
    out
}
