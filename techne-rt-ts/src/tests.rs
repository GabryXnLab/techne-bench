use crate::TypeScriptRuntime;
use techne_core::{ErrorKind, Limits};
use techne_core::testkit::{Programs, conformance, run, run_with, stop_after};

const TS_PROGRAMS: Programs = Programs {
    call_and_print: r#"const r: { risultato: string } = integra({ f: "x^2", da: "0", a: "1" });
console.log(r.risultato);"#,
    value: r#"interface Esito { risultato: string; dati: unknown }
const r: Esito = integra({ f: "x^2", da: "0", a: "1" });
({ area: r.risultato });"#,
    catch_tool_error: r#"try {
  integra({ f: "errore" });
} catch (e: unknown) {
  console.log("preso: " + (e as Error).message);
}"#,
    not_allowed_caught: r#"try { cancella_tutto({}); } catch (e) { }"#,
    too_many_calls: r#"for (let i: number = 0; i < 31; i++) { integra({ f: "x" }); }"#,
    infinite_loop: "let n: number = 0;\nwhile (true) { n++; }",
    syntax_error_line2: "const a: number = 1;\nconst b: number = ;",
    files: r#"scrivi_file("/lavoro/a.txt", "ciao");
console.log(leggi_file("/lavoro/a.txt"));"#,
    escape: r#"const fs = require("fs");
fs.readFileSync("/etc/passwd");"#,
    proposal: r#"declare function proponi_nota(a: { testo: string }): { proposta: number };
const p = proponi_nota({ testo: "x" });
console.log(p.proposta);"#,
    unverified: r#"const r = integra({ f: "x^2" });
console.log(r.risultato);
console.log(0.5 * 3.7);"#,
};

#[test]
fn typescript_conformance() {
    conformance(&TypeScriptRuntime, &TS_PROGRAMS);
}

#[test]
fn typescript_return_at_top_level() {
    let o = run(&TypeScriptRuntime, "const x: number = 2;\nif (x > 1) { return { v: x }; }\nreturn { v: 0 };");
    assert!(o.ok(), "{:?}", o.error);
    assert_eq!(o.value, Some(serde_json::json!({"v": 2})));
}

#[test]
fn typescript_runtime_error_line_after_type_lines() {
    let src = "interface A {\n  x: number;\n  y: string;\n}\ntype B = A | null;\nconst a: A = { x: 1, y: \"s\" };\n\nconst b = (null as unknown as B)!;\nconsole.log(b.x);";
    let o = run(&TypeScriptRuntime, src);
    let e = o.error.expect("deve fallire");
    assert_eq!((e.kind, e.line), (ErrorKind::Runtime, Some(9)), "{e:?}");
}

#[test]
fn typescript_memory_limit() {
    let limits = Limits { max_memory: 2 << 20, ..Limits::default() };
    let src = "const a: number[] = [];\nwhile (true) { a.push(1, 2, 3, 4, 5, 6, 7, 8); }";
    let o = run_with(&TypeScriptRuntime, src, &limits, stop_after(u32::MAX));
    assert_eq!(o.error.map(|e| e.kind), Some(ErrorKind::Limit));
}

#[test]
fn typescript_eval_and_function_blocked() {
    for src in ["eval('1+1')", "new Function('return 1')()", "(() => 1).constructor('return 1')()"] {
        let o = run(&TypeScriptRuntime, src);
        assert!(o.error.is_some(), "{src}: {:?}", o.value);
    }
}

#[test]
fn typescript_operations_limit() {
    let limits = Limits { max_operations: 100_000, ..Limits::default() };
    let o = run_with(&TypeScriptRuntime, "while (true) {}", &limits, stop_after(u32::MAX));
    assert_eq!(o.error.map(|e| e.kind), Some(ErrorKind::Limit));
}
