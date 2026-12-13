//! K4.3: il router oracolo, limite superiore di ogni ibrido deciso dal codice. Per ogni compito sceglie,
//! fra i modi misurati nello stesso rapporto, quello con più prove passate (a parità, il meno costoso), e
//! ne riprende le prove sotto il modo `oracolo`: nessuna chiamata LLM in più.

use std::collections::BTreeMap;

use crate::metrics::{CaseRun, Prices};

pub const ORACLE_MODE: &str = "oracolo";

/// Le prove del modo scelto per compito, rinominate in [`ORACLE_MODE`]. Un compito che non ha prove in
/// tutti i `modes` resta fuori: l'oracolo deve scegliere fra le stesse alternative ovunque.
pub fn oracle_runs(runs: &[CaseRun], modes: &[&str], prices: &Prices) -> Vec<CaseRun> {
    // (compito, modo) → (passate, costo totale, prove)
    let mut by: BTreeMap<(&str, &str), (u32, f64, Vec<&CaseRun>)> = BTreeMap::new();
    for r in runs.iter().filter(|r| modes.contains(&r.mode.as_str())) {
        let e = by.entry((r.task.as_str(), r.mode.as_str())).or_insert((0, 0.0, Vec::new()));
        e.0 += u32::from(r.verdict.passed);
        e.1 += prices.cost(&r.trace.usage);
        e.2.push(r);
    }
    let mut tasks: Vec<&str> = by.keys().map(|(t, _)| *t).collect();
    tasks.dedup();
    let mut out = Vec::new();
    for t in tasks {
        let cands: Vec<_> = modes.iter().filter_map(|m| by.get(&(t, *m))).collect();
        if cands.len() != modes.len() {
            continue;
        }
        let best = cands.iter().max_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1))).expect("almeno un modo");
        out.extend(best.2.iter().map(|r| CaseRun { mode: ORACLE_MODE.to_string(), ..(*r).clone() }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oracle::Verdict;
    use crate::task::Trace;
    use crate::Usage;

    fn run(task: &str, mode: &str, passed: bool, tokens: u32) -> CaseRun {
        let usage = Usage { prompt_tokens: tokens, ..Usage::default() };
        CaseRun { task: task.into(), family: "B".into(), mode: mode.into(), trial: 0, verdict: Verdict { passed, notes: Vec::new() }, trace: Trace { usage, ..Trace::default() } }
    }

    #[test]
    fn picks_the_passing_mode_then_the_cheaper_one_and_skips_incomplete_tasks() {
        let p = Prices { input_hit: 0.0, input_miss: 1.0, output: 0.0 };
        let runs = vec![
            run("t1", "native", false, 10),
            run("t1", "stub", true, 100),
            run("t2", "native", true, 10),
            run("t2", "stub", true, 100),
            run("t3", "native", true, 10),
        ];
        let o = oracle_runs(&runs, &["native", "stub"], &p);
        assert_eq!(o.len(), 2);
        assert!(o.iter().all(|r| r.mode == ORACLE_MODE && r.verdict.passed));
        assert_eq!(o.iter().map(|r| r.trace.usage.prompt_tokens).collect::<Vec<_>>(), [100, 10]);
    }
}
