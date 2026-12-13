use serde_json::json;

use techne_core::testkit::{Programs, conformance, run, run_with, stop_after};
use techne_core::{ErrorKind, Limits};
use crate::PythonRuntime;

const PYTHON_PROGRAMS: Programs = Programs {
    call_and_print: r#"r = integra(f="x^2", da="0", a="1")
print(r["risultato"])"#,
    value: r#"r = integra({"f": "x^2", "da": "0", "a": "1"})
{"area": r["risultato"]}"#,
    catch_tool_error: r#"try:
    integra(f="errore")
except Exception as e:
    print("preso:", e)"#,
    not_allowed_caught: r#"try:
    cancella_tutto({})
except Exception:
    pass"#,
    too_many_calls: r#"for i in range(31):
    integra(f="x")"#,
    infinite_loop: "while True:\n    pass",
    syntax_error_line2: "x = 1\ny = (",
    files: r#"scrivi_file("/lavoro/a.txt", "ciao")
print(leggi_file("/lavoro/a.txt"))"#,
    escape: "import os\nprint(os.listdir('/'))",
    proposal: r#"p = proponi_nota(testo="x")
print(p["proposta"])"#,
    unverified: r#"r = integra(f="x^2")
print(r["risultato"])
print(0.5 * 3.7)"#,
};

#[test]
fn python_conformance() {
    conformance(&PythonRuntime, &PYTHON_PROGRAMS);
}

#[test]
fn python_kwargs_and_positional_dict_are_the_same_call() {
    let o = run(&PythonRuntime, "integra(f='x')\nintegra({'f': 'x'})\nintegra(f='x', da='0')");
    assert!(o.ok(), "{:?}", o.error);
    assert_eq!(o.calls[0].args, json!({"f": "x"}));
    assert_eq!(o.calls[1].args, json!({"f": "x"}));
    assert_eq!(o.calls[2].args, json!({"f": "x", "da": "0"}));
}

#[test]
fn python_runtime_error_reports_the_line() {
    let o = run(&PythonRuntime, "a = 1\nb = 2\nc = a / 0\n");
    let e = o.error.expect("deve fallire");
    assert_eq!((e.kind, e.line), (ErrorKind::Runtime, Some(3)), "{e:?}");
    assert!(e.message.contains("ZeroDivisionError"), "{e:?}");
}

#[test]
fn python_data_and_value_round_trip() {
    let o = run(&PythonRuntime, "r = deriva()\n[r['dati'], r['risultato'], 2, 1.5, True]");
    assert!(o.ok(), "{:?}", o.error);
    assert_eq!(o.value, Some(json!([null, "f' = 2*x", 2, 1.5, true])));
}

#[test]
fn python_deep_recursion_is_a_limit() {
    let o = run_with(
        &PythonRuntime,
        "def f(n):\n    return f(n + 1)\nf(0)",
        &Limits { max_call_depth: 20, ..Limits::default() },
        stop_after(u32::MAX),
    );
    assert_eq!(o.error.map(|e| e.kind), Some(ErrorKind::Limit));
}
