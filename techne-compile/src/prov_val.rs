//! Valore astratto della provenienza: le origini e i letterali numerici che porta.

use std::collections::{BTreeSet, HashSet};

use crate::prov::Origin;

/// Tetto delle origini di un valore: `x = [x.a, x.b]` ripetuto le triplica a ogni riga. Quelle oltre il
/// tetto si perdono, quindi i loro numeri risultano non verificati (mai il contrario).
pub(crate) const MAX_ORIGINS: usize = 1024;
/// Profondità massima di un percorso: quella oltre cui `serde_json` non legge un esito. Oltre, il percorso
/// resta all'antenato, che copre di più.
pub(crate) const MAX_PATH: usize = 128;

#[derive(Clone, Default)]
pub(crate) struct Val {
    pub(crate) origins: Vec<Origin>,
    /// Come bit (`f64::to_bits`): un insieme, perché `x = x + x` ripetuto li raddoppiava a ogni riga.
    pub(crate) lits: BTreeSet<u64>,
}

impl Val {
    pub(crate) fn literal(lits: Vec<f64>) -> Val {
        Val { origins: vec![Origin::Literal], lits: lits.into_iter().map(f64::to_bits).collect() }
    }

    pub(crate) fn merge(&mut self, o: Val) {
        // Le origini di un `Val` sono già senza doppioni: basta togliere quelle che ho.
        let fresh: Vec<Origin> = {
            let have: HashSet<&Origin> = self.origins.iter().collect();
            o.origins.into_iter().filter(|x| !have.contains(x)).collect()
        };
        self.origins.extend(fresh);
        self.lits.extend(o.lits);
        if self.origins.len() > 1 {
            self.origins.retain(|x| *x != Origin::Literal);
        }
        self.origins.truncate(MAX_ORIGINS);
    }

    pub(crate) fn union(vals: impl IntoIterator<Item = Val>) -> Val {
        let mut out = Val::default();
        vals.into_iter().for_each(|v| out.merge(v));
        if out.origins.is_empty() {
            out.origins.push(Origin::Literal);
        }
        out
    }

    /// L'aritmetica rompe la catena: dipende dalle chiamate degli operandi ma non è più un esito.
    pub(crate) fn computed(vals: impl IntoIterator<Item = Val>) -> Val {
        let mut from: Vec<u32> = Vec::new();
        for v in vals {
            for o in v.origins {
                match o {
                    Origin::Tool { call, .. } => from.push(call),
                    Origin::Computed { from: f } => from.extend(f),
                    Origin::Literal => {}
                }
            }
        }
        from.sort_unstable();
        from.dedup();
        Val { origins: vec![Origin::Computed { from }], lits: BTreeSet::new() }
    }

    pub(crate) fn project(&self, seg: &str) -> Val {
        let mut origins = Vec::new();
        let mut seen = HashSet::new();
        for o in &self.origins {
            let n = match o {
                Origin::Tool { call, .. } if seg == "length" => Origin::Computed { from: vec![*call] },
                Origin::Tool { path, .. } if path.len() >= MAX_PATH => o.clone(),
                Origin::Tool { call, path } => Origin::Tool { call: *call, path: path.iter().cloned().chain([seg.to_string()]).collect() },
                other => other.clone(),
            };
            if seen.insert(n.clone()) {
                origins.push(n);
            }
        }
        Val { origins, lits: self.lits.clone() }
    }
}
