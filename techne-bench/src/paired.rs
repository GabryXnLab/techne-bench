//! Confronto appaiato fra due modi (K3.5): stesso compito e stessa prova in A e in B. McNemar esatto
//! sulle discordanti e IC 95% con bootstrap per compito (PRNG fisso: stessi numeri a ogni esecuzione).

use std::collections::BTreeMap;

use crate::metrics::CaseRun;

const REPLICAS: usize = 2000;
const SEED: u64 = 0x5EED_C0DE_2026_1106;

#[derive(Debug, Clone, PartialEq)]
pub struct Paired {
    pub family: String,
    pub mode_a: String,
    pub mode_b: String,
    pub tasks: u32,
    pub both: u32,
    pub only_a: u32,
    pub only_b: u32,
    pub neither: u32,
    /// `pass_rate_b - pass_rate_a` sulle coppie appaiate.
    pub diff: f64,
    pub ci95: (f64, f64),
    pub mcnemar_p: f64,
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// p bilaterale esatto: 2·P(X ≤ min(a,b)) con X ~ Binomiale(a+b, 1/2), al massimo 1.
pub fn mcnemar_exact(only_a: u32, only_b: u32) -> f64 {
    let n = only_a + only_b;
    if n == 0 {
        return 1.0;
    }
    let ln_fact: Vec<f64> = std::iter::once(0.0)
        .chain((1..=n).scan(0.0, |acc, i| {
            *acc += f64::from(i).ln();
            Some(*acc)
        }))
        .collect();
    let ln_half_n = f64::from(n) * 0.5f64.ln();
    let tail: f64 = (0..=only_a.min(only_b))
        .map(|i| (ln_fact[n as usize] - ln_fact[i as usize] - ln_fact[(n - i) as usize] + ln_half_n).exp())
        .sum();
    (2.0 * tail).min(1.0)
}

/// `(successi di B - successi di A, coppie)` per compito.
type TaskPairs = Vec<(i64, i64)>;

fn bootstrap_ci(per_task: &TaskPairs) -> (f64, f64) {
    let n = per_task.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let mut rng = SplitMix64(SEED);
    let mut diffs: Vec<f64> = (0..REPLICAS)
        .map(|_| {
            let (mut d, mut m) = (0i64, 0i64);
            for _ in 0..n {
                let (dd, mm) = per_task[rng.below(n)];
                d += dd;
                m += mm;
            }
            d as f64 / m as f64
        })
        .collect();
    diffs.sort_by(f64::total_cmp);
    (diffs[(REPLICAS as f64 * 0.025) as usize], diffs[(REPLICAS as f64 * 0.975) as usize - 1])
}

/// Una riga per famiglia con almeno una coppia (task, trial) presente in entrambi i modi.
pub fn paired(runs: &[CaseRun], mode_a: &str, mode_b: &str) -> Vec<Paired> {
    type Cells<'a> = BTreeMap<(&'a str, u32), (Option<bool>, Option<bool>)>;
    let mut by_family: BTreeMap<&str, Cells> = BTreeMap::new();
    for r in runs {
        let slot = by_family.entry(&r.family).or_default().entry((&r.task, r.trial)).or_default();
        if r.mode == mode_a {
            slot.0 = Some(r.verdict.passed);
        } else if r.mode == mode_b {
            slot.1 = Some(r.verdict.passed);
        }
    }
    by_family
        .into_iter()
        .filter_map(|(family, cells)| {
            let (mut both, mut only_a, mut only_b, mut neither) = (0, 0, 0, 0);
            let mut tasks: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
            for ((task, _), (a, b)) in cells {
                let (Some(a), Some(b)) = (a, b) else { continue };
                match (a, b) {
                    (true, true) => both += 1,
                    (true, false) => only_a += 1,
                    (false, true) => only_b += 1,
                    (false, false) => neither += 1,
                }
                let e = tasks.entry(task).or_default();
                e.0 += i64::from(b) - i64::from(a);
                e.1 += 1;
            }
            let pairs = both + only_a + only_b + neither;
            if pairs == 0 {
                return None;
            }
            let per_task: TaskPairs = tasks.values().copied().collect();
            Some(Paired {
                family: family.to_string(),
                mode_a: mode_a.to_string(),
                mode_b: mode_b.to_string(),
                tasks: per_task.len() as u32,
                both,
                only_a,
                only_b,
                neither,
                diff: (i64::from(only_b) - i64::from(only_a)) as f64 / f64::from(pairs),
                ci95: bootstrap_ci(&per_task),
                mcnemar_p: mcnemar_exact(only_a, only_b),
            })
        })
        .collect()
}
