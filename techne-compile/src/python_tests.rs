use serde_json::json;
use techne_core::ToolSpec;

use crate::check::{IssueKind, check};
use crate::ir::{Arg, AssignOp, Expr, Lit, Pattern, Place, Prop, PropKey, SourceLang, StmtKind};
use crate::{ErrorKind, compile_py, compile_ts};

fn catalog() -> Vec<ToolSpec> {
    let closed = |props: serde_json::Value, req: serde_json::Value| json!({"type": "object", "properties": props, "required": req, "additionalProperties": false});
    let mut integra = ToolSpec::read("integra", "calcolo", "Integra.", closed(json!({"f": {"type": "string"}, "var": {"type": "string"}, "da": {"type": "number"}}), json!(["f"])));
    integra.output_schema = Some(json!({"type": "object", "properties": {"esito": {"type": "object"}}}));
    vec![integra, ToolSpec::read("deriva", "calcolo", "Deriva.", closed(json!({"f": {"type": "string"}}), json!(["f"])))]
}

fn ok(src: &str) -> crate::Program {
    compile_py(src).unwrap_or_else(|e| panic!("rifiutato: {e:?}"))
}

#[test]
fn python_keyword_call_is_the_same_ir_as_typescript() {
    let py = ok("r = integra(f=\"x\", var=\"t\")\nprint(r[\"risultato\"])");
    let ts = compile_ts("const r = integra({ f: \"x\", var: \"t\" });\nconsole.log(r.risultato);").unwrap();
    assert_eq!(py.lang, SourceLang::Python);
    let (StmtKind::Let { init: Some(a), mutable: false, .. }, StmtKind::Let { init: Some(b), .. }) = (&py.body[0].kind, &ts.body[0].kind) else {
        panic!("{:?}", py.body[0]);
    };
    assert_eq!(a, b);
    assert_eq!(py.tool_calls(), vec![("integra".to_string(), 1)]);
}

#[test]
fn python_dict_argument_and_no_arguments() {
    let p = ok("a = integra({\"f\": \"x\"})\nb = deriva()");
    let StmtKind::Let { init: Some(Expr::ToolCall { args, .. }), .. } = &p.body[0].kind else { panic!() };
    assert!(matches!(&args[..], [Arg::Value(Expr::Object(props))] if matches!(&props[..], [Prop::Init { key: PropKey::Name(k), .. }] if k == "f")));
    let StmtKind::Let { init: Some(Expr::ToolCall { args, .. }), .. } = &p.body[1].kind else { panic!() };
    assert!(args.is_empty());
}

#[test]
fn python_assignments_loops_and_conditions() {
    let p = ok("n = 0\nfor op in [\"a\", \"b\"]:\n    n += 1\n    if op == \"a\":\n        r = integra(f=op)\n    elif n > 1:\n        print(n)\n    else:\n        pass\nx, y = 1, 2\nn = n + 1");
    assert!(matches!(&p.body[0].kind, StmtKind::Let { pat: Pattern::Ident(n), mutable: true, .. } if n == "n"));
    let StmtKind::ForOf { body, .. } = &p.body[1].kind else { panic!("{:?}", p.body[1]) };
    assert!(matches!(&body[0].kind, StmtKind::Assign { target: Place::Var(_), op: AssignOp::Arith(_), .. }));
    let StmtKind::If { then, els, .. } = &body[1].kind else { panic!() };
    assert!(matches!(&then[0].kind, StmtKind::Let { mutable: false, .. }));
    assert!(matches!(&els[0].kind, StmtKind::If { .. }));
    assert!(matches!(&p.body[2].kind, StmtKind::Let { pat: Pattern::Array { .. }, .. }));
    assert!(matches!(&p.body[3].kind, StmtKind::Assign { op: AssignOp::Set, .. }));
}

#[test]
fn python_fstring_is_a_template_and_comprehensions_are_calls() {
    let p = ok("r = integra(f=\"x\")\ns = f\"valore {r['risultato']} e {2 * 3:.2f}!\"\nd = {k: v for k, v in r[\"dati\"].items() if k != \"punti\"}\nl = [i * 2 for i in range(3)]");
    let StmtKind::Let { init: Some(Expr::Template { quasis, exprs }), .. } = &p.body[1].kind else { panic!("{:?}", p.body[1]) };
    assert_eq!(quasis, &["valore ", " e ", "!"]);
    assert!(matches!(&exprs[0], Expr::Field { name, .. } if name == "risultato"));
    assert!(matches!(&exprs[1], Expr::Call { callee, .. } if **callee == Expr::Global("format".into())));
    let StmtKind::Let { init: Some(Expr::Call { callee, .. }), .. } = &p.body[2].kind else { panic!() };
    assert!(matches!(&**callee, Expr::Field { name, .. } if name == "fromEntries"));
    let StmtKind::Let { init: Some(Expr::Call { callee, .. }), .. } = &p.body[3].kind else { panic!() };
    assert!(matches!(&**callee, Expr::Field { name, .. } if name == "map"));
}

