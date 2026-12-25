use serde_json::json;

use crate::workspace::*;
use crate::{Effect, Lang, ToolSpec};

fn tool(name: &str, schema: serde_json::Value) -> ToolSpec {
    ToolSpec::read(name, "calcolo", format!("{name}."), schema)
}

fn area(body: &str, catalog: &[ToolSpec]) -> WorkFunction {
    WorkFunction {
        spec: tool("area_sotto", json!({"type": "object", "properties": {"f": {"type": "string"}}})),
        lang: Lang::TypeScript,
        body: body.into(),
        ir: fingerprint(body.as_bytes()),
        deps: catalog.iter().map(|s| Dependency { tool: s.name.clone(), spec: spec_fingerprint(s) }).collect(),
        engine: String::new(),
        state: FnState::Promoted,
        usage: FnUsage::default(),
        eval: None,
        obsolete_because: None,
    }
}

fn catalog() -> Vec<ToolSpec> {
    vec![tool("integra", json!({"type": "object", "properties": {"f": {"type": "string"}, "da": {"type": "string"}, "a": {"type": "string"}}}))]
}

const BODY: &str = "const r = integra({ f: args.f, da: \"0\", a: \"1\" });\nreturn r.dati.valore;";

#[test]
fn draft_evaluate_promote_then_it_is_a_tool_and_a_local_function() {
    let mut ws = Workspace::new("analisi", 2);
    assert_eq!(ws.draft(area(BODY, &catalog())), Ok(Drafted::New));
    assert_eq!(ws.get("area_sotto").map(|f| f.state), Some(FnState::Draft), "una bozza nasce sempre bozza");
    assert!(ws.promoted_specs().is_empty());
    assert!(matches!(ws.promote("area_sotto"), Err(WorkspaceError::State { want: FnState::Evaluated, .. })));
    ws.evaluated("area_sotto", PairedEval { trials: 10, passed_with: 9, passed_without: 6 }, "m1").expect("valutata");
    ws.promote("area_sotto").expect("delta +3");
    assert_eq!(ws.promoted_specs().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["area_sotto"]);
    assert_eq!(ws.prelude(Lang::TypeScript), "function area_sotto(args) {\n  const r = integra({ f: args.f, da: \"0\", a: \"1\" });\n  return r.dati.valore;\n}\n");
    assert!(ws.prelude(Lang::Python).is_empty(), "il preludio è per lingua");
}

#[test]
fn no_promotion_without_a_positive_paired_delta_or_over_the_cap() {
    let mut ws = Workspace::new("analisi", 1);
    ws.draft(area(BODY, &catalog())).expect("bozza");
    ws.evaluated("area_sotto", PairedEval { trials: 10, passed_with: 7, passed_without: 7 }, "m1").expect("valutata");
    assert_eq!(ws.promote("area_sotto"), Err(WorkspaceError::NotBetter { name: "area_sotto".into(), delta: 0 }));
    ws.evaluated("area_sotto", PairedEval { trials: 10, passed_with: 8, passed_without: 7 }, "m1").expect("rivalutata");
    ws.promote("area_sotto").expect("promossa");
    let mut other = area("return 1;", &[]);
    other.spec.name = "uno".into();
    ws.draft(other).expect("bozza");
    ws.evaluated("uno", PairedEval { trials: 4, passed_with: 4, passed_without: 0 }, "m1").expect("valutata");
    assert!(matches!(ws.promote("uno"), Err(WorkspaceError::Full { max: 1, .. })));
}

#[test]
fn writes_are_refused_and_same_ir_is_counted_not_copied() {
    let mut ws = Workspace::new("analisi", 3);
    let mut w = area(BODY, &catalog());
    w.spec.effect = Effect::Write;
    assert_eq!(ws.draft(w), Err(WorkspaceError::NotRead("area_sotto".into())));
    ws.draft(area(BODY, &catalog())).expect("bozza");
    let mut copy = area(BODY, &catalog());
    copy.spec.name = "area_bis".into();
    assert_eq!(ws.draft(copy), Ok(Drafted::SameAs("area_sotto".into())));
    assert_eq!(ws.functions().len(), 1);
    assert_eq!(ws.get("area_sotto").map(|f| f.usage.duplicates), Some(1));
    assert!(matches!(ws.draft(area("return 2;", &[])), Err(WorkspaceError::NameTaken { .. })));
}

