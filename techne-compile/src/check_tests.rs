use serde_json::json;
use techne_core::ToolSpec;

use crate::check::{CheckReport, FixKind, IssueKind, check, render};
use crate::compile_ts;

fn catalog() -> Vec<ToolSpec> {
    let closed = |props: serde_json::Value, req: serde_json::Value| json!({"type": "object", "properties": props, "required": req, "additionalProperties": false});
    let mut integra = ToolSpec::read("integra", "calcolo", "Integra.", closed(json!({"f": {"type": "string"}, "var": {"type": "string"}, "da": {"type": "number"}}), json!(["f"])));
    integra.output_schema = Some(json!({"type": "object", "properties": {"valore": {"type": "string"}, "verificato": {"type": "boolean"}}}));
    vec![
        integra,
        ToolSpec::read("deriva", "calcolo", "Deriva.", closed(json!({"f": {"type": "string"}, "var": {"type": "string"}}), json!(["f"]))),
        ToolSpec::read("risolvi", "calcolo", "Risolve.", closed(json!({"eq": {"type": "string"}, "incognita": {"type": "string"}}), json!(["eq"]))),
        ToolSpec::read("matrice", "algebra", "Matrici.", closed(json!({"op": {"enum": ["det", "inversa", "rango"]}, "a": {"type": "string"}, "punti": {"type": "array", "items": {"type": "number"}}}), json!(["op", "a"]))),
        ToolSpec::read("grafico", "scene", "Grafico.", closed(json!({"scena": {"type": "string"}}), json!(["scena"]))),
        ToolSpec::read("coppia", "x", "Due candidate.", closed(json!({"ab1": {"type": "string"}, "ab2": {"type": "string"}}), json!([]))),
        ToolSpec::read("aperto", "x", "Schema aperto.", json!({"type": "object", "properties": {"a": {"type": "string"}}})),
    ]
}

fn run(src: &str) -> (CheckReport, crate::Program) {
    let mut p = compile_ts(src).unwrap();
    let r = check(&mut p, &catalog(), &["leggi_firme"]);
    (r, p)
}

fn kinds(r: &CheckReport) -> Vec<IssueKind> {
    r.issues.iter().map(|i| i.kind).collect()
}

#[test]
fn clean_program_has_no_issues_and_no_fixes() {
    let (r, _) = run("const r = integra({ f: \"x\", da: 1 });\nconsole.log(r.risultato);\nleggi_firme({});");
    assert_eq!(r, CheckReport::default());
    assert_eq!(render(&r, &catalog()), "");
}

#[test]
fn misspelled_tool_with_one_candidate_is_renamed() {
    let (r, p) = run("const r = integr({ f: \"x\" });");
    assert!(r.issues.is_empty(), "{r:?}");
    assert_eq!(r.fixes.len(), 1);
    assert_eq!(r.fixes[0].kind, FixKind::RenameTool { from: "integr".into(), to: "integra".into() });
    assert_eq!(p.tool_calls(), vec![("integra".to_string(), 1)]);
}

#[test]
fn unknown_tool_without_candidate_is_an_issue() {
    let (r, p) = run("zzzzzz({ f: 1 });");
    assert_eq!(kinds(&r), vec![IssueKind::UnknownTool]);
    assert!(r.fixes.is_empty() && r.issues[0].suggestion.is_none());
    assert_eq!(p.tool_calls()[0].0, "zzzzzz");
}

#[test]
fn tool_with_two_near_candidates_is_not_fixed() {
    // «derivo» sta a distanza 1 da «deriva» e «risolvi»? no: due candidate vere con un catalogo apposta.
    let mut p = compile_ts("coppi({});").unwrap();
    let mut tools = catalog();
    tools.push(ToolSpec::read("coppie", "x", "d", json!({})));
    let r = check(&mut p, &tools, &[]);
    assert!(r.fixes.is_empty());
    assert_eq!(kinds(&r), vec![IssueKind::UnknownTool]);
    assert_eq!(r.issues[0].suggestion.as_deref(), Some("coppia"));
}

#[test]
fn misspelled_arg_with_one_candidate_is_renamed() {
    let (r, p) = run("deriva({ f: \"x\", vra: \"x\" });");
    assert!(r.issues.is_empty(), "{r:?}");
    assert_eq!(r.fixes[0].kind, FixKind::RenameArg { from: "vra".into(), to: "var".into() });
    let crate::ir::StmtKind::Expr(crate::ir::Expr::ToolCall { args, .. }) = &p.body[0].kind else { panic!() };
    assert!(format!("{args:?}").contains("\"var\"") && !format!("{args:?}").contains("vra"));
}

#[test]
fn sole_unknown_key_with_sole_missing_required_is_renamed() {
    let (r, _) = run("risolvi({ equazione: \"x^2=4\" });");
    assert!(r.issues.is_empty(), "{r:?}");
    assert_eq!(r.fixes[0].kind, FixKind::RenameArg { from: "equazione".into(), to: "eq".into() });
}

#[test]
fn structural_rename_refused_when_value_type_is_incompatible() {
    let (r, _) = run("matrice({ op: \"det\", matrice: 3 });");
    assert!(r.fixes.is_empty(), "{r:?}");
    assert_eq!(kinds(&r), vec![IssueKind::UnknownArg, IssueKind::MissingArg]);
}

#[test]
fn two_near_candidates_make_the_rename_unsafe() {
    let (r, _) = run("coppia({ ab3: \"x\" });");
    assert!(r.fixes.is_empty(), "{r:?}");
    assert_eq!(kinds(&r), vec![IssueKind::UnknownArg]);
    assert_eq!(r.issues[0].suggestion.as_deref(), Some("ab1"));
}

