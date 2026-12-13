//! Valore astratto della provenienza: le origini e i letterali numerici che porta.

use crate::prov::Origin;

#[derive(Clone, Default)]
pub(crate) struct Val {
    pub(crate) origins: Vec<Origin>,
    pub(crate) lits: Vec<f64>,
}

impl Val {
    pub(crate) fn literal(lits: Vec<f64>) -> Val {
        Val { origins: vec![Origin::Literal], lits }
    }

    pub(crate) fn merge(&mut self, o: Val) {
        for x in o.origins {
            if !self.origins.contains(&x) {
                self.origins.push(x);
            }
        }
        self.lits.extend(o.lits);
        if self.origins.len() > 1 {
            self.origins.retain(|x| *x != Origin::Literal);
        }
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
        Val { origins: vec![Origin::Computed { from }], lits: Vec::new() }
    }

    pub(crate) fn project(&self, seg: &str) -> Val {
        let mut origins = Vec::new();
        for o in &self.origins {
            let n = match o {
                Origin::Tool { call, .. } if seg == "length" => Origin::Computed { from: vec![*call] },
                Origin::Tool { call, path } => Origin::Tool { call: *call, path: path.iter().cloned().chain([seg.to_string()]).collect() },
                other => other.clone(),
            };
            if !origins.contains(&n) {
                origins.push(n);
            }
        }
        Val { origins, lits: self.lits.clone() }
    }
}
