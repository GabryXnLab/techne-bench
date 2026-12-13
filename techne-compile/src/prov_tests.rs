#![allow(clippy::approx_constant)]

use serde_json::{Value, json};
use techne_core::{collect_numbers, find_unverified};

use crate::compile_ts;
use crate::prov::{Origin, outputs, unverified_exact};

fn origins(src: &str) -> Vec<Vec<Origin>> {
    outputs(&compile_ts(src).unwrap_or_else(|e| panic!("{e:?}"))).into_iter().map(|o| o.origins).collect()
}

fn tool(call: u32, path: &[&str]) -> Origin {
    Origin::Tool { call, path: path.iter().map(|s| s.to_string()).collect() }
}

fn computed(from: &[u32]) -> Origin {
    Origin::Computed { from: from.to_vec() }
}

#[test]
fn passthrough_forms_are_tool() {
    let src = "const r = integra({ f: \"x\" });\nconsole.log(r.risultato);\nconsole.log(JSON.stringify(r.risultato));\nconsole.log(`I = ${r.risultato}`);\nconsole.log(\"I=\" + r.risultato);\nconsole.log(String(r.dati.n), r.dati.n.toFixed(3));";
    let o = origins(src);
    assert_eq!(o[..4], vec![vec![tool(0, &["risultato"])]; 4][..]);
    assert_eq!(o[4], vec![tool(0, &["dati", "n"])]);
    assert_eq!(o[5], vec![tool(0, &["dati", "n"])]);
}

#[test]
fn arithmetic_is_computed_even_on_literals() {
    let src = "const r = f({});\nconst g = h({});\nconsole.log(r.v * 2, r.v + g.v, 3 * 4, 7, \"x\");";
    assert_eq!(origins(src), vec![vec![computed(&[0])], vec![computed(&[0, 1])], vec![computed(&[])], vec![Origin::Literal], vec![Origin::Literal]]);
}

#[test]
fn destructuring_loop_variable_and_mutation_paths() {
    let src = "const { risultato, dati: { n } } = a({});\nconsole.log(risultato, n);\nconst xs = b({});\nfor (const x of xs.punti) { console.log(x.y); }\nconst acc = [];\nacc.push(xs.k);\nconsole.log(acc);";
    let o = origins(src);
    assert_eq!(o[0], vec![tool(0, &["risultato"])]);
    assert_eq!(o[1], vec![tool(0, &["dati", "n"])]);
    assert_eq!(o[2], vec![tool(1, &["punti", "*", "y"])]);
    assert!(o[3].contains(&tool(1, &["k"])));
}

#[test]
fn map_lambda_and_local_function_and_top_level_return() {
    let src = "const rs = [1, 2].map((n) => c({ n }));\nconsole.log(rs.map((r) => r.v).join(\",\"));\nconst media = (p, q) => (p + q) / 2;\nconst a = d({});\nconsole.log(media(a.x, 1));\nreturn a.x;";
    let o = origins(src);
    assert_eq!(o[0], vec![tool(0, &["*", "v"])]);
    assert_eq!(o[1], vec![computed(&[1])]);
    assert_eq!(o[2], vec![tool(1, &["x"])]);
}

#[test]
fn output_line_is_the_statement_line() {
    let p = compile_ts("const r = f({});\n\nconsole.log(r.v);").unwrap();
    assert_eq!(outputs(&p)[0].line, 3);
}

fn res(items: Vec<(u32, Value)>) -> Vec<(u32, Value)> {
    items
}

fn texts(v: &[techne_core::Unverified]) -> Vec<&str> {
    v.iter().map(|u| u.text.as_str()).collect()
}

/// Dove l'euristica sbaglia: lo script raddoppia `a.valore` (12.5 -> 25) e un altro esito, mai
/// stampato, vale per caso 25. Per l'euristica 25 è «verificato»; il suo vero titolo è `Computed`.
#[test]
fn heuristic_misses_computed_value_that_coincides_with_another_result() {
    let src = "const a = misura({});\nconst b = soglia({});\nconsole.log(\"doppio\", a.valore * 2);";
    let program = compile_ts(src).unwrap();
    let results = res(vec![(0, json!({"valore": 12.5})), (1, json!({"valore": 25}))]);
    let output = "doppio 25";
    let mut prov = Vec::new();
    results.iter().for_each(|(_, v)| collect_numbers(v, &mut prov));
    assert!(find_unverified(output, src, &prov).is_empty(), "l'euristica lo dà verificato");
    assert_eq!(texts(&unverified_exact(&program, output, &results)), vec!["25"]);
}

