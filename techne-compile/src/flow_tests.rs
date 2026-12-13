use serde_json::json;
use techne_core::{Effect, EffectTrust, ToolSpec};

use crate::compile_ts;
use crate::flow::{FlowGraph, flow};

fn spec(name: &str, effect: Effect) -> ToolSpec {
    ToolSpec::read(name, "t", "t", json!({"type": "object"})).with_effect(effect, EffectTrust::Verified)
}

fn tools() -> Vec<ToolSpec> {
    vec![
        spec("a", Effect::Read),
        spec("b", Effect::Read),
        spec("c", Effect::Read),
        spec("d", Effect::Read),
        spec("scrivi", Effect::Write),
        spec("proponi", Effect::Propose),
    ]
}

fn graph(src: &str) -> FlowGraph {
    flow(&compile_ts(src).unwrap_or_else(|e| panic!("{e:?}")), &tools())
}

fn deps(g: &FlowGraph) -> Vec<Vec<u32>> {
    g.nodes.iter().map(|n| n.deps.clone()).collect()
}

#[test]
fn linear_chain_is_sequential() {
    let g = graph("const x = a({});\nconst y = b({ v: x.r });\nconst z = c({ v: y.r });\nconsole.log(z.r);");
    assert_eq!(deps(&g), vec![vec![], vec![0], vec![1]]);
    assert_eq!(g.batches, vec![vec![0], vec![1], vec![2]]);
    assert_eq!(g.critical_path, 3);
    assert_eq!(g.max_calls, Some(3));
}

#[test]
fn promise_all_fans_out_and_joins() {
    let src = "const [x, y] = await Promise.all([a({}), b({})]);\nconst z = c({ p: x.r, q: y.r });";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![], vec![0, 1]]);
    assert_eq!(g.batches, vec![vec![0, 1], vec![2]]);
    assert_eq!(g.critical_path, 2);
}

#[test]
fn independent_sequential_awaits_still_batch_together() {
    let g = graph("const x = await a({});\nconst y = await b({});\nconst z = await c({});");
    assert_eq!(g.batches, vec![vec![0, 1, 2]]);
    assert_eq!(g.critical_path, 1);
}

#[test]
fn destructuring_and_object_fields_carry_dependencies() {
    let src = "const { risultato, dati } = a({});\nconst o = { k: risultato };\nb({ v: o.k });\nc({ w: dati });\nd({ z: 1 });";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![0], vec![0], vec![]]);
    assert_eq!(g.batches, vec![vec![0, 3], vec![1, 2]]);
}

#[test]
fn map_lambda_parameter_carries_the_array_and_is_a_loop() {
    let src = "const xs = a({});\nconst ys = xs.r.map((x) => b({ v: x }));\nc({ ys });";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![0], vec![0, 1]]);
    assert!(g.nodes[1].in_loop && !g.nodes[0].in_loop && !g.nodes[2].in_loop);
    assert_eq!(g.max_calls, None);
}

#[test]
fn map_over_literal_array_has_known_bound() {
    let g = graph("const ys = [1, 2, 3].map((x) => a({ x }));");
    assert_eq!(g.max_calls, Some(3));
    assert!(g.nodes[0].in_loop);
    assert_eq!(g.batches, vec![vec![0]]);
}

#[test]
fn for_of_literal_and_variable_of_known_length() {
    let g = graph("const ps = [1, 2, 3, 4];\nfor (const p of ps) { a({ p }); b({ p }); }");
    assert_eq!(g.max_calls, Some(8));
    assert!(g.nodes.iter().all(|n| n.in_loop));
    assert_eq!(g.critical_path, 1);
}

#[test]
fn counted_for_loop_is_known_and_while_is_not() {
    assert_eq!(graph("for (let i = 0; i < 5; i++) { a({ i }); }").max_calls, Some(5));
    assert_eq!(graph("for (let i = 1; i <= 3; i++) { a({ i }); }").max_calls, Some(3));
    assert_eq!(graph("let i = 0;\nwhile (i < 3) { a({ i }); i++; }").max_calls, None);
    assert_eq!(graph("const xs = a({});\nfor (const x of xs.r) { b({ x }); }").max_calls, None);
}