#[test]
fn python_get_and_attribute_are_field_accesses() {
    let p = ok("r = integra(f=\"x\")\na = r.get(\"dati\")\nb = r.get(\"dati\", 0)\nc = r.risultato\nd = r[\"non identificatore\"]");
    assert!(matches!(&p.body[1].kind, StmtKind::Let { init: Some(Expr::Field { optional: true, .. }), .. }));
    assert!(matches!(&p.body[2].kind, StmtKind::Let { init: Some(Expr::Logical { .. }), .. }));
    assert!(matches!(&p.body[3].kind, StmtKind::Let { init: Some(Expr::Field { name, .. }), .. } if name == "risultato"));
    assert!(matches!(&p.body[4].kind, StmtKind::Let { init: Some(Expr::Index { index, .. }), .. } if matches!(**index, Expr::Lit(Lit::Str(_)))));
}

#[test]
fn python_defs_lambdas_imports_and_builtins_are_not_tools() {
    let p = ok("import math\ndef f(x, y=2):\n    return deriva(f=str(x))\nfn = lambda t: t + 1\nprint(len([1]), math.sqrt(4), f(1), fn(2))");
    assert_eq!(p.tool_calls(), vec![("deriva".to_string(), 3)]);
}

#[test]
fn python_check_sees_fields_and_arguments() {
    let run = |src: &str| {
        let mut p = ok(src);
        check(&mut p, &catalog(), &[])
    };
    assert!(run("r = integra(f=\"x\", da=1)\nprint(r[\"risultato\"], r.get(\"dati\"), r.dati)").issues.is_empty());
    let bad_field = run("r = integra(f=\"x\")\nprint(r[\"risultat\"])");
    assert_eq!(bad_field.issues.iter().map(|i| i.kind).collect::<Vec<_>>(), vec![IssueKind::UnknownField]);
    // Live K2.6 (B-u): `esito` sta in `dati`; prima il controllo respingeva `r["dati"]` e lasciava passare `r["esito"]`.
    assert!(run("r = integra(f=\"x\")\nprint(r[\"dati\"][\"esito\"][\"contenuto\"], r.get(\"dati\", {}).get(\"esito\"))").issues.is_empty());
    let top = run("r = integra(f=\"x\")\nprint(r[\"esito\"])");
    assert_eq!(top.issues.iter().map(|i| i.suggestion.as_deref()).collect::<Vec<_>>(), vec![Some("dati.esito")]);
    assert_eq!(run("r = integra(f=\"x\")\nprint(r[\"dati\"][\"esit\"])").issues.len(), 1);
    let bad_arg = run("integra(f=\"x\", righe=\"y\")");
    assert_eq!(bad_arg.issues.iter().map(|i| i.kind).collect::<Vec<_>>(), vec![IssueKind::UnknownArg]);
    let fix = run("integra(ff=\"x\")");
    assert_eq!(fix.fixes.len(), 1, "{fix:?}");
}

#[test]
fn python_outside_the_subset_is_an_error_with_line_and_allowed_form() {
    let e = compile_py("x = 1\nclass A:\n    pass\nwith open(\"f\") as h:\n    pass").unwrap_err();
    assert_eq!(e.iter().map(|x| (x.line, x.kind)).collect::<Vec<_>>(), vec![(2, ErrorKind::Unsupported), (4, ErrorKind::Unsupported)]);
    assert!(e.iter().all(|x| x.allowed.is_some()));
    let e = compile_py("import os\nprint(y)").unwrap_err();
    assert_eq!(e.iter().map(|x| (x.line, x.kind)).collect::<Vec<_>>(), vec![(1, ErrorKind::Unsupported), (2, ErrorKind::Unbound)]);
    let e = compile_py("x = (1,\nprint(x").unwrap_err();
    assert_eq!(e[0].kind, ErrorKind::Syntax);
    let e = compile_py("tool(1, a=2)").unwrap_err();
    assert_eq!(e[0].kind, ErrorKind::Unsupported);
}
