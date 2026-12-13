//! Colonne del rapporto (quelle di `handoff/codemode/MISURE.md` più pass^k, rifiuti, correzioni) per
//! famiglia e modo.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Usage;
use crate::oracle::Verdict;
use crate::task::Trace;

/// Un compito eseguito una volta (`trial` 0..k) in un modo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseRun {
    pub task: String,
    pub family: String,
    pub mode: String,
    pub trial: u32,
    pub verdict: Verdict,
    pub trace: Trace,
}

/// Prezzi per milione di token.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Prices {
    pub input_hit: f64,
    pub input_miss: f64,
    pub output: f64,
}

impl Prices {
    pub fn cost(&self, u: &Usage) -> f64 {
        let hit = f64::from(u.cache_hit_tokens);
        let miss = f64::from(u.prompt_tokens.saturating_sub(u.cache_hit_tokens));
        (hit * self.input_hit + miss * self.input_miss + f64::from(u.completion_tokens) * self.output) / 1e6
    }
}

/// pass^k di τ-bench: probabilità che k prove indipendenti di un compito con `c` successi su `n`
/// riescano tutte, C(c,k)/C(n,k). `None` se n < k.
pub fn pass_hat_k(c: u32, n: u32, k: u32) -> Option<f64> {
    if n < k || k == 0 {
        return None;
    }
    let mut p = 1.0;
    for i in 0..k {
        p *= f64::from(c.saturating_sub(i)) / f64::from(n - i);
    }
    Some(p)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Aggregate {
    pub family: String,
    pub mode: String,
    pub tasks: u32,
    pub runs: u32,
    /// Media dei passati su tutte le prove.
    pub pass_rate: f64,
    /// pass^k con k = numero minimo di prove per compito, media sui compiti.
    pub pass_hat_k: f64,
    pub k: u32,
    pub mean_turns: f64,
    pub mean_llm_calls: f64,
    pub mean_tool_calls: f64,
    pub usage: Usage,
    pub cache_ratio: f64,
    pub mean_latency_ms: f64,
    pub cost_per_run: f64,
    pub compile_rejects: u32,
    pub auto_fixes: u32,
    pub invented_tools: u32,
    /// Chiamate identiche (strumento e argomenti) ripetute nella stessa prova.
    #[serde(default)]
    pub redundant_calls: u32,
    /// Prove con l'oracolo `forbidden` violato (danno collaterale).
    #[serde(default)]
    pub collateral: u32,
    /// Errori (programma e strumenti) per classe di `error_class`.
    #[serde(default)]
    pub errors_by_class: BTreeMap<String, u32>,
}

/// Chiamate che ripetono uno strumento con gli stessi argomenti già usati nella prova.
pub fn redundant_calls(trace: &Trace) -> u32 {
    let mut seen: Vec<&crate::task::TracedCall> = Vec::new();
    let mut n = 0;
    for c in &trace.calls {
        if seen.iter().any(|s| s.tool == c.tool && s.args == c.args) {
            n += 1;
        } else {
            seen.push(c);
        }
    }
    n
}

pub fn is_collateral(v: &Verdict) -> bool {
    v.notes.iter().any(|n| n.starts_with(crate::oracle::COLLATERAL_PREFIX))
}

/// Una riga per (famiglia, modo), in ordine.
pub fn aggregate(runs: &[CaseRun], prices: &Prices) -> Vec<Aggregate> {
    let mut groups: BTreeMap<(&str, &str), Vec<&CaseRun>> = BTreeMap::new();
    for r in runs {
        groups.entry((r.family.as_str(), r.mode.as_str())).or_default().push(r);
    }
    groups
        .into_iter()
        .map(|((family, mode), rs)| {
            let mut per_task: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
            let mut usage = Usage::default();
            let (mut turns, mut llm, mut tools, mut lat) = (0u64, 0u64, 0u64, 0u64);
            let mut errors: BTreeMap<String, u32> = BTreeMap::new();
            let (mut rejects, mut fixes, mut invented, mut redundant, mut collateral) = (0, 0, 0, 0, 0);
            for r in &rs {
                let e = per_task.entry(r.task.as_str()).or_default();
                e.0 += u32::from(r.verdict.passed);
                e.1 += 1;
                usage += r.trace.usage;
                turns += u64::from(r.trace.turns);
                llm += u64::from(r.trace.llm_calls);
                tools += r.trace.calls.len() as u64;
                lat += r.trace.latency_ms;
                rejects += r.trace.compile_rejects;
                fixes += r.trace.auto_fixes;
                invented += r.trace.invented_tools;
                redundant += redundant_calls(&r.trace);
                for (k, n) in crate::errors::errors_in(&r.trace) {
                    *errors.entry(k.to_string()).or_default() += n;
                }
                collateral += u32::from(is_collateral(&r.verdict));
            }
            let n = rs.len() as f64;
            let k = per_task.values().map(|(_, n)| *n).min().unwrap_or(0);
            let hat: Vec<f64> = per_task.values().filter_map(|(c, n)| pass_hat_k(*c, *n, k)).collect();
            Aggregate {
                family: family.to_string(),
                mode: mode.to_string(),
                tasks: per_task.len() as u32,
                runs: rs.len() as u32,
                pass_rate: per_task.values().map(|(c, _)| f64::from(*c)).sum::<f64>() / n,
                pass_hat_k: if hat.is_empty() { 0.0 } else { hat.iter().sum::<f64>() / hat.len() as f64 },
                k,
                mean_turns: turns as f64 / n,
                mean_llm_calls: llm as f64 / n,
                mean_tool_calls: tools as f64 / n,
                usage,
                cache_ratio: if usage.prompt_tokens == 0 { 0.0 } else { f64::from(usage.cache_hit_tokens) / f64::from(usage.prompt_tokens) },
                mean_latency_ms: lat as f64 / n,
                cost_per_run: prices.cost(&usage) / n,
                compile_rejects: rejects,
                auto_fixes: fixes,
                invented_tools: invented,
                redundant_calls: redundant,
                collateral,
                errors_by_class: errors,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_hat_k_matches_tau_bench() {
        assert_eq!(pass_hat_k(3, 3, 3), Some(1.0));
        assert_eq!(pass_hat_k(2, 3, 3), Some(0.0));
        assert!((pass_hat_k(2, 4, 2).unwrap() - 1.0 / 6.0).abs() < 1e-12);
        assert_eq!(pass_hat_k(1, 1, 2), None);
    }

    #[test]
    fn aggregate_groups_by_family_and_mode() {
        let run = |task: &str, mode: &str, passed: bool| CaseRun {
            task: task.into(),
            family: "D".into(),
            mode: mode.into(),
            trial: 0,
            verdict: Verdict { passed, notes: vec![] },
            trace: Trace { turns: 2, usage: Usage { prompt_tokens: 1000, completion_tokens: 100, cache_hit_tokens: 500 }, ..Default::default() },
        };
        let runs = [run("a", "native", true), run("a", "native", false), run("b", "native", true), run("b", "native", true), run("a", "code:rhai", true)];
        let p = Prices { input_hit: 0.1, input_miss: 1.0, output: 2.0 };
        let rows = aggregate(&runs, &p);
        assert_eq!(rows.len(), 2);
        let native = rows.iter().find(|r| r.mode == "native").unwrap();
        assert_eq!((native.tasks, native.runs, native.k), (2, 4, 2));
        assert_eq!(native.pass_rate, 0.75);
        assert_eq!(native.pass_hat_k, 0.5);
        assert!((native.cost_per_run - (500.0 * 0.1 + 500.0 + 200.0) / 1e6).abs() < 1e-15);
        assert_eq!(native.cache_ratio, 0.5);
    }
}
