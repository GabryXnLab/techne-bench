//! K4.1: gli stub tipizzati di una famiglia nel System, al posto della sola riga d'indice. Ogni stub è la
//! firma completa (con il tipo di `dati` se lo strumento dichiara `output_schema`) più una chiamata d'esempio:
//! con esempi la precisione nell'uso degli strumenti sale (Anthropic, 72 → 90%, `RICERCA.md` §1). Stesse
//! garanzie dell'indice: deterministici byte per byte, perché stanno nel prefisso in cache.

use std::fmt::Write as _;

use serde_json::{Map, Value, json};
use techne_core::{Effect, Lang, ToolSpec, canonical_json};

use crate::{props, py_ident, signature};

/// Gli stub di `modules` in `lang`, per famiglia e nome, ciascuno con la sua chiamata d'esempio.
pub fn stubs(lang: Lang, modules: &[ToolSpec]) -> String {
    let mut sorted: Vec<&ToolSpec> = modules.iter().collect();
    sorted.sort_by(|a, b| (&a.module, &a.name).cmp(&(&b.module, &b.name)));
    let comment = if lang == Lang::Python { "#" } else { "//" };
    let mut out = String::new();
    let mut family: Option<&str> = None;
    for m in sorted {
        if family != Some(m.module.as_str()) {
            let _ = writeln!(out, "{comment} famiglia {}", m.module);
            family = Some(&m.module);
        }
        out.push_str(&signature(lang, m));
        let _ = writeln!(out, "{comment} es.: {}", example_call(lang, m));
    }
    out
}

/// Una chiamata d'esempio che compila: il primo `examples` dello strumento, altrimenti gli argomenti
/// obbligatori con un valore del loro tipo; poi la lettura dell'esito (il primo campo di `dati` se è tipizzato).
pub fn example_call(lang: Lang, m: &ToolSpec) -> String {
    let args = match m.examples.first() {
        Some(e) => canonical_json(e.args.clone()),
        None => placeholder_args(&m.canonical_input()),
    };
    let obj = args.as_object().cloned().unwrap_or_default();
    let field = (m.effect != Effect::Propose).then(|| first_output_field(m)).flatten();
    let name = &m.name;
    let note = m.examples.first().map(|e| e.note.trim()).filter(|n| !n.is_empty());
    let call = match lang {
        Lang::TypeScript => {
            let read = field.map_or("r.risultato".to_string(), |f| format!("r.dati{}", ts_access(&f)));
            format!("const r = {name}({}); console.log({read});", ts_lit(&Value::Object(obj)))
        }
        Lang::Python => {
            let call_args = if obj.keys().all(|k| py_ident(k)) {
                sorted(&obj).into_iter().map(|(k, v)| format!("{k}={}", py_lit(v))).collect::<Vec<_>>().join(", ")
            } else {
                py_lit(&Value::Object(obj))
            };
            let read = field.map_or("r[\"risultato\"]".to_string(), |f| format!("r[\"dati\"][{}]", json!(f)));
            format!("r = {name}({call_args}); print({read})")
        }
        Lang::Rhai => {
            let read = field.map_or("r.risultato".to_string(), |f| format!("r.dati[{}]", json!(f)));
            format!("let r = {name}({}); print({read});", rhai_lit(&Value::Object(obj)))
        }
    };
    match note {
        Some(n) => format!("{call} ({n})"),
        None => call,
    }
}

fn placeholder_args(params: &Value) -> Value {
    let map: Map<String, Value> =
        props(params).into_iter().filter(|p| p.required).map(|p| (p.name.to_string(), placeholder(p.schema))).collect();
    Value::Object(map)
}

fn placeholder(schema: &Value) -> Value {
    if let Some(v) = schema.get("examples").and_then(Value::as_array).and_then(|e| e.first()) {
        return v.clone();
    }
    if let Some(v) = schema.get("default").or_else(|| schema.get("enum").and_then(|e| e.get(0))) {
        return v.clone();
    }
    let t = match schema.get("type") {
        Some(Value::Array(ts)) => ts.iter().filter_map(Value::as_str).find(|t| *t != "null").unwrap_or(""),
        Some(Value::String(t)) => t.as_str(),
        _ => "",
    };
    match t {
        "number" | "integer" => json!(1),
        "boolean" => json!(true),
        "array" => json!([]),
        "object" => placeholder_args(schema),
        _ => json!("…"),
    }
}

fn first_output_field(m: &ToolSpec) -> Option<String> {
    let o = canonical_json(m.output_schema.clone()?);
    props(&o).first().map(|p| p.name.to_string())
}

fn ts_access(f: &str) -> String {
    if is_js_ident(f) { format!(".{f}") } else { format!("[{}]", json!(f)) }
}

fn is_js_ident(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// Ordine alfabetico esplicito: con `serde_json/preserve_order` (unificata da un altro crate del workspace)
/// l'ordine interno della mappa cambierebbe, e firme/stub devono restare identici byte per byte.
fn sorted(o: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut v: Vec<_> = o.iter().collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v
}

fn ts_lit(v: &Value) -> String {
    match v {
        Value::Object(o) if o.is_empty() => "{}".into(),
        Value::Object(o) => {
            let fields: Vec<String> = sorted(o)
                .into_iter()
                .map(|(k, v)| if is_js_ident(k) { format!("{k}: {}", ts_lit(v)) } else { format!("{}: {}", json!(k), ts_lit(v)) })
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(ts_lit).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn py_lit(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Object(o) => {
            let fields: Vec<String> = sorted(o).into_iter().map(|(k, v)| format!("{}: {}", json!(k), py_lit(v))).collect();
            format!("{{{}}}", fields.join(", "))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(py_lit).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn rhai_lit(v: &Value) -> String {
    match v {
        Value::Null => "()".into(),
        Value::Object(o) => {
            let fields: Vec<String> = sorted(o).into_iter().map(|(k, v)| format!("{}: {}", json!(k), rhai_lit(v))).collect();
            format!("#{{{}}}", fields.join(", "))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(rhai_lit).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

/// Uno schema JSON ricavato da un esito osservato: per i clienti che non dichiarano `output_schema` ma
/// hanno un esito registrato (il banco, una chiamata di prova). Array tipizzati dal primo elemento.
pub fn schema_of_sample(v: &Value) -> Value {
    match v {
        Value::Null => json!({"type": "null"}),
        Value::Bool(_) => json!({"type": "boolean"}),
        Value::Number(_) => json!({"type": "number"}),
        Value::String(_) => json!({"type": "string"}),
        Value::Array(a) => match a.first() {
            Some(first) => json!({"type": "array", "items": schema_of_sample(first)}),
            None => json!({"type": "array"}),
        },
        Value::Object(o) => {
            let props: Map<String, Value> = sorted(o).into_iter().map(|(k, v)| (k.clone(), schema_of_sample(v))).collect();
            let required: Vec<&String> = sorted(o).into_iter().map(|(k, _)| k).collect();
            json!({"type": "object", "properties": props, "required": required})
        }
    }
}

#[cfg(test)]
#[path = "stubs_tests.rs"]
mod tests;
