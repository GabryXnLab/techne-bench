use std::sync::{Arc, Mutex};

use serde_json::json;
use techne_core::testkit::{FakeBackend, policy, stop_after};
use techne_core::{Executor, Gate, Lang, Limits, RunOutcome, ToolSpec, Vfs};

use crate::check::{IssueKind, check};
use crate::flow::flow;
use crate::ir::{Arg, AssignOp, Expr, Lit, Pattern, Place, Prop, PropKey, SourceLang, StmtKind};
use crate::prov::{Origin, outputs};
use crate::{CheckedExecutor, ErrorKind, compile_py, compile_ts};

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

// Semantica di Python contro l'IR (caccia del 24/12). Flusso e provenienza sono i consumatori: un legame
// perso fra chi scrive una variabile e chi la legge è un parallelismo sbagliato o un esito dato per letterale.

fn deps(src: &str) -> Vec<Vec<u32>> {
    flow(&ok(src), &catalog()).nodes.into_iter().map(|n| n.deps).collect()
}

fn origins(src: &str) -> Vec<Vec<Origin>> {
    outputs(&ok(src)).into_iter().map(|o| o.origins).collect()
}

fn tool(call: u32, path: &[&str]) -> Origin {
    Origin::Tool { call, path: path.iter().map(|s| s.to_string()).collect() }
}

/// CPython ha l'ambito di funzione: ciò che si assegna in un ramo, in un `try` o in un ciclo si legge dopo.
#[test]
fn names_bound_inside_a_block_are_read_after_it() {
    let branches = "if True:\n    r = integra(f=\"x\")\nelse:\n    r = deriva(f=\"y\")\nintegra(f=r[\"risultato\"])";
    assert_eq!(deps(branches), vec![vec![], vec![], vec![0, 1]]);
    let tried = "try:\n    r = integra(f=\"x\")\nexcept Exception:\n    r = None\nprint(r[\"risultato\"])";
    assert_eq!(origins(tried), vec![vec![tool(0, &["risultato"])]]);
    let looped = "r = integra(f=\"x\")\nfor voce in r[\"dati\"]:\n    pass\nderiva(f=voce)";
    assert_eq!(deps(looped), vec![vec![], vec![0]]);
    // Legge il giro di prima, assegnato più sotto nello stesso ciclo.
    let previous = "for i in range(3):\n    if i > 0:\n        deriva(f=prima)\n    prima = integra(f=\"x\")[\"risultato\"]";
    assert_eq!(deps(previous).len(), 2);
    assert!(matches!(&ok(previous).body[0].kind, StmtKind::Let { pat: Pattern::Ident(n), init: None, .. } if n == "prima"));
}

#[test]
fn global_parameter_tuple_and_walrus_keep_their_variable() {
    let global = "def carica():\n    global r\n    r = integra(f=\"x\")\ncarica()\nderiva(f=r[\"risultato\"])";
    assert_eq!(deps(global), vec![vec![], vec![0]]);
    let param = "def f(x):\n    if True:\n        x = integra(f=x)\n    return x\nderiva(f=f(\"a\")[\"risultato\"])";
    assert_eq!(deps(param), vec![vec![], vec![0]]);
    let tuple = "a = \"\"\nif True:\n    a, b = integra(f=\"x\"), 1\nderiva(f=a)";
    assert_eq!(deps(tuple), vec![vec![], vec![0]]);
    let walrus = "if (r := integra(f=\"x\")):\n    pass\nderiva(f=r[\"risultato\"])";
    assert_eq!(deps(walrus), vec![vec![], vec![0]]);
    // PEP 572: il walrus di una comprehension assegna nell'ambito che la contiene.
    let inside = "v = [y for i in [1] if (y := integra(f=\"x\"))]\nderiva(f=y)";
    assert_eq!(deps(inside), vec![vec![], vec![0]]);
}

/// La variabile di una comprehension è sua: non tocca quella esterna con lo stesso nome.
#[test]
fn comprehension_variable_does_not_leak() {
    let src = "x = integra(f=\"x\")\nys = [x for x in [1, 2]]\nderiva(f=x[\"risultato\"])\nprint(ys)";
    assert_eq!(deps(src), vec![vec![], vec![0]]);
    assert_eq!(origins(src), vec![vec![Origin::Literal]]);
}

/// Dove l'assegnazione e gli usi stanno nello stesso blocco o sotto, il controllo dei campi vede ancora il tipo.
#[test]
fn a_name_used_under_its_block_stays_typed() {
    let mut p = ok("r = integra(f=\"x\")\nif True:\n    print(r[\"risultat\"])");
    let report = check(&mut p, &catalog(), &[]);
    assert_eq!(report.issues.iter().map(|i| i.kind).collect::<Vec<_>>(), vec![IssueKind::UnknownField]);
}

#[test]
fn chained_comparison_evaluates_the_middle_once() {
    let p = ok("print(0 < integra(f=\"x\")[\"risultato\"] < 10)");
    assert_eq!(p.tool_calls(), vec![("integra".to_string(), 1)]);
    assert_eq!(flow(&p, &catalog()).max_calls, Some(1));
}

