use serde_json::{Value, json};

use super::*;

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

#[test]
fn under_cap_is_byte_identical() {
    let v = json!({"a": [1, 2, 3], "b": "ciao"});
    let s = shape_for_model(&v, 4096, Some("pagina"));
    assert_eq!(s.text, v.to_string());
    assert_eq!(s.truncated_bytes, 0);
}

#[test]
fn numeric_array_gets_head_summary_tail() {
    let v = json!({"valori": (0..10_000).collect::<Vec<i64>>()});
    let s = shape_for_model(&v, 1024, Some("usa l'argomento pagina"));
    assert!(s.text.len() < 1200, "{}", s.text.len());
    let parsed: Value = serde_json::from_str(first_line(&s.text)).unwrap();
    let a = parsed["valori"].as_array().unwrap();
    assert_eq!(a[0], 0);
    assert_eq!(a.last().unwrap(), 9999);
    let marker = a.iter().find(|x| x.is_object()).unwrap();
    assert_eq!(marker["…"], "9992 di 10000 elementi tolti");
    assert_eq!(marker["min"], 4.0);
    assert_eq!(marker["max"], 9995.0);
    assert!(s.text.ends_with("usa l'argomento pagina]"));
    assert_eq!(s.truncated_bytes, v.to_string().len() - first_line(&s.text).len());
}

#[test]
fn nested_matrix_stays_valid_json() {
    let v = json!({"nome": "m", "righe": (0..50).map(|r| (0..50).map(|c| r * c).collect::<Vec<i64>>()).collect::<Vec<_>>()});
    let s = shape_for_model(&v, 2000, None);
    assert!(first_line(&s.text).len() <= 2000);
    let parsed: Value = serde_json::from_str(first_line(&s.text)).unwrap();
    assert_eq!(parsed["nome"], "m");
    assert!(parsed["righe"][0].is_array());
}

#[test]
fn long_string_keeps_head_and_counts_removed() {
    let v = json!({"testo": "é".repeat(5000)});
    let s = shape_for_model(&v, 600, None);
    let parsed: Value = serde_json::from_str(first_line(&s.text)).unwrap();
    let t = parsed["testo"].as_str().unwrap();
    assert!(t.starts_with("éé"));
    assert!(t.contains("byte tolti]"));
    assert!(s.text.len() < 700);
}

#[test]
fn huge_object_falls_back_to_valid_json_string() {
    let v: Value = Value::Object((0..2000).map(|i| (format!("k{i}"), json!(i))).collect());
    let s = shape_for_model(&v, 300, None);
    let parsed: Value = serde_json::from_str(first_line(&s.text)).unwrap();
    assert!(parsed.is_string());
}

#[test]
fn deterministic() {
    let v = json!({"x": (0..3000).map(|i| f64::from(i) * 0.37).collect::<Vec<_>>()});
    assert_eq!(shape_for_model(&v, 800, Some("h")), shape_for_model(&v, 800, Some("h")));
}
