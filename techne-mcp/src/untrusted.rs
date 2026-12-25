//! Ciò che un server a monte scrive nel suo elenco di strumenti finisce nel System e nelle firme: qui si
//! scarta o si riduce ciò che vi inserirebbe righe altrui o li farebbe crescere senza misura.

use std::collections::HashSet;

use serde_json::Value;

/// Pagine e byte di un elenco: il cursore è del server, che può non chiuderlo mai.
pub(crate) const MAX_PAGES: usize = 100;
pub(crate) const MAX_LIST_BYTES: usize = 8 << 20;

/// Il limite dei nomi nella specifica MCP. Senza spazi né controlli un nome non apre righe nell'indice.
const MAX_NAME: usize = 128;

pub(crate) fn usable_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_NAME && !name.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Toglie i doppioni dagli array `type`: la firma visita il sottoschema una volta per voce, quindi voci
/// ripetute su schemi annidati la fanno crescere in modo esponenziale.
pub(crate) fn dedup_types(schema: &mut Value) {
    match schema {
        Value::Object(m) => {
            if let Some(Value::Array(types)) = m.get_mut("type") {
                let mut seen = HashSet::new();
                types.retain(|t| t.as_str().is_none_or(|t| seen.insert(t.to_string())));
            }
            m.values_mut().for_each(dedup_types);
        }
        Value::Array(a) => a.iter_mut().for_each(dedup_types),
        _ => {}
    }
}