/// `[0] + xs` e `xs += [y]` concatenano: i valori restano quelli degli esiti, non sono calcolati.
#[test]
fn list_concatenation_keeps_provenance() {
    let src = "r = integra(f=\"x\")\nprint([0] + r[\"dati\"])\nxs = []\nxs += [r[\"risultato\"]]\nprint(xs)";
    assert_eq!(origins(src), vec![vec![tool(0, &["dati"])], vec![tool(0, &["risultato"])]]);
}

#[test]
fn bare_raise_rethrows_and_assert_keeps_source_order() {
    let p = ok("try:\n    pass\nexcept Exception as e:\n    raise\ntry:\n    pass\nexcept:\n    raise");
    for (s, want) in p.body.iter().zip(["e", "__py_exc"]) {
        let StmtKind::Try { catch: Some(c), .. } = &s.kind else { panic!("{s:?}") };
        assert_eq!(c.param, Some(Pattern::Ident(want.into())));
        assert!(matches!(&c.body[0].kind, StmtKind::Throw(Expr::Var(n)) if n == want));
    }
    let p = ok("assert integra(f=\"x\"), deriva(f=\"y\")");
    assert_eq!(p.tool_calls(), vec![("integra".to_string(), 1), ("deriva".to_string(), 1)]);
}

/// Guardia: `break` e `continue` dentro `try … finally` restano dove CPython li ha.
#[test]
fn finally_with_break_and_continue_keeps_its_shape() {
    let p = ok("for i in range(3):\n    try:\n        if i:\n            break\n        continue\n    finally:\n        integra(f=\"x\")");
    let StmtKind::ForOf { body, .. } = &p.body[0].kind else { panic!("{:?}", p.body[0]) };
    let StmtKind::Try { body, catch: None, finally } = &body[0].kind else { panic!("{:?}", body[0]) };
    assert!(matches!(&body[0].kind, StmtKind::If { then, .. } if matches!(then[0].kind, StmtKind::Break)));
    assert!(matches!(body[1].kind, StmtKind::Continue));
    assert_eq!(finally.len(), 1);
}

struct PySpy(Mutex<Vec<String>>);

impl Executor for PySpy {
    fn lang(&self) -> Lang {
        Lang::Python
    }

    fn execute(&self, program: &str, _: &Arc<Gate>, _: &Limits) -> RunOutcome {
        self.0.lock().unwrap().push(program.to_string());
        RunOutcome {
            lang: Lang::Python,
            stdout: String::new(),
            truncated: 0,
            value: None,
            calls: vec![],
            proposals: vec![],
            unverified: vec![],
            fixes: vec![],
            error: None,
        }
    }
}

/// Guardia: `%`, `//` e indici negativi hanno nell'IR il nome dell'operatore JavaScript, ma a girare è il
/// sorgente Python com'è (in CPython `-7 % 3 == 2` e `-7 // 3 == -3`), mai `emit_js`; per la provenienza
/// restano calcoli sugli esiti, e un indice negativo è un elemento dell'esito.
#[test]
fn modulo_floor_division_and_negative_index_run_as_python() {
    let src = "xs = [1, 2, 3]\nprint(-7 % 3, -7 // 3, xs[-1], xs[-2:])";
    let ex = CheckedExecutor::new(PySpy(Mutex::default()), catalog(), vec![]);
    let limits = Limits::default();
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
    ex.execute(src, &gate, &limits);
    assert_eq!(*ex.inner().0.lock().unwrap(), vec![src.to_string()]);
    let src = "r = integra(f=\"x\")\nprint(r[\"dati\"][-1])\nprint(r[\"risultato\"] // 3 % 5)";
    assert_eq!(origins(src), vec![vec![tool(0, &["dati", "*"])], vec![Origin::Computed { from: vec![0] }]]);
}

/// Sorgente troncato in ogni punto o storto: un errore o un programma, mai un panico. L'annidamento a fondo
/// non è qui: lo stack lo protegge chi esegue.
#[test]
fn malformed_source_never_panics() {
    let odd = [
        "", "\u{0}", "def", "x = (", "f\"{", "a = b = ", "for in :", "x, *y, *z = 1", "lambda: (yield)", "\t\tx",
        "é = 1\nprint(é)", "x[::] = 1", "raise", "(x := 1)", "del x", "global x\nx += 1", "nonlocal x", "x.y += [1]",
        "[a for a in]", "print(a < b < )", "def f(*, a, *b): pass", "try:\n    pass\nexcept* E:\n    pass",
    ];
    for src in odd {
        let _ = compile_py(src);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/python");
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap() {
        let src = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for (i, _) in src.char_indices().step_by(7) {
            let _ = compile_py(&src[..i]);
            let _ = compile_py(&src[i..]);
        }
        n += 1;
    }
    assert!(n >= 100, "corpus troppo piccolo: {n}");
}
