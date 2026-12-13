use crate::RhaiRuntime;
use techne_core::testkit::{Programs, conformance, run};
use techne_core::ErrorKind;

const RHAI_PROGRAMS: Programs = Programs {
    call_and_print: r#"let r = integra(#{f: "x^2", da: "0", a: "1"}); print(r.risultato);"#,
    value: r#"let r = integra(#{f: "x^2", da: "0", a: "1"}); #{area: r.risultato}"#,
    catch_tool_error: r#"try { integra(#{f: "errore"}); } catch (e) { print("preso: " + e); }"#,
    not_allowed_caught: r#"try { cancella_tutto(#{}); } catch (e) { }"#,
    too_many_calls: r#"for i in 0..31 { integra(#{f: "x"}); }"#,
    infinite_loop: "loop { }",
    syntax_error_line2: "let a = 1;\nlet b = (;",
    files: r#"scrivi_file("/lavoro/a.txt", "ciao"); print(leggi_file("/lavoro/a.txt"));"#,
    escape: r#"import "os" as os; os::exec("ls");"#,
    proposal: r#"let r = proponi_nota(#{testo: "x"}); print(r.proposta);"#,
    unverified: "let r = integra(#{f: \"x^2\"}); print(r.risultato); print(0.5 * 3.7);",
};

#[test]
fn rhai_conformance() {
    conformance(&RhaiRuntime, &RHAI_PROGRAMS);
}

#[test]
fn rhai_eval_non_disponibile() {
    let o = run(&RhaiRuntime, r#"eval("1 + 1")"#);
    assert!(o.error.is_some(), "{:?}", o.stdout);
}

#[test]
fn rhai_errore_dello_strumento_ha_messaggio_e_suggerimento() {
    let o = run(&RhaiRuntime, r#"integra(#{f: "errore"})"#);
    let e = o.error.expect("deve fallire");
    assert_eq!(e.kind, ErrorKind::Tool);
    assert!(e.message.contains("espressione non valida"), "{e:?}");
    assert!(e.message.contains("usa ^ per le potenze") || e.hint.is_some(), "{e:?}");
}

#[test]
fn rhai_errore_a_runtime_ha_la_riga() {
    let o = run(&RhaiRuntime, "let a = 1;\nlet b = 2;\nlet c = a + variabile_inesistente;");
    let e = o.error.expect("deve fallire");
    assert_eq!((e.kind, e.line), (ErrorKind::Runtime, Some(3)), "{e:?}");
}

#[test]
fn rhai_funzione_dell_utente_e_valore_finale() {
    let o = run(&RhaiRuntime, "fn quad(x) { x * x }\nquad(7)");
    assert!(o.ok(), "{:?}", o.error);
    assert_eq!(o.value, Some(serde_json::json!(49)));
}