#[test]
fn heuristic_misses_computed_value_that_coincides_with_a_literal() {
    let src = "const a = misura({});\nconst soglia = 30.5;\nconsole.log(\"somma\", a.valore + 15.25);\nif (a.valore > soglia) { }";
    let program = compile_ts(src).unwrap();
    let results = res(vec![(0, json!({"valore": 15.25}))]);
    assert!(find_unverified("somma 30.5", src, &[15.25]).is_empty());
    assert_eq!(texts(&unverified_exact(&program, "somma 30.5", &results)), vec!["30.5"]);
}

/// Il caso opposto: il numero è un esito passato tal quale, ma chi chiama all'euristica ha appiattito i
/// soli numeri JSON e non quelli scritti nel brief («∫ = 0.6932»): l'euristica lo dà non verificato.
#[test]
fn heuristic_flags_a_tool_value_that_exact_provenance_clears() {
    let src = "const r = integra({ f: \"1/x\" });\nconsole.log(r.risultato);";
    let program = compile_ts(src).unwrap();
    let results = res(vec![(0, json!({"risultato": "∫ = 0.6932 (ln 2)"}))]);
    let output = "∫ = 0.6932 (ln 2)";
    assert_eq!(texts(&find_unverified(output, src, &[])), vec!["0.6932"]);
    assert!(unverified_exact(&program, output, &results).is_empty());
}

#[test]
fn path_narrows_the_pool() {
    // Stampo solo `x`; `y` vale per caso come il doppio calcolato: il percorso lo esclude.
    let src = "const r = f({});\nconsole.log(r.x, r.x * 2);";
    let program = compile_ts(src).unwrap();
    let results = res(vec![(0, json!({"x": 12.5, "y": 25}))]);
    assert_eq!(texts(&unverified_exact(&program, "12.5 25", &results)), vec!["25"]);
}

struct Case {
    name: &'static str,
    src: &'static str,
    results: Vec<(u32, Value)>,
    output: &'static str,
    unverified: Vec<&'static str>,
}

