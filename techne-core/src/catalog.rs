//! Controlli sul catalogo da usare nei test di un cliente: ogni azione dell'app ha uno strumento o un'esclusione
//! motivata, ogni strumento si spiega. Tornano elenchi di mancanze da confrontare con il vuoto.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::ToolSpec;
use crate::schema::{Kind, level};

/// Azioni (`id` della palette, che è anche il nome dello strumento o lo diventa con `tool_name`) senza strumento né
/// esclusione, ed esclusioni senza motivo o superate. `excluded` è una lista di `(azione, motivo)`.
pub fn coverage_gaps(actions: &[&str], specs: &[ToolSpec], excluded: &[(&str, &str)], tool_name: impl Fn(&str) -> String) -> Vec<String> {
    let has_tool = |action: &str| {
        let name = tool_name(action);
        specs.iter().any(|s| s.name == name)
    };
    let mut out = Vec::new();
    for a in actions {
        if !has_tool(a) && !excluded.iter().any(|(e, _)| e == a) {
            out.push(format!("«{a}»: né uno strumento né un'esclusione"));
        }
    }
    for (a, why) in excluded {
        if why.trim().is_empty() {
            out.push(format!("«{a}»: esclusione senza motivo"));
        }
        if !actions.contains(a) {
            out.push(format!("«{a}»: esclusa ma non è un'azione"));
        } else if has_tool(a) {
            out.push(format!("«{a}»: esclusa ma ha uno strumento"));
        }
    }
    out
}

/// Oltre questo numero di parametri uno strumento vuole un esempio.
const MANY_PARAMS: usize = 4;

/// Strumenti con testo mancante: descrizione dello strumento e di ogni parametro (anche annidato, in un'alternativa o
/// dietro un `$ref` locale), nomi doppi, esempi assenti quando i parametri sono complessi (annidati, alternative,
/// formati, più di quattro) o incoerenti con lo schema.
pub fn description_gaps(specs: &[ToolSpec]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for s in specs {
        let root = &s.input_schema;
        let top = level(root, root);
        let described = || top.parts.iter().filter(|(_, k)| *k != Kind::Condition);
        let params: BTreeSet<&str> = described().flat_map(|(p, _)| object(p, "properties")).map(|(k, _)| k.as_str()).collect();
        // Senza gli obbligatori dei rami alternativi.
        let required = described().filter(|(_, k)| *k == Kind::Always).filter_map(|(p, _)| p.get("required")?.as_array()).flatten().filter_map(Value::as_str);
        let mut w = Walk { root, complex: false, seen: BTreeSet::new(), gaps: Vec::new() };
        if !seen.insert(&s.name) {
            w.gaps.push("nome usato due volte".into());
        }
        if s.description.trim().is_empty() || s.description.trim() == s.name {
            w.gaps.push("senza descrizione".into());
        }
        w.schema(root, "");
        if (w.complex || params.len() > MANY_PARAMS) && s.examples.is_empty() {
            w.gaps.push("parametri complessi senza esempi".into());
        }
        let mut gaps = w.gaps;
        let examples: Vec<_> = s.examples.iter().filter_map(|e| e.args.as_object()).collect();
        if examples.len() < s.examples.len() {
            gaps.push("gli argomenti di un esempio non sono un oggetto".into());
        }
        for r in required {
            if !params.contains(r) {
                gaps.push(format!("«{r}» obbligatorio ma non fra i parametri"));
            }
            if examples.iter().any(|e| !e.contains_key(r)) {
                gaps.push(format!("un esempio non ha «{r}»"));
            }
        }
        for k in examples.iter().flat_map(|e| e.keys()).filter(|k| !params.contains(k.as_str())) {
            gaps.push(format!("un esempio usa «{k}», che non è un parametro"));
        }
        out.extend(gaps.into_iter().map(|g| format!("{}: {g}", s.name)));
    }
    out
}

fn object<'a>(schema: &'a Value, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> + use<'a> {
    schema.get(key).and_then(Value::as_object).into_iter().flatten()
}

/// Visita dello schema degli argomenti di uno strumento.
struct Walk<'a> {
    root: &'a Value,
    complex: bool,
    /// Schemi già visitati (per indirizzo): ognuno una volta sola, così anche definizioni ricorsive finiscono presto.
    seen: BTreeSet<*const Value>,
    gaps: Vec<String>,
}

impl<'a> Walk<'a> {
    /// `at` è il percorso del parametro che ha questo schema, vuoto alla radice.
    fn schema(&mut self, schema: &'a Value, at: &str) {
        let level = level(self.root, schema);
        self.complex |= level.parts.len() > 1 || !level.unresolved.is_empty();
        self.gaps.extend(level.unresolved.iter().map(|r| format!("riferimento «{r}» non risolto")));
        for (s, kind) in level.parts {
            if kind == Kind::Condition || !self.seen.insert(s) {
                continue;
            }
            if !at.is_empty() {
                self.complex |= ["properties", "items", "prefixItems", "pattern", "format"].iter().any(|k| s.get(k).is_some());
            }
            for (name, p) in object(s, "properties") {
                let path = if at.is_empty() { name.clone() } else { format!("{at}.{name}") };
                if p.get("description").and_then(Value::as_str).is_none_or(|d| d.trim().is_empty()) {
                    self.gaps.push(format!("parametro «{path}» senza descrizione"));
                }
                self.schema(p, &path);
            }
            for items in ["items", "prefixItems"].iter().filter_map(|k| s.get(k)) {
                for item in items.as_array().map_or(std::slice::from_ref(items), Vec::as_slice) {
                    self.schema(item, &format!("{at}[]"));
                }
            }
            if let Some(values) = s.get("additionalProperties").filter(|v| v.is_object()) {
                self.complex = true;
                self.schema(values, &format!("{at}.*"));
            }
        }
    }
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