#[test]
fn spread_disables_missing_and_renames() {
    let (r, _) = run("const base = {};\nrisolvi({ ...base, equazione: \"x\" });");
    assert!(r.fixes.is_empty());
    assert_eq!(kinds(&r), vec![IssueKind::UnknownArg]);
}

#[test]
fn missing_arg_and_empty_call() {
    let (r, _) = run("matrice({ op: \"det\" });\nintegra();");
    assert_eq!(kinds(&r), vec![IssueKind::MissingArg, IssueKind::MissingArg]);
    assert_eq!(r.issues[0].path, "/a");
    assert_eq!(r.issues[1].path, "/f");
}

#[test]
fn wrong_type_is_reported_never_fixed() {
    let (r, _) = run("integra({ f: [\"x\"], da: \"uno\" });");
    assert!(r.fixes.is_empty());
    assert_eq!(kinds(&r), vec![IssueKind::WrongType, IssueKind::WrongType]);
    assert_eq!(r.issues[0].path, "/f");
}

#[test]
fn nested_array_items_are_checked() {
    let (r, _) = run("matrice({ op: \"det\", a: \"1\", punti: [1, \"due\"] });");
    assert_eq!(kinds(&r), vec![IssueKind::WrongType]);
    assert_eq!(r.issues[0].path, "/punti/1");
}

#[test]
fn enum_violation_suggests_closest_value() {
    let (r, _) = run("matrice({ op: \"determinante\", a: \"1\" });\nmatrice({ op: \"rang\", a: \"1\" });");
    assert_eq!(kinds(&r), vec![IssueKind::NotInEnum, IssueKind::NotInEnum]);
    assert_eq!(r.issues[0].suggestion, None);
    assert_eq!(r.issues[1].suggestion.as_deref(), Some("\"rango\""));
}

#[test]
fn non_literal_values_are_not_checked() {
    let (r, _) = run("const n = 3;\nintegra({ f: n, da: n + 1 });\nmatrice({ op: n, a: `m${n}` });");
    assert_eq!(r, CheckReport::default());
}

#[test]
fn open_schema_accepts_extra_keys() {
    let (r, _) = run("aperto({ a: \"x\", altro: 1 });");
    assert_eq!(r, CheckReport::default());
}

#[test]
fn unknown_field_on_typed_output_only() {
    let (r, _) = run("const r = await integra({ f: \"x\" });\nconsole.log(r.risultato, r.risultatto, r.dati.verificato, r.dati.verificatto);\nconst d = deriva({ f: \"x\" });\nconsole.log(d.qualunque);");
    assert_eq!(kinds(&r), vec![IssueKind::UnknownField, IssueKind::UnknownField]);
    assert_eq!(r.issues.iter().map(|i| (i.path.as_str(), i.suggestion.as_deref(), i.line)).collect::<Vec<_>>(), vec![("/risultatto", Some("risultato"), 2), ("/verificatto", Some("verificato"), 2)]);
}

/// `output_schema` descrive `dati` (techne-sigs, techne-core): la busta dell'esito non è nello schema.
#[test]
fn output_schema_types_dati_not_the_envelope() {
    let (r, _) = run("const r = integra({ f: \"x\" });\nconsole.log(r.risultato, r.dati, r.dati.valore, r.dati.verificato);");
    assert!(r.issues.is_empty(), "{r:?}");
    let (r, _) = run("const r = integra({ f: \"x\" });\nconsole.log(r.valore);");
    assert_eq!(kinds(&r), vec![IssueKind::UnknownField]);
    assert_eq!(r.issues[0].suggestion.as_deref(), Some("dati.valore"));
    assert!(r.issues[0].message.contains("r.dati.valore"), "{}", r.issues[0].message);
}

#[test]
fn field_on_shadowed_variable_is_not_checked() {
    let (r, _) = run("const r = integra({ f: \"x\" });\nconst g = (r) => r.altro;");
    assert!(r.issues.is_empty(), "{r:?}");
}

#[test]
fn render_is_deterministic_and_has_fix_and_signature() {
    let src = "integr({ f: \"x\" });\nmatrice({ op: \"rang\", a: \"1\" });\nzzzzzz({});";
    let (r, _) = run(src);
    let a = render(&r, &catalog());
    let (r2, _) = run(src);
    assert_eq!(a, render(&r2, &catalog()));
    assert!(a.contains("Correzione proposta: \"rango\""), "{a}");
    assert!(a.contains("strumento `integr` letto come `integra`"), "{a}");
    assert!(a.contains("matrice({ a: string, op: \"det\" | \"inversa\" | \"rango\", punti?: number[] })"), "{a}");
    assert!(a.contains("integra({ da?: number, f: string, var?: string })"), "{a}");
}

#[test]
fn two_unknown_args_wanting_the_same_param_are_not_renamed() {
    let (r, _) = run("deriva({ f: \"x\", vra: \"x\", vat: \"y\" });");
    assert!(r.fixes.is_empty(), "{r:?}");
    assert_eq!(kinds(&r), vec![IssueKind::UnknownArg; 2]);
}

#[test]
fn thousands_of_unknown_args_are_all_reported() {
    let args: Vec<String> = (0..20_000).map(|i| format!("chiave{i}: 1")).collect();
    let (r, _) = run(&format!("deriva({{ f: \"x\", {} }});", args.join(", ")));
    assert_eq!(r.issues.len(), 20_000);
    assert!(r.fixes.is_empty());
}

#[test]
fn length_prefilter_keeps_the_near_names() {
    use crate::check_schema::near;
    assert_eq!(near("abc", "abcde"), Some(2));
    assert_eq!(near("Integra", "integr"), Some(1));
    assert_eq!(near("abc", "abcdef"), None);
    assert_eq!(near(&"a".repeat(100_000), &"a".repeat(200_000)), None);
}
