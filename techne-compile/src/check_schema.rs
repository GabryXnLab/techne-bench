//! Confronto fra un valore letterale dell'IR e un frammento di JSON Schema, distanza di edit e
//! firma compatta di uno strumento. Un valore non letterale non si controlla mai: niente invenzioni.

use serde_json::Value;

use crate::check::IssueKind;
use crate::ir::{Arg, Expr, Lit, Prop, PropKey, UnaryOp};

/// Un difetto di un valore: lo `path` è completo (`/op`, `/punti/0`).
pub(crate) struct Found {
    pub kind: IssueKind,
    pub path: String,
    pub message: String,
    pub suggestion: Option<String>,
}

pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Distanza se `a` e `b` sono abbastanza vicini da essere lo stesso nome scritto male: al più 2 e
/// sempre sotto la lunghezza del più corto (`e` non è un refuso di `z`).
pub(crate) fn near(a: &str, b: &str) -> Option<usize> {
    let (la, lb) = (a.to_lowercase(), b.to_lowercase());
    // La distanza è almeno la differenza di lunghezza: senza, ogni coppia di nomi lunghi costa il prodotto.
    if la.chars().count().abs_diff(lb.chars().count()) > 2 {
        return None;
    }
    let d = edit_distance(&la, &lb);
    (d <= 2 && d < a.chars().count().min(b.chars().count())).then_some(d)
}

/// Il nome più vicino (a pari distanza il primo in ordine alfabetico).
pub(crate) fn closest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    candidates.into_iter().filter_map(|c| near(name, c).map(|d| (d, c))).min().map(|(_, c)| c)
}

fn num(e: &Expr) -> Option<f64> {
    match e {
        Expr::Lit(Lit::Num(n)) => Some(*n),
        Expr::Unary { op: UnaryOp::Neg, expr } => num(expr).map(|n| -n),
        _ => None,
    }
}

/// Tipo JSON del letterale e se è un intero; `None` per tutto ciò che non è letterale.
fn literal_type(e: &Expr) -> Option<(&'static str, bool)> {
    if let Some(n) = num(e) {
        return Some(("number", n.fract() == 0.0));
    }
    match e {
        Expr::Lit(Lit::Str(_)) | Expr::Template { .. } => Some(("string", false)),
        Expr::Lit(Lit::Bool(_)) => Some(("boolean", false)),
        Expr::Lit(Lit::Null) => Some(("null", false)),
        Expr::Array(_) => Some(("array", false)),
        Expr::Object(_) => Some(("object", false)),
        _ => None,
    }
}

fn scalar(e: &Expr) -> Option<Value> {
    if let Some(n) = num(e) {
        return serde_json::Number::from_f64(n).map(Value::Number);
    }
    match e {
        Expr::Lit(Lit::Str(s)) => Some(Value::String(s.clone())),
        Expr::Template { quasis, exprs } if exprs.is_empty() => Some(Value::String(quasis.concat())),
        Expr::Lit(Lit::Bool(b)) => Some(Value::Bool(*b)),
        Expr::Lit(Lit::Null) => Some(Value::Null),
        _ => None,
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

fn type_ok(expected: &str, actual: &str, integral: bool) -> bool {
    match expected {
        "integer" => actual == "number" && integral,
        other => other == actual,
    }
}

fn italian(t: &str) -> &str {
    match t {
        "string" => "una stringa",
        "number" => "un numero",
        "integer" => "un intero",
        "boolean" => "un booleano",
        "array" => "un array",
        "object" => "un oggetto",
        _ => "null",
    }
}

fn expected_types(schema: &Value) -> Vec<&str> {
    match schema.get("type") {
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn shown(v: &Value) -> String {
    v.to_string()
}

/// Controlla `e` (se letterale) contro `schema`; i nodi con `anyOf`/`oneOf`/`allOf`/`$ref`/`not` si saltano.
pub(crate) fn check_value(e: &Expr, schema: &Value, path: &str, out: &mut Vec<Found>) {
    let Some(obj) = schema.as_object() else { return };
    if ["anyOf", "oneOf", "allOf", "$ref", "not"].iter().any(|k| obj.contains_key(*k)) {
        return;
    }
    let Some((actual, integral)) = literal_type(e) else { return };
    if let (Some(Value::Array(allowed)), Some(v)) = (obj.get("enum"), scalar(e)) {
        if !allowed.iter().any(|a| same(a, &v)) {
            let list: Vec<String> = allowed.iter().take(8).map(shown).collect();
            let more = if allowed.len() > 8 { ", …" } else { "" };
            let suggestion = v.as_str().and_then(|s| closest(s, allowed.iter().filter_map(Value::as_str)));
            out.push(Found {
                kind: IssueKind::NotInEnum,
                path: path.into(),
                message: format!("il valore {} di `{path}` non è fra quelli ammessi: {}{more}", shown(&v), list.join(", ")),
                suggestion: suggestion.map(|s| format!("\"{s}\"")),
            });
        }
        return;
    }
    let expected = expected_types(schema);
    if !expected.is_empty() && !expected.iter().any(|t| type_ok(t, actual, integral)) {
        let want = expected.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(" o ");
        out.push(Found {
            kind: IssueKind::WrongType,
            path: path.into(),
            message: format!("`{path}` deve essere di tipo {want}, ma è {}", italian(actual)),
            suggestion: Some(format!("passa un valore di tipo {want}")),
        });
        return;
    }
    match e {
        Expr::Array(items) => {
            let Some(item) = obj.get("items") else { return };
            for (i, a) in items.iter().enumerate() {
                let Arg::Value(x) = a else { break };
                check_value(x, item, &format!("{path}/{i}"), out);
            }
        }
        Expr::Object(props) => {
            let Some(Value::Object(known)) = obj.get("properties") else { return };
            for p in props {
                if let Prop::Init { key: PropKey::Name(k), value } = p
                    && let Some(s) = known.get(k)
                {
                    check_value(value, s, &format!("{path}/{k}"), out);
                }
            }
        }
        _ => {}
    }
}

/// `true` se il valore non è dimostrabilmente incompatibile con lo schema.
pub(crate) fn compatible(e: &Expr, schema: &Value) -> bool {
    let mut v = Vec::new();
    check_value(e, schema, "", &mut v);
    v.is_empty()
}

fn type_label(schema: &Value) -> String {
    if let Some(Value::Array(vals)) = schema.get("enum") {
        let list: Vec<String> = vals.iter().take(8).map(shown).collect();
        return format!("{}{}", list.join(" | "), if vals.len() > 8 { " | …" } else { "" });
    }
    let types = expected_types(schema);
    if types.is_empty() {
        return "any".into();
    }
    types
        .iter()
        .map(|t| match (*t, schema.get("items")) {
            ("array", Some(items)) => format!("{}[]", type_label(items)),
            (t, _) => t.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// `nome({ a: string, b?: number })`: ordine alfabetico, quindi uguale byte per byte a ogni giro.
pub(crate) fn signature(name: &str, input: &Value) -> String {
    let Some(Value::Object(props)) = input.get("properties") else { return format!("{name}()") };
    let required: Vec<&str> = input.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    let mut keys: Vec<&String> = props.keys().collect();
    keys.sort();
    let fields: Vec<String> = keys
        .into_iter()
        .map(|k| format!("{k}{}: {}", if required.contains(&k.as_str()) { "" } else { "?" }, type_label(&props[k])))
        .collect();
    format!("{name}({{ {} }})", fields.join(", "))
}
