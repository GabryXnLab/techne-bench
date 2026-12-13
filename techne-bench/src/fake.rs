//! Backend finto deterministico: una regola per strumento, esiti scelti dagli argomenti, stato che le
//! scritture modificano (per gli oracoli a stato e i danni collaterali).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use techne_core::{BackendReply, ToolBackend};

/// Sostituito dagli argomenti della chiamata in `sets`.
pub const ARGS: &str = "$args";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FakeCase {
    /// Sottoinsieme degli argomenti che sceglie questo esito.
    pub when: Value,
    pub reply: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FakeRule {
    /// Esito se nessun caso combacia; è anche `dati`, e il brief è il suo JSON.
    #[serde(default)]
    pub reply: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<FakeCase>,
    /// Chiavi dello stato impostate da una chiamata riuscita (`"$args"` = gli argomenti).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sets: BTreeMap<String, Value>,
    /// Lo strumento fallisce sempre con questo messaggio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `want` ⊆ `got`: oggetti per chiave, il resto per uguaglianza.
pub fn is_subset(want: &Value, got: &Value) -> bool {
    match (want, got) {
        (Value::Object(w), Value::Object(g)) => w.iter().all(|(k, v)| g.get(k).is_some_and(|gv| is_subset(v, gv))),
        (Value::Number(w), Value::Number(g)) => w == g || w.as_f64() == g.as_f64(),
        _ => want == got,
    }
}

pub struct FakeBackend {
    rules: BTreeMap<String, FakeRule>,
    state: Value,
}

impl FakeBackend {
    pub fn new(rules: BTreeMap<String, FakeRule>, state: Value) -> Self {
        let state = if state.is_null() { Value::Object(Default::default()) } else { state };
        FakeBackend { rules, state }
    }

    pub fn state(&self) -> &Value {
        &self.state
    }
}

impl ToolBackend for FakeBackend {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        let Some(rule) = self.rules.get(tool) else {
            // Distrattore del catalogo: esiste ma non serve al compito.
            return BackendReply::err(format!("«{tool}» non disponibile per questo compito"), None);
        };
        if let Some(e) = &rule.error {
            return BackendReply::err(e.clone(), None);
        }
        let reply = rule.cases.iter().find(|c| is_subset(&c.when, args)).map_or(&rule.reply, |c| &c.reply).clone();
        if let Value::Object(st) = &mut self.state {
            for (k, v) in &rule.sets {
                st.insert(k.clone(), if v == ARGS { args.clone() } else { v.clone() });
            }
        }
        BackendReply::ok(reply.to_string(), reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_compare_as_f64() {
        assert!(is_subset(&json!({"n": 12}), &json!({"n": 12.0, "x": 1})));
        assert!(!is_subset(&json!({"n": 12}), &json!({"n": 12.5})));
    }

    #[test]
    fn cases_pick_by_args_and_writes_change_state() {
        let rules = BTreeMap::from([
            ("autovalori".to_string(), FakeRule {
                reply: json!({"valori": []}),
                cases: vec![FakeCase { when: json!({"n": 2}), reply: json!({"valori": [1, 3]}) }],
                ..Default::default()
            }),
            ("salva".to_string(), FakeRule { reply: json!("ok"), sets: BTreeMap::from([("nota".into(), json!(ARGS))]), ..Default::default() }),
        ]);
        let mut b = FakeBackend::new(rules, Value::Null);
        assert_eq!(b.call("autovalori", &json!({"n": 2, "x": 0})).data, json!({"valori": [1, 3]}));
        assert_eq!(b.call("autovalori", &json!({"n": 5})).data, json!({"valori": []}));
        assert!(!b.call("distrattore", &json!({})).ok);
        b.call("salva", &json!({"testo": "t"}));
        assert_eq!(b.state(), &json!({"nota": {"testo": "t"}}));
    }
}
