use serde_json::json;
use techne_core::{Example, Lang, ToolSpec};

use super::*;

fn somma() -> ToolSpec {
    ToolSpec::read(
        "somma",
        "aritmetica",
        "Somma due numeri.",
        json!({"type": "object", "required": ["a", "b"], "properties": {"a": {"type": "number"}, "b": {"type": "number"}, "nota": {"type": "string"}}}),
    )
}

fn con_esito() -> ToolSpec {
    ToolSpec { output_schema: Some(schema_of_sample(&json!({"valore": 42, "unità": "m"}))), ..somma() }
}

#[test]
fn example_from_required_placeholders_in_every_lang() {
    assert_eq!(example_call(Lang::TypeScript, &somma()), "const r = somma({ a: 1, b: 1 }); console.log(r.risultato);");
    assert_eq!(example_call(Lang::Python, &somma()), "r = somma(a=1, b=1); print(r[\"risultato\"])");
    assert_eq!(example_call(Lang::Rhai, &somma()), "let r = somma(#{\"a\": 1, \"b\": 1}); print(r.risultato);");
}

#[test]
fn example_reads_first_output_field_and_uses_declared_example() {
    let mut m = con_esito();
    m.examples.push(Example { args: json!({"b": 25, "a": 17}), note: "17 + 25".into() });
    assert_eq!(example_call(Lang::TypeScript, &m), "const r = somma({ a: 17, b: 25 }); console.log(r.dati[\"unità\"]); (17 + 25)");
    assert_eq!(example_call(Lang::Python, &m), "r = somma(a=17, b=25); print(r[\"dati\"][\"unità\"]) (17 + 25)");
}

#[test]
fn typescript_signature_types_dati_from_output_schema() {
    let s = signature(Lang::TypeScript, &con_esito());
    assert!(s.ends_with("}): { risultato: string; dati: { unità: string; valore: number } };\n"), "{s}");
}

#[test]
fn stubs_are_grouped_sorted_and_deterministic() {
    let a = vec![con_esito(), ToolSpec::read("radice", "aritmetica", "Radice.", json!({}))];
    let b: Vec<ToolSpec> = a.iter().rev().cloned().collect();
    for lang in Lang::ALL {
        assert_eq!(stubs(lang, &a), stubs(lang, &b));
    }
    let ts = stubs(Lang::TypeScript, &a);
    assert!(ts.starts_with("// famiglia aritmetica\n/** Radice. */\n"), "{ts}");
    assert!(ts.contains("// es.: const r = radice({}); console.log(r.risultato);\n"));
}

#[test]
fn sample_schema_is_typed_and_required() {
    let s = schema_of_sample(&json!({"xs": [1.5, 2], "ok": true, "vuoto": []}));
    assert_eq!(s["properties"]["xs"], json!({"type": "array", "items": {"type": "number"}}));
    assert_eq!(s["required"], json!(["ok", "vuoto", "xs"]));
}
