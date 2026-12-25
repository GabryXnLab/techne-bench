use serde_json::json;

use super::{coverage_gaps, description_gaps};
use crate::{Example, ToolSpec};

fn spec(name: &str, schema: serde_json::Value) -> ToolSpec {
    ToolSpec::read(name, "m", "Fa una cosa.", schema)
}

#[test]
fn every_action_needs_a_tool_or_a_reason() {
    let specs = [spec("host_list", json!({})), spec("pane_split", json!({}))];
    let name = |a: &str| a.replace('.', "_");
    let actions = ["host.list", "pane.split", "app.quit"];
    assert!(coverage_gaps(&actions, &specs, &[("app.quit", "chiude l'app: solo a mano")], name).is_empty());
    assert_eq!(coverage_gaps(&actions, &specs, &[], name), ["«app.quit»: né uno strumento né un'esclusione"]);
    let stale = [("app.quit", " "), ("host.list", "x"), ("mai.vista", "x")];
    assert_eq!(coverage_gaps(&actions, &specs, &stale, name), [
        "«app.quit»: esclusione senza motivo",
        "«host.list»: esclusa ma ha uno strumento",
        "«mai.vista»: esclusa ma non è un'azione",
    ]);
}

#[test]
fn simple_tools_pass_without_examples() {
    let s = spec("a", json!({"properties": {"id": {"type": "string", "description": "Il codice"}}, "required": ["id"]}));
    assert!(description_gaps(&[s, spec("b", json!({}))]).is_empty());
}

#[test]
fn missing_texts_and_examples_are_listed() {
    let mut empty = spec("a", json!({"properties": {"id": {"type": "string"}}, "required": ["x"]}));
    empty.description = " ".into();
    assert_eq!(description_gaps(&[empty.clone(), ToolSpec { description: "Ok.".into(), input_schema: json!({}), ..empty }]), [
        "a: senza descrizione",
        "a: parametro «id» senza descrizione",
        "a: «x» obbligatorio ma non fra i parametri",
        "a: nome usato due volte",
    ]);
}

#[test]
fn complex_parameters_want_coherent_examples() {
    let schema = json!({"properties": {"righe": {"type": "array", "description": "Le righe", "items": {"properties": {"q": {"type": "number"}}}}}, "required": ["righe"]});
    let mut s = spec("a", schema);
    assert_eq!(description_gaps(std::slice::from_ref(&s)), ["a: parametro «righe[].q» senza descrizione", "a: parametri complessi senza esempi"]);
    s.input_schema["properties"]["righe"]["items"]["properties"]["q"]["description"] = json!("Quantità");
    s.examples = vec![Example { args: json!({"riga": 1}), note: "x".into() }];
    assert_eq!(description_gaps(std::slice::from_ref(&s)), ["a: un esempio non ha «righe»", "a: un esempio usa «riga», che non è un parametro"]);
    s.examples[0].args = json!({"righe": [{"q": 1}]});
    assert!(description_gaps(&[s]).is_empty());
    let five: serde_json::Map<_, _> = (0..5).map(|i| (format!("p{i}"), json!({"type": "string", "description": "x"}))).collect();
    assert_eq!(description_gaps(&[spec("b", json!({"properties": five}))]), ["b: parametri complessi senza esempi"]);
}

#[test]
fn alternatives_and_references_at_the_root_are_checked() {
    let bare = json!({"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]});
    for schema in [json!({"oneOf": [bare]}), json!({"anyOf": [bare]}), json!({"allOf": [bare]}), json!({"$ref": "#/$defs/A", "$defs": {"A": bare}})] {
        let got = description_gaps(&[spec("a", schema.clone())]);
        assert_eq!(got, ["a: parametro «id» senza descrizione", "a: parametri complessi senza esempi"], "{schema}");
    }
    assert_eq!(description_gaps(&[spec("a", json!({"$ref": "#/$defs/B"}))]), ["a: riferimento «#/$defs/B» non risolto", "a: parametri complessi senza esempi"]);
    // Anche dentro un parametro, e senza girare in tondo su uno schema ricorsivo.
    let tree = json!({"properties": {"n": {"$ref": "#/$defs/N", "description": "Il nodo"}}, "$defs": {"N": {"properties": {"figlio": {"$ref": "#/$defs/N"}}}}});
    assert_eq!(description_gaps(&[spec("a", tree)]), ["a: parametro «n.figlio» senza descrizione", "a: parametri complessi senza esempi"]);
}

#[test]
fn examples_are_checked_against_the_branches() {
    let p = |n: &str| json!({"properties": {n: {"type": "string", "description": "x"}}, "required": [n]});
    let example = |args| vec![Example { args, note: "x".into() }];
    let mut s = spec("a", json!({"allOf": [p("id")], "oneOf": [p("nome"), p("codice")]}));
    s.examples = example(json!({"id": "1", "codice": "2"}));
    assert!(description_gaps(std::slice::from_ref(&s)).is_empty(), "un ramo alternativo non è obbligatorio");
    s.examples = example(json!({"altro": "2"}));
    assert_eq!(description_gaps(&[s]), ["a: un esempio non ha «id»", "a: un esempio usa «altro», che non è un parametro"]);
}

#[test]
fn an_example_whose_args_are_not_an_object_is_listed() {
    for args in [json!(null), json!([1]), json!("x")] {
        let mut s = spec("a", json!({}));
        s.examples = vec![Example { args, note: "x".into() }];
        assert_eq!(description_gaps(&[s]), ["a: gli argomenti di un esempio non sono un oggetto"]);
    }
}

#[test]
fn items_are_visited_wherever_the_array_is_declared() {
    let item = json!({"properties": {"q": {"type": "number"}}});
    let array = json!({"type": "array", "items": item});
    let with = |p: serde_json::Value| {
        let mut p = p;
        p["description"] = json!("Le righe");
        json!({"properties": {"r": p}, "$defs": {"R": array, "I": item}})
    };
    for (p, path) in [
        (json!({"$ref": "#/$defs/R"}), "r[].q"),
        (json!({"anyOf": [array, {"type": "null"}]}), "r[].q"),
        (json!({"anyOf": [{"$ref": "#/$defs/R"}, {"type": "null"}]}), "r[].q"),
        (json!({"items": {"$ref": "#/$defs/I"}}), "r[].q"),
        (json!({"items": array}), "r[][].q"),
        (json!({"items": [item]}), "r[].q"),
        (json!({"prefixItems": [item]}), "r[].q"),
        (json!({"additionalProperties": item}), "r.*.q"),
    ] {
        let got = description_gaps(&[spec("a", with(p.clone()))]);
        assert_eq!(got, [format!("a: parametro «{path}» senza descrizione"), "a: parametri complessi senza esempi".into()], "{p}");
    }
}

/// Definizioni che si citano tutte a vicenda: la visita resta lineare.
#[test]
fn mutually_recursive_definitions_end_quickly() {
    let refs: serde_json::Map<_, _> = (0..40).map(|i| (format!("p{i}"), json!({"$ref": format!("#/$defs/D{i}"), "description": "x"}))).collect();
    let defs: serde_json::Map<_, _> = (0..40).map(|i| (format!("D{i}"), json!({"properties": refs}))).collect();
    assert_eq!(description_gaps(&[spec("a", json!({"$ref": "#/$defs/D0", "$defs": defs}))]), ["a: parametri complessi senza esempi"]);
}
