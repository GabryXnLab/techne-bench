//! Quali schemi valgono insieme allo stesso livello di un JSON Schema: rami e `$ref` locali compresi. Lo usano la
//! politica (un argomento è dichiarato ovunque lo sia) e i controlli del catalogo, perché vedano gli stessi parametri.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Always,
    /// Un ramo alternativo.
    Maybe,
    /// Un `if`: nomina parametri senza descriverli.
    Condition,
}

pub(crate) struct Level<'a> {
    pub parts: Vec<(&'a Value, Kind)>,
    /// Riferimenti che non si sanno seguire: lì può esserci qualunque parametro.
    pub unresolved: Vec<String>,
}

/// Gli schemi che valgono dove vale `schema`, lui compreso, una volta ciascuno: i cicli di `$ref` finiscono da soli.
pub(crate) fn level<'a>(root: &'a Value, schema: &'a Value) -> Level<'a> {
    let mut out = Level { parts: vec![(schema, Kind::Always)], unresolved: Vec::new() };
    let mut next = 0;
    while let Some(&(s, kind)) = out.parts.get(next) {
        next += 1;
        let list = |k: &str| s.get(k).and_then(Value::as_array).into_iter().flatten();
        let mut found: Vec<(&Value, Kind)> = list("allOf").map(|b| (b, Kind::Always)).collect();
        found.extend(list("oneOf").chain(list("anyOf")).map(|b| (b, Kind::Maybe)));
        found.extend(["then", "else"].iter().filter_map(|k| s.get(k)).map(|b| (b, Kind::Maybe)));
        found.extend(s.get("dependentSchemas").and_then(Value::as_object).into_iter().flat_map(|m| m.values()).map(|b| (b, Kind::Maybe)));
        found.extend(s.get("if").map(|b| (b, Kind::Condition)));
        for r in ["$ref", "$dynamicRef", "$recursiveRef"].iter().filter_map(|k| s.get(k)) {
            match r.as_str().and_then(|r| r.strip_prefix('#')).and_then(|p| root.pointer(p)) {
                Some(target) => found.push((target, Kind::Always)),
                None => out.unresolved.push(r.as_str().map_or_else(|| r.to_string(), str::to_string)),
            }
        }
        for (b, k) in found {
            let k = k.max(kind);
            if !out.parts.iter().any(|(p, seen)| std::ptr::eq(*p, b) && *seen <= k) {
                out.parts.push((b, k));
            }
        }
    }
    out
}

/// Se `arg` può essere un parametro di primo livello. Nel dubbio sì: un riferimento non risolto o nomi per
/// espressione regolare potrebbero dichiararlo.
pub(crate) fn declares(root: &Value, arg: &str) -> bool {
    let l = level(root, root);
    !l.unresolved.is_empty()
        || l.parts.iter().any(|(s, _)| {
            s.get("properties").and_then(|p| p.get(arg)).is_some()
                || s.get("required").and_then(Value::as_array).is_some_and(|r| r.iter().any(|x| x == arg))
                || s.get("patternProperties").is_some()
        })
}
