//! K7.1 da capo a fondo in TypeScript: bozza → valutata → promossa → preludio → programma → traccia.

use serde_json::json;
use techne_core::testkit::run;
use techne_core::{Dependency, Lang, PairedEval, ToolSpec, WorkFunction, Workspace, fingerprint, spec_fingerprint};
use techne_core::{Effect, FnState, FnUsage};
use techne_rt_ts::TypeScriptRuntime;

const BODY: &str = "const r = integra({ f: args.f, da: \"0\", a: \"1\" });\nreturn r.dati.valore;";

fn integra() -> ToolSpec {
    ToolSpec::read("integra", "calcolo", "integra.", json!({"type": "object", "properties": {"f": {"type": "string"}}}))
}

fn area_sotto() -> WorkFunction {
    WorkFunction {
        spec: ToolSpec::read("area_sotto", "calcolo", "Area sotto f fra 0 e 1.", json!({"type": "object", "properties": {"f": {"type": "string"}}})),
        lang: Lang::TypeScript,
        body: BODY.into(),
        ir: fingerprint(BODY.as_bytes()),
        deps: vec![Dependency { tool: "integra".into(), spec: spec_fingerprint(&integra()) }],
        engine: String::new(),
        state: FnState::Draft,
        usage: FnUsage::default(),
        eval: None,
        obsolete_because: None,
    }
}

#[test]
fn a_promoted_typescript_function_runs_inside_a_program_and_its_calls_are_traced() {
    let mut ws = Workspace::new("analisi", 3);
    ws.draft(area_sotto()).expect("bozza");
    ws.evaluated("area_sotto", PairedEval { trials: 8, passed_with: 7, passed_without: 4 }, "m1").expect("valutata");
    ws.promote("area_sotto").expect("promossa");
    assert_eq!(ws.get("area_sotto").map(|f| f.spec.effect), Some(Effect::Read));

    let program = format!("{}const a = area_sotto({{ f: \"x^2\" }});\nreturn {{ area: a }};", ws.prelude(Lang::TypeScript));
    let o = run(&TypeScriptRuntime, &program);
    assert!(o.ok(), "{:?}\n{program}", o.error);
    let area = o.value.as_ref().and_then(|v| v["area"].as_f64()).expect("area numerica");
    assert!((area - 1.0 / 3.0).abs() < 1e-9, "{:?}", o.value);
    assert_eq!(o.calls.len(), 1, "la chiamata fatta dentro la funzione sta nella traccia");
    assert_eq!(o.calls[0].tool, "integra");
    assert_eq!(o.calls[0].args, json!({"f": "x^2", "da": "0", "a": "1"}));
}
