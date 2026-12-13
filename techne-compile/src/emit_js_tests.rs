use serde_json::Value;

use crate::{compile_ts, emit_js::emit_js};

/// L'IR senza le righe: l'andata e ritorno le cambia, il resto no.
fn shape(src: &str) -> Value {
    let mut v = serde_json::to_value(compile_ts(src).unwrap_or_else(|e| panic!("{e:?}\n{src}"))).unwrap();
    strip_lines(&mut v);
    v
}

fn strip_lines(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("line");
            m.values_mut().for_each(strip_lines);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_lines),
        _ => {}
    }
}

fn roundtrip(src: &str) {
    let js = emit_js(&compile_ts(src).unwrap());
    assert_eq!(shape(src), shape(&js), "emesso:\n{js}");
}

#[test]
fn corpus_roundtrips() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/typescript");
    let mut n = 0;
    for f in std::fs::read_dir(&dir).unwrap() {
        let path = f.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        // I programmi che il compilatore rifiuta non hanno IR da riemettere.
        let Ok(p) = compile_ts(&src) else { continue };
        let js = emit_js(&p);
        let mut a = serde_json::to_value(&p).unwrap();
        strip_lines(&mut a);
        assert_eq!(a, shape(&js), "{}\nemesso:\n{js}", path.display());
        n += 1;
    }
    assert!(n > 50, "corpus troppo piccolo: {n}");
}

#[test]
fn constructs_roundtrip() {
    roundtrip(
        r#"
const a = 1, b = [2, 3];
let { x, y: z = 4, ...r } = { x: 1, "k-1": 2, [a]: 3, ...b };
const [p, , q = 1, ...rest] = b;
async function f(m, n = 2, ...o) { return await g({ m }); }
const h = (u) => u ?? -1;
const w = async function nome(v) { try { throw new Error(`e ${v} \` $ {}`); } catch { return; } finally { a; } };
for (let i = 0, j = 1; i < 3; i++) { if (i === 1) continue; else break; }
for (const k of b) { z += k ** 2; }
for (const k in r) { z ||= k; }
do { z--; } while (z > 0);
while (!z) { z = (1 + 2) * 3; }
switch (z) { case 1: z = 2; break; default: z = typeof z; }
const s = "a\nb\"".replace(/x+/g, "y")?.length;
const t = z ? (a) => 1 : null;
({ a: 1 });
b[0]?.[1]?.(2);
(1.5).toFixed(1);
"#,
    );
}

#[test]
fn tool_call_keeps_its_name_and_one_statement_per_line() {
    let js = emit_js(&compile_ts("const r = integra({ f: \"x\" });\nconsole.log(r.risultato);").unwrap());
    assert_eq!(js, "const r = integra({ f: \"x\" });\nconsole.log(r.risultato);\n");
}
