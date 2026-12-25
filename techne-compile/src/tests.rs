use crate::ir::{Expr, StmtKind};
use crate::{ErrorKind, compile_ts};

fn tools(src: &str) -> Vec<(String, u32)> {
    match compile_ts(src) {
        Ok(p) => p.tool_calls(),
        Err(e) => panic!("rifiutato: {e:?}"),
    }
}

fn errors(src: &str) -> Vec<crate::CompileError> {
    compile_ts(src).expect_err("doveva essere rifiutato")
}

#[test]
fn free_call_is_a_tool_and_globals_are_not() {
    let p = compile_ts("const r = integra({ f: \"x\" });\nconsole.log(JSON.stringify(r.risultato));").unwrap();
    assert_eq!(p.tool_calls(), vec![("integra".to_string(), 1)]);
    assert_eq!(p.tool_calls, 1);
    let StmtKind::Let { init: Some(Expr::ToolCall { id: 0, tool, .. }), mutable: false, .. } = &p.body[0].kind else {
        panic!("{:?}", p.body[0]);
    };
    assert_eq!(tool, "integra");
}

#[test]
fn local_functions_hoisted_and_shadowing_are_not_tools() {
    let src = "const a = g(\"x\");\nfunction g(f) { return deriva({ f }); }\nconst integra = (x) => x;\nintegra(1);";
    assert_eq!(tools(src), vec![("deriva".to_string(), 2)]);
}

#[test]
fn habitual_constructs_are_accepted() {
    let src = r#"
interface Esito { risultato: string }
type N = number;
async function main(): Promise<void> {
  const [a, b] = await Promise.all([integra({ f: "x" }), deriva({ f: "x^2" })]);
  const { risultato, ...altro } = a as Esito;
  let somma: N = 0;
  try {
    const punti = [1, 2, 3].map((x) => valuta({ x })).filter((v) => v?.y ?? false);
    somma = punti.reduce((s, v) => s + v.y, 0);
    for (const p of punti) { somma += Math.abs(p.y!); }
    for (let i = 0; i < 3; i++) { if (i === 1) continue; }
  } catch (e) {
    console.log(`errore: ${e}`);
  } finally {
    somma ||= 1;
  }
  const o = { ...altro, risultato, [`k${somma}`]: b.risultato, n: Number("2") };
  console.log(JSON.stringify(o), String(somma).replace(/0/g, "o"));
  return o;
}
await main();
"#;
    let names: Vec<String> = tools(src).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["integra", "deriva", "valuta"]);
}

#[test]
fn switch_while_and_function_expressions() {
    let src = "let i = 0;\nwhile (i < 2) { i++; }\ndo { i--; } while (i > 0);\nswitch (i) { case 0: grafico({}); break; default: break; }\nconst f = function rec(n) { return n ? rec(n - 1) : 0; };\nf(3);";
    assert_eq!(tools(src), vec![("grafico".to_string(), 4)]);
}

#[test]
fn out_of_subset_reports_line_and_allowed_form() {
    let errs = errors("const a = 1;\nclass C {}\nimport x from \"y\";\nconst b = this;");
    let lines: Vec<u32> = errs.iter().map(|e| e.line).collect();
    assert_eq!(lines, [2, 3, 4]);
    assert!(errs.iter().all(|e| e.kind == ErrorKind::Unsupported && e.allowed.is_some()));
    let msg = errs[0].to_string();
    assert!(msg.starts_with("riga 2: una classe") && msg.contains("forma ammessa"), "{msg}");
}

#[test]
fn syntax_error_has_line() {
    let errs = errors("const a = 1;\nconst b = (;\n");
    assert_eq!(errs[0].kind, ErrorKind::Syntax);
    assert_eq!(errs[0].line, 2);
}

#[test]
fn unbound_value_is_reported() {
    let errs = errors("console.log(x);");
    assert_eq!(errs[0].kind, ErrorKind::Unbound);
    assert!(errs[0].message.contains("«x»"));
}

#[test]
fn rejected_operators_and_new() {
    let errs = errors("const o = {};\ndelete o.a;\nconst d = new Date();");
    assert_eq!(errs.iter().map(|e| e.line).collect::<Vec<_>>(), [2, 3]);
    assert!(compile_ts("throw new Error(\"no\");").is_ok());
}

#[test]
fn ir_roundtrips_through_json() {
    let p = compile_ts("const r = await integra({ f: `x${1}` });\nconsole.log(r?.a ?? -1);").unwrap();
    let back: crate::Program = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back, p);
}

/// Il `var` di un blocco è la stessa variabile di fuori: `emit_js` ne dichiarerebbe una seconda con `let`.
#[test]
fn var_redeclaring_an_outer_name_is_rejected() {
    let errs = errors("var x = 1;\nif (x) {\n    var x = 2;\n}\nconsole.log(x);");
    assert_eq!(errs.iter().map(|e| (e.line, e.kind)).collect::<Vec<_>>(), [(3, ErrorKind::Unsupported)]);
    assert!(compile_ts("for (var i = 0; i < 2; i++) {}\nfor (var i = 0; i < 2; i++) { var y = i; }").is_ok());
}