#[test]
fn names_that_are_not_short_identifiers_are_refused() {
    let mut ws = Workspace::new("analisi", 3);
    let long = "a".repeat(65);
    for name in ["", "..", "../fuori", "a/b", "a\\b", "due parole", "1uno", "però", "f(args) {}\nfunction g", long.as_str()] {
        let mut f = area(BODY, &catalog());
        f.spec.name = name.into();
        assert_eq!(ws.draft(f), Err(WorkspaceError::BadName(name.into())), "{name:?}");
    }
    let mut huge = area(BODY, &catalog());
    huge.spec.name = "a".repeat(100_000);
    assert_eq!(ws.draft(huge), Err(WorkspaceError::BadName(long)), "l'errore non porta il nome intero");
    assert!(ws.functions().is_empty());
    let mut edge = area(BODY, &catalog());
    edge.spec.name = format!("_{}", "9".repeat(63));
    assert_eq!(ws.draft(edge), Ok(Drafted::New));
}

#[test]
fn reserved_words_are_refused_in_their_own_language() {
    let cases = [
        (Lang::TypeScript, &["return", "function", "class", "await", "arguments"][..], "def"),
        (Lang::Python, &["return", "def", "None", "lambda"][..], "function"),
        (Lang::Rhai, &["return", "fn", "loop", "Fn", "eval", "_", "_1"][..], "def"),
    ];
    for (lang, reserved, fine) in cases {
        let mut ws = Workspace::new("analisi", 3);
        for name in reserved {
            // `_` e `_1` sono nomi per le altre lingue: qui conta solo la lingua della funzione.
            let mut f = area(BODY, &catalog());
            (f.spec.name, f.lang) = ((*name).into(), lang);
            assert_eq!(ws.draft(f), Err(WorkspaceError::BadName((*name).into())), "{lang:?} {name}");
        }
        let mut f = area(BODY, &catalog());
        (f.spec.name, f.lang) = (fine.into(), lang);
        assert_eq!(ws.draft(f), Ok(Drafted::New), "{lang:?} {fine}");
    }
}

#[test]
fn a_stored_name_that_draft_would_refuse_never_reaches_the_prelude() {
    let mut ws = Workspace::new("analisi", 3);
    for (name, body) in [("area_sotto", BODY), ("buona", "return 1;")] {
        let mut f = area(body, &catalog());
        f.spec.name = name.into();
        ws.draft(f).expect("bozza");
        ws.evaluated(name, PairedEval { trials: 2, passed_with: 2, passed_without: 1 }, "m1").expect("valutata");
        ws.promote(name).expect("promossa");
    }
    for bad in ["x(){}; integra({}); function y", "return"] {
        let mut stored = serde_json::to_value(&ws).expect("json");
        stored["functions"][0]["spec"]["name"] = json!(bad);
        let loaded: Workspace = serde_json::from_value(stored).expect("l'archivio si legge comunque");
        assert_eq!(loaded.get(bad).map(|f| f.state), Some(FnState::Obsolete), "{bad}");
        assert_eq!(loaded.prelude(Lang::TypeScript), "function buona(args) {\n  return 1;\n}\n", "{bad}");
        assert_eq!(loaded.promoted_specs().len(), 1, "{bad}");
    }
}

#[test]
fn a_changed_signature_or_engine_makes_it_obsolete() {
    let mut ws = Workspace::new("analisi", 3);
    ws.draft(area(BODY, &catalog())).expect("bozza");
    ws.evaluated("area_sotto", PairedEval { trials: 2, passed_with: 2, passed_without: 1 }, "m1").expect("valutata");
    ws.promote("area_sotto").expect("promossa");
    let mut described = catalog();
    described[0].description = "Integrale definito, riscritto.".into();
    assert!(ws.refresh(&described, "m1").is_empty(), "la descrizione non è il contratto");
    let mut changed = catalog();
    changed[0].input_schema["properties"]["n"] = json!({"type": "number"});
    assert_eq!(ws.refresh(&changed, "m1"), ["area_sotto"]);
    let f = ws.get("area_sotto").expect("c'è");
    assert_eq!((f.state, f.obsolete_because.as_deref()), (FnState::Obsolete, Some("la firma di «integra» è cambiata")));
    assert!(ws.promoted_specs().is_empty());
    ws.draft(area(BODY, &catalog())).expect("una obsoleta si può riscrivere");
    ws.evaluated("area_sotto", PairedEval { trials: 2, passed_with: 2, passed_without: 1 }, "m1").expect("valutata");
    assert_eq!(ws.refresh(&catalog(), "m2"), ["area_sotto"]);
}

#[test]
fn fingerprints_are_stable_and_the_workspace_round_trips() {
    assert_eq!(fingerprint(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fingerprint(b"a"), 0xaf63_dc4c_8601_ec8c);
    let mut ws = Workspace::new("analisi", 3);
    ws.draft(area(BODY, &catalog())).expect("bozza");
    ws.record_use("area_sotto", true).expect("uso");
    let back: Workspace = serde_json::from_str(&serde_json::to_string(&ws).expect("json")).expect("ritorno");
    assert_eq!(back, ws);
}
