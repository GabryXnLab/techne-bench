//! Classi di errore del corpus K2.1 (`evals/codemode/stats.py`): stesse regole, stesso ordine.
//! Il testo è «kind: messaggio» (errori di programma) o il solo messaggio dello strumento.

use std::collections::BTreeMap;

use crate::task::Trace;

/// Prima regola che combacia sul testo; il resto va in «altro».
pub fn error_class(msg: &str) -> &'static str {
    let full = msg.split(" | chiamate:").next().unwrap_or(msg).to_lowercase();
    let t = full.as_str();
    // Le regole del corpus ancorano `^errore <kind>`: qui il kind è il prefisso «kind: …» (con o senza «errore »).
    let kind = t.strip_prefix("errore ").unwrap_or(t);
    let kind_is = |ks: &[&str]| ks.iter().any(|k| kind.strip_prefix(k).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_')));
    let has = |ps: &[&str]| ps.iter().any(|p| t.contains(p));
    let tool_named = t.match_indices("strumento ").any(|(i, _)| {
        let rest = t[i..].split('|').next().unwrap_or("");
        ["non esiste", "ignoto", "non consentit", "inesistente"].iter().any(|p| rest.contains(p))
    });
    let property_not_found = t.find("property ").is_some_and(|i| t[i..].contains("not found"));
    let key_error = t.match_indices("key").any(|(i, _)| {
        let r = &t[i + 3..];
        r.starts_with("error") || r.chars().next().is_some_and(|c| r[c.len_utf8()..].starts_with("error"))
    });

    if kind_is(&["syntax"]) {
        "sintassi"
    } else if kind_is(&["unsupported", "limit", "timed_out", "too_many_calls"]) || word(t, "import") || word(t, "eval") || has(&["non supportat", "not supported"]) {
        "fuori sottoinsieme"
    } else if kind_is(&["tool_not_allowed"]) || tool_named || has(&["unknown tool", "function not found", "not defined"]) {
        "nome strumento"
    } else if has(&["is not of type", "cannot convert", "non è un numero", "non è un a stringa", "not a number", "not a string", "mismatch"]) || word(t, "expected") || word(t, "atteso") {
        "tipo"
    } else if has(&["parametro `", "additional properties", "required property", "is not one of", "argoment", "obbligator", "missing", "manca", "unknown field"]) {
        "argomento"
    } else if has(&["of undefined", "of null", "undefined", "no such property", "has no attribute", "unknown property", "cannot read", "indexing"]) || property_not_found || key_error {
        "campo esito"
    } else if kind_is(&["tool", "runtime"]) || has(&["divis", "division", "out of range", "out of bounds", "fuori limit", "indice"]) {
        "dato a runtime"
    } else {
        "altro"
    }
}

/// `\bw\b` senza regex.
fn word(t: &str, w: &str) -> bool {
    let alnum = |c: char| c.is_alphanumeric() || c == '_';
    t.match_indices(w).any(|(i, _)| !t[..i].ends_with(alnum) && !t[i + w.len()..].starts_with(alnum))
}

/// Errori di una prova per classe: quelli del programma, più i fallimenti degli strumenti non già
/// contenuti in un errore di programma (in Code Mode l'errore non gestito li ripete).
pub fn errors_in(trace: &Trace) -> BTreeMap<&'static str, u32> {
    let mut out = BTreeMap::new();
    for p in &trace.program_errors {
        *out.entry(error_class(p)).or_default() += 1;
    }
    for e in trace.calls.iter().filter_map(|c| c.error.as_deref()) {
        if !trace.program_errors.iter().any(|p| p.contains(e)) {
            *out.entry(error_class(&format!("tool: {e}"))).or_default() += 1;
        }
    }
    out
}

/// Colonna compatta, per esempio `argomento 3, tipo 1`; «-» se vuota.
pub fn compact(errors: &BTreeMap<String, u32>) -> String {
    let mut v: Vec<(&String, &u32)> = errors.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    if v.is_empty() {
        return "-".into();
    }
    v.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
}