/// Programmi presi o adattati da `libs/techne-compile/corpus/typescript/` (nome nel campo `name`), con
/// l'output simulato e i numeri non verificati stabiliti a mano.
fn labeled() -> Vec<Case> {
    vec![
        Case {
            name: "mp-08 serie-somma",
            src: "const s = somma({ op: \"somma\", termine: \"1/k^2\", da: \"1\", a: \"10\" });\nconsole.log(\"PARZIALE:\", s.risultato);\nconst t = somma({ op: \"somma\", termine: \"1/k^2\", da: \"1\", a: \"inf\" });\nconsole.log(\"TOTALE:\", t.risultato);\nconsole.log(\"RESTO:\", t.risultato - s.risultato);",
            results: vec![(0, json!({"risultato": 1.5497677312})), (1, json!({"risultato": 1.6449340668}))],
            output: "PARZIALE: 1.5497677312\nTOTALE: 1.6449340668\nRESTO: 0.0951663356",
            unverified: vec!["0.0951663356"],
        },
        Case {
            name: "mp-09 taylor-integra",
            src: "const t = taylor({ f: \"e^x\", in: \"0\", ordine: 2 });\nconsole.log(JSON.stringify(t.risultato));\nconst i1 = integra({ f: \"1 + x + x^2/2\", da: \"0\", a: \"1\" });\nconsole.log(JSON.stringify(i1.risultato));\nconst i2 = integra({ f: \"e^x\", da: \"0\", a: \"1\" });\nconsole.log(JSON.stringify(i2.risultato));",
            results: vec![(0, json!({"risultato": "1 + x + x^2/2"})), (1, json!({"risultato": 1.6666666667})), (2, json!({"risultato": 1.7182818285}))],
            output: "\"1 + x + x^2/2\"\n1.6666666667\n1.7182818285",
            unverified: vec![],
        },
        Case {
            name: "mp-09 taylor-integra errore",
            src: "const i1 = integra({ f: \"1 + x + x^2/2\", da: \"0\", a: \"1\" });\nconst i2 = integra({ f: \"e^x\", da: \"0\", a: \"1\" });\nconsole.log(`ERRORE ${i1.risultato - i2.risultato}`);\nconsole.log(i1.risultato);",
            results: vec![(0, json!({"risultato": 1.6666666667})), (1, json!({"risultato": 1.7182818285}))],
            output: "ERRORE -0.0516151618\n1.6666666667",
            unverified: vec!["-0.0516151618"],
        },
        Case {
            name: "mp-23 unita-simula",
            src: "const u = unita({op:\"converti\", espressione:\"72 km/h\", a:\"m/s\"});\nconsole.log(u.risultato, JSON.stringify(u.dati));\nconst s = simula({modello:\"cinematica\", params:{v0:20, a:-4}});\nconsole.log(s.risultato, JSON.stringify(s.dati).slice(0,800));\nconsole.log(\"x finale\", s.dati.x[5] * 2);",
            results: vec![(0, json!({"risultato": "20 m/s", "dati": {"v": 20}})), (1, json!({"risultato": "t_stop = 5 s", "dati": {"x": [0, 18, 32, 42, 48, 50]}}))],
            output: "20 m/s {\"v\":20}\nt_stop = 5 s {\"x\":[0,18,32,42,48,50]}\nx finale 100",
            unverified: vec!["100"],
        },
        Case {
            name: "mp-18 vettori-angolo",
            src: "const a=\"(1,2,3)\", b=\"(0,1,1)\";\nconst ps=vettori({op:\"prodotto_scalare\",a,b});\nconst na=vettori({op:\"norma\",a}), nb=vettori({op:\"norma\",b});\nconsole.log(ps.risultato, na.risultato, nb.risultato);\nconst cos = ps.risultato / (na.risultato * nb.risultato);\nconsole.log(\"cos\", cos);",
            results: vec![(0, json!({"risultato": 5})), (1, json!({"risultato": 3.7416573868})), (2, json!({"risultato": 1.4142135624}))],
            output: "5 3.7416573868 1.4142135624\ncos 0.9449111825",
            unverified: vec!["0.9449111825"],
        },
        Case {
            name: "mp-26 incertezza",
            src: "const a = incertezza({ op: \"propaga\", formula: \"R_1*R_2/(R_1+R_2)\", variabili: \"R_1=1000±50, R_2=2000±100\" });\nconsole.log(JSON.stringify(a, null, 1));\nconsole.log(`${a.risultato} ± ${a.incertezza}`);\nconsole.log((a.incertezza / a.risultato * 100).toFixed(2));",
            results: vec![(0, json!({"risultato": 666.67, "incertezza": 29.8}))],
            output: "{\n \"risultato\": 666.67,\n \"incertezza\": 29.8\n}\n666.67 ± 29.8\n4.47",
            unverified: vec!["4.47"],
        },
        Case {
            name: "mp-16 matrice-sistema",
            src: "const d = matrice({ A: \"[[2,1],[1,1]]\", op: \"det\" });\nconsole.log(JSON.stringify(d.risultato));\nconst s = sistema_lineare({ equazioni: \"2*x + y = 3; x + y = 2\", incognite: \"x, y\" });\nconsole.log(JSON.stringify(s.risultato));\nconsole.log(\"passi\", 2 + 1);",
            results: vec![(0, json!({"risultato": "1"})), (1, json!({"risultato": "x = 1, y = 1"}))],
            output: "\"1\"\n\"x = 1, y = 1\"\npassi 3",
            unverified: vec![],
        },
        Case {
            name: "mp-13 valuta in ciclo",
            src: "const xs = [0.5, 1.5, 2.5];\nlet totale = 0;\nfor (const x of xs) {\n  const v = valuta({ f: \"x^3\", x });\n  console.log(x, v.risultato);\n  totale += v.risultato;\n}\nconsole.log(\"totale\", totale);",
            results: vec![(0, json!({"risultato": 0.125})), (0, json!({"risultato": 3.375})), (0, json!({"risultato": 15.625}))],
            output: "0.5 0.125\n1.5 3.375\n2.5 15.625\ntotale 19.125",
            unverified: vec!["19.125"],
        },
        Case {
            name: "mp-14 integra destructuring",
            src: "const { risultato: r, dati } = integra({ f: \"sin(x)\", da: \"0\", a: \"3.14159\" });\nconsole.log(r);\nconsole.log(\"errore stimato\", dati.err * 1000);",
            results: vec![(0, json!({"risultato": 1.9999999, "dati": {"err": 0.00033}}))],
            output: "1.9999999\nerrore stimato 0.33",
            unverified: vec!["0.33"],
        },
        Case {
            name: "funzione locale media",
            src: "const media = (p, q) => (p + q) / 2;\nconst x = misura({ k: 1 });\nconst y = misura({ k: 2 });\nconsole.log(\"x\", x.v, \"y\", y.v);\nconsole.log(\"media\", media(x.v, y.v));",
            results: vec![(0, json!({"v": 3.3})), (1, json!({"v": 5.8}))],
            output: "x 3.3 y 5.8\nmedia 4.55",
            unverified: vec!["4.55"],
        },
        Case {
            name: "Promise.all e reduce",
            src: "const rs = await Promise.all([1, 2, 3].map((n) => calcola({ n })));\nconsole.log(rs.map((r) => r.v).join(\", \"));\nconst somma = rs.reduce((s, r) => s + r.v, 0);\nconsole.log(\"somma\", somma);",
            results: vec![(0, json!({"v": 1.1111})), (0, json!({"v": 2.2222})), (0, json!({"v": 3.3333}))],
            output: "1.1111, 2.2222, 3.3333\nsomma 6.6666",
            unverified: vec!["6.6666"],
        },
        Case {
            name: "mp-31 risonanza dati letterali",
            src: "const L = 0.01, C = 1e-6;\nconst z = complessi({ op: \"modulo\", z: \"3+4i\" });\nconsole.log(\"L =\", L, \"C =\", C);\nconsole.log(\"|z| =\", z.risultato);\nconsole.log(\"f0 =\", 1 / (2 * Math.PI * Math.sqrt(L * C)));",
            results: vec![(0, json!({"risultato": 5}))],
            output: "L = 0.01 C = 0.000001\n|z| = 5\nf0 = 1591.5494309",
            unverified: vec!["1591.5494309"],
        },
        Case {
            name: "raddoppio che coincide con un altro esito",
            src: "const a = misura({});\nconst b = soglia({});\nconsole.log(\"doppio\", a.valore * 2);",
            results: vec![(0, json!({"valore": 12.5})), (1, json!({"valore": 25}))],
            output: "doppio 25",
            unverified: vec!["25"],
        },
        Case {
            name: "stringa con numeri letterali e stato",
            src: "const r = risolvi({ equazione: \"x^2-2=0\", var: \"x\" });\nconsole.log(\"Tolleranza richiesta 1e-6, passi massimi 1000\");\nconsole.log(\"radici:\", JSON.stringify(r.risultato));\nreturn r.risultato;",
            results: vec![(0, json!({"risultato": [-1.4142135624, 1.4142135624]}))],
            output: "Tolleranza richiesta 1e-6, passi massimi 1000\nradici: [-1.4142135624,1.4142135624]\n[-1.4142135624,1.4142135624]",
            unverified: vec![],
        },
    ]
}

