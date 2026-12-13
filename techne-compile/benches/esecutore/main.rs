//! K2.5: latenza per programma di (a) QuickJS sul programma o sul JS emesso dall'IR e (b) un
//! esecutore diretto dell'IR (prototipo in `ir_exec.rs`), con host finto a esiti fissi.

mod ir_exec;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde_json::{Value, json};
use techne_compile::{Program, compile_ts, emit_js};
use techne_core::testkit::stop_after;
use techne_core::{BackendReply, Effect, Gate, Limits, Policy, ToolBackend, Vfs, run_program};
use techne_rt_ts::TypeScriptRuntime;

fn main() {
    divan::main();
}

const CORPUS: &[&str] = &[
    "mp-01-integra-verifica-grafico-r1-1",
    "mp-02-deriva-risolvi-studia-r1-1",
    "mp-03-limite-taylor-r1-1",
    "mp-04-risolvi-deriva-grafico-r2-3",
    "mp-05-disequazione-risolvi-grafico-r1-2",
    "mp-06-sistema-algebra-r1-1",
    "mp-08-serie-somma-r2-1",
    "mp-09-taylor-integra-numero-r1-1",
    "mp-11-complessi-algebra-r1-1",
    "mp-13-derivata2-risolvi-studia-r1-1",
    "mp-17-autovalori-risolvi-r2-2",
    "mp-20-rref-nucleo-r1-1",
    "mp-26-incertezza-regime-r1-2",
    "mp-29-simula-scansione-r2-1",
    "mp-30-edo-sistema-lineare-r1-1",
    "mp-33-curva-complessi-r1-1",
    // sintetici fuori corpus: calcolo dello script, dove un interprete dell'IR potrebbe perdere
    "sintetico-ciclo-1000",
    "sintetico-ciclo-100000",
];

const CICLO: &str = "let s = 0; for (let i = 0; i < N; i++) { if (i % 3 === 0) { s += i * 2; } else { s -= 1; } }\nconsole.log(s);";

fn source(name: &str) -> String {
    if let Some(n) = name.strip_prefix("sintetico-ciclo-") {
        return CICLO.replace('N', n);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/typescript");
    std::fs::read_to_string(dir.join(format!("{name}.ts"))).expect("programma del corpus")
}

const REPLY_BRIEF: &str = "risultato fisso 0.3333";

fn reply_data() -> Value {
    json!({"serie": [1, 2, 3, 4, 5, 6, 7, 8], "valore": 0.3333})
}

struct Fixed;

impl ToolBackend for Fixed {
    fn call(&mut self, _: &str, _: &Value) -> BackendReply {
        BackendReply::ok(REPLY_BRIEF, reply_data())
    }
}

impl ir_exec::Host for Fixed {
    fn call(&mut self, _: &str, _: &Value) -> Value {
        json!({"risultato": REPLY_BRIEF, "dati": reply_data()})
    }
}

struct Case {
    src: String,
    ir: Program,
    js: String,
    tools: Vec<String>,
}

fn cases() -> &'static Vec<(String, Case)> {
    static C: OnceLock<Vec<(String, Case)>> = OnceLock::new();
    C.get_or_init(|| {
        CORPUS
            .iter()
            .map(|n| {
                let src = source(n);
                let ir = compile_ts(&src).expect("compila");
                let js = emit_js(&ir);
                let tools: BTreeSet<String> = ir.tool_calls().into_iter().map(|(t, _)| t).collect();
                let case = Case { src, ir, js, tools: tools.into_iter().collect() };
                let (a, b) = (quickjs(&case, &case.js), direct(&case));
                assert_eq!(a, b, "{n}: QuickJS e IR diretto devono stampare lo stesso");
                (n.to_string(), case)
            })
            .collect()
    })
}

fn quickjs(c: &Case, program: &str) -> String {
    let limits = Limits::default();
    let policy = Policy::new(c.tools.iter().map(|t| (t.clone(), Effect::Read)));
    let gate = Gate::new(Box::new(Fixed), policy, Vfs::default(), limits, stop_after(u32::MAX));
    let out = run_program(&TypeScriptRuntime, program, &gate, &limits);
    assert!(out.error.is_none(), "{:?}", out.error);
    out.stdout
}

fn direct(c: &Case) -> String {
    let mut host = Fixed;
    let mut it = ir_exec::Interp::new(&mut host);
    it.run(&c.ir).expect("IR diretto");
    it.out
}

fn case(n: &str) -> &'static Case {
    &cases().iter().find(|(k, _)| k == n).expect("caso").1
}

#[divan::bench(args = CORPUS)]
fn a0_compila_ts(b: divan::Bencher, n: &str) {
    let c = case(n);
    b.bench(|| compile_ts(divan::black_box(&c.src)).unwrap());
}

#[divan::bench(args = CORPUS)]
fn a1_emit_js(b: divan::Bencher, n: &str) {
    let c = case(n);
    b.bench(|| emit_js(divan::black_box(&c.ir)));
}

#[divan::bench(args = CORPUS)]
fn a2_quickjs_emit_js(b: divan::Bencher, n: &str) {
    let c = case(n);
    b.bench(|| quickjs(c, divan::black_box(&c.js)));
}

#[divan::bench(args = CORPUS)]
fn b_ir_diretto(b: divan::Bencher, n: &str) {
    let c = case(n);
    b.bench(|| direct(divan::black_box(c)));
}

#[divan::bench]
fn z_quickjs_programma_vuoto(b: divan::Bencher) {
    let c = Case { src: String::new(), ir: compile_ts("").unwrap(), js: String::new(), tools: vec![] };
    b.bench(|| quickjs(&c, ""));
}