#[test]
fn nested_loops_multiply() {
    let g = graph("for (const i of [1, 2]) { for (const j of [1, 2, 3]) { a({ i, j }); } }");
    assert_eq!(g.max_calls, Some(6));
}

#[test]
fn control_dependence_through_if_test() {
    let src = "const x = a({});\nif (x.r > 3) {\n  b({});\n} else {\n  c({});\n}\nd({});";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![0], vec![0], vec![]]);
    assert!(g.nodes[1].conditional && g.nodes[2].conditional);
    assert!(!g.nodes[0].conditional && !g.nodes[3].conditional);
    assert_eq!(g.batches, vec![vec![0, 3], vec![1, 2]]);
    assert_eq!(g.max_calls, Some(4));
}

#[test]
fn if_on_literal_is_conditional_without_dependence() {
    let g = graph("const f = true;\nif (f) { a({}); }");
    assert_eq!(deps(&g), vec![Vec::<u32>::new()]);
    assert!(g.nodes[0].conditional);
}

#[test]
fn conditional_expression_and_short_circuit() {
    let g = graph("const x = a({});\nconst y = x.r ? b({}) : c({});\nconst z = x.r && d({});");
    assert_eq!(deps(&g), vec![vec![], vec![0], vec![0], vec![0]]);
    assert!(g.nodes[1..].iter().all(|n| n.conditional));
}

#[test]
fn two_independent_writes_keep_program_order() {
    let src = "scrivi({ f: \"a\" });\nscrivi({ f: \"b\" });\nconst x = a({});";
    let g = graph(src);
    assert_eq!(deps(&g), vec![Vec::<u32>::new(); 3]);
    assert_eq!(g.batches, vec![vec![0, 2], vec![1]]);
    assert_eq!(g.critical_path, 2);
    assert_eq!(g.nodes[0].effect, Effect::Write);
}

#[test]
fn writes_in_promise_all_stay_ordered_while_reads_and_proposals_do_not() {
    let g = graph("await Promise.all([scrivi({ n: 1 }), scrivi({ n: 2 }), proponi({}), a({})]);");
    assert_eq!(g.batches, vec![vec![0, 2, 3], vec![1]]);
    assert_eq!(g.nodes[2].effect, Effect::Propose);
}

#[test]
fn unknown_tool_is_treated_as_write() {
    let g = graph("misterioso({});\nmisterioso({ x: 2 });");
    assert_eq!(g.nodes[0].effect, Effect::Write);
    assert_eq!(g.batches, vec![vec![0], vec![1]]);
}

#[test]
fn local_function_is_inlined_with_argument_dependencies() {
    let src = "const x = a({});\nfunction usa(v) { return b({ v }); }\nconst y = usa(x.r);\nc({ y });";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![0], vec![1]]);
}

#[test]
fn push_mutation_propagates_dependency() {
    let src = "const acc = [];\nconst x = a({});\nacc.push(x.r);\nb({ acc });";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![0]]);
}

#[test]
fn try_catch_handler_depends_on_the_body_and_is_conditional() {
    let src = "try { a({}); } catch (e) { b({ e }); }";
    let g = graph(src);
    assert_eq!(deps(&g), vec![vec![], vec![0]]);
    assert!(!g.nodes[0].conditional && g.nodes[1].conditional);
}

#[test]
fn recursion_has_unknown_bound() {
    let g = graph("function f(n) { a({ n }); return f(n - 1); }\nf(3);");
    assert_eq!(g.max_calls, None);
}

#[test]
fn multiple_declarators_stay_visible() {
    let g = graph("const x = a({}), y = b({});\nc({ p: x.r, q: y.r });");
    assert_eq!(deps(&g), vec![vec![], vec![], vec![0, 1]]);
}

#[test]
fn empty_program() {
    let g = graph("const x = 1 + 2;");
    assert_eq!(g, FlowGraph { nodes: vec![], batches: vec![], max_calls: Some(0), critical_path: 0 });
}

#[test]
fn corpus_program_shape() {
    let src = "const p = a({ f: 1 });\nconsole.log(p.r);\nconst s = b({ f: 2 });\nconsole.log(s.r);\nconst r = c({ e: 3 });\nconst g = d({ spec: \"f\" });";
    let g = graph(src);
    assert_eq!(g.batches, vec![vec![0, 1, 2, 3]]);
    assert_eq!(g.critical_path, 1);
}