#[test]
fn labeled_set_precision_and_recall_are_one() {
    let cases = labeled();
    assert!(cases.len() >= 10);
    let (mut tp, mut fp, mut fn_) = (0usize, 0usize, 0usize);
    let (mut htp, mut hfp, mut hfn) = (0usize, 0usize, 0usize);
    for c in &cases {
        let program = compile_ts(c.src).unwrap_or_else(|e| panic!("{}: {e:?}", c.name));
        let got = unverified_exact(&program, c.output, &c.results);
        let got: Vec<&str> = texts(&got);
        let mut prov = Vec::new();
        c.results.iter().for_each(|(_, v)| collect_numbers(v, &mut prov));
        let heur = find_unverified(c.output, c.src, &prov);
        let heur: Vec<&str> = texts(&heur);
        for (g, tpc, fpc, fnc) in [(&got, &mut tp, &mut fp, &mut fn_), (&heur, &mut htp, &mut hfp, &mut hfn)] {
            *tpc += g.iter().filter(|t| c.unverified.contains(t)).count();
            *fpc += g.iter().filter(|t| !c.unverified.contains(t)).count();
            *fnc += c.unverified.iter().filter(|t| !g.contains(t)).count();
        }
        assert_eq!(got, c.unverified, "{}", c.name);
    }
    let pr = |tp: usize, fp: usize, fn_: usize| (tp as f64 / (tp + fp).max(1) as f64, tp as f64 / (tp + fn_).max(1) as f64);
    let (p, r) = pr(tp, fp, fn_);
    let (hp, hr) = pr(htp, hfp, hfn);
    eprintln!("provenienza esatta: precisione {p:.3} richiamo {r:.3} ({} programmi); euristica: precisione {hp:.3} richiamo {hr:.3}", cases.len());
    assert_eq!((p, r), (1.0, 1.0));
}
