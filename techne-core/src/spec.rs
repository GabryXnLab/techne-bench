//! Descrizione generica di uno strumento: ciò che serve a indice, firme, gate e banco, senza i concetti
//! di un cliente. Il cliente traduce il suo registro in [`ToolSpec`] (Athena: `athena-codemode`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Cosa fa uno strumento al mondo, visto dal gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Read,
    /// Calcola una modifica senza applicarla: l'esito diventa una [`crate::Proposal`] che il codice del
    /// cliente valida e applica dopo (l'LLM propone, non scrive).
    Propose,
    /// Applica una modifica. Il gate la esegue solo se la [`crate::Policy`] la ammette esplicitamente.
    Write,
}

/// Da dove viene l'[`Effect`]: un'annotazione di terzi (MCP `readOnlyHint`) è solo dichiarata, e un
/// cliente prudente la tratta come `Write` finché non la verifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectTrust {
    #[default]
    Declared,
    Verified,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Example {
    pub args: Value,
    /// Cosa mostra l'esempio, in una riga.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    /// Famiglia o modulo (`calcolo`, `fisica`, `fs`…): lo decide il cliente; raggruppa indice e firme.
    pub module: String,
    /// Prima frase = riga dell'indice; il resto va nella firma.
    pub description: String,
    /// Quando sceglierlo invece di un altro: è l'innesco che il modello legge (stile Agent Skills).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_to_use: Option<String>,
    /// JSON Schema degli argomenti (un oggetto).
    pub input_schema: Value,
    /// JSON Schema dell'esito; `None` = esito non tipizzato, e le firme lo dicono.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<Value>,
    pub effect: Effect,
    #[serde(default)]
    pub effect_trust: EffectTrust,
    /// Ripetere la chiamata con gli stessi argomenti dà lo stesso esito senza altri effetti: il
    /// compilatore può deduplicarla o rieseguirla.
    #[serde(default)]
    pub idempotent: bool,
    /// Tetto del brief restituito allo script, in byte; oltre si tronca con [`ToolSpec::truncation_hint`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_result_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncation_hint: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<Example>,
}

impl ToolSpec {
    /// Uno strumento in lettura con il minimo dei campi; gli altri si impostano sul valore restituito.
    pub fn read(name: impl Into<String>, module: impl Into<String>, description: impl Into<String>, input_schema: Value) -> Self {
        ToolSpec {
            name: name.into(),
            module: module.into(),
            description: description.into(),
            when_to_use: None,
            input_schema,
            output_schema: None,
            effect: Effect::Read,
            effect_trust: EffectTrust::Declared,
            idempotent: false,
            max_result_bytes: None,
            truncation_hint: None,
            examples: Vec::new(),
        }
    }

    pub fn with_effect(mut self, effect: Effect, trust: EffectTrust) -> Self {
        self.effect = effect;
        self.effect_trust = trust;
        self
    }

    pub fn output_typed(&self) -> bool {
        self.output_schema.is_some()
    }

    /// Lo schema degli argomenti con le chiavi ordinate: indice e firme devono essere deterministici
    /// byte per byte anche se una dipendenza attiva `preserve_order` di serde_json (il prefisso del
    /// prompt deve restare in cache).
    pub fn canonical_input(&self) -> Value {
        canonical_json(self.input_schema.clone())
    }
}

/// `v` con le chiavi degli oggetti ordinate ricorsivamente.
pub fn canonical_json(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut entries: Vec<_> = m.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, canonical_json(v))).collect())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(canonical_json).collect()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn minimal_json_fills_defaults_and_round_trips() {
        let s: ToolSpec = serde_json::from_value(json!({
            "name": "integra", "module": "calcolo", "description": "Integra f.", "input_schema": {}, "effect": "read"
        }))
        .unwrap();
        assert_eq!(s, ToolSpec::read("integra", "calcolo", "Integra f.", json!({})));
        assert!(!s.output_typed());
        assert_eq!(serde_json::from_value::<ToolSpec>(serde_json::to_value(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn canonical_input_sorts_nested_keys() {
        let s = ToolSpec::read("t", "m", "d", json!({"properties": {"b": {"z": 1, "a": 2}, "a": {}}, "type": "object"}));
        assert_eq!(s.canonical_input().to_string(), r#"{"properties":{"a":{},"b":{"a":2,"z":1}},"type":"object"}"#);
    }
}
