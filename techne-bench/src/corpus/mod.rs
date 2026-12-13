//! Le famiglie A-D e F-H, B-u, C-u generate in modo deterministico (stessi byte a ogni esecuzione). `compiti/<F>.json`
//! ha la precedenza quando esiste; B e D sono esportate lì, A e C restano generate perché enormi.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use techne_core::{Effect, EffectTrust, ToolSpec};

use crate::fake::{FakeCase, FakeRule};
use crate::task::{SolutionCall, Split, Task};

mod a;
mod b;
mod c;
mod d;
mod e;
mod f;
mod g;
mod h;
mod pool;
pub mod serie;
mod u;

pub const FAMILIES: [&str; 10] = ["A", "B", "C", "D", "E", "F", "G", "H", "B-u", "C-u"];

pub fn family(name: &str) -> Option<Vec<Task>> {
    match name {
        "A" => Some(a::tasks()),
        "B" => Some(b::tasks()),
        "C" => Some(c::tasks()),
        "D" => Some(d::tasks()),
        "E" => Some(e::tasks()),
        "F" => Some(f::tasks()),
        "G" => Some(g::tasks()),
        "H" => Some(h::tasks()),
        "B-u" => Some(u::b_tasks()),
        "C-u" => Some(u::c_tasks()),
        _ => None,
    }
}

/// Un compito su cinque è della prova nascosta.
fn split(idx: usize) -> Split {
    if idx % 5 == 4 { Split::Hidden } else { Split::Dev }
}

/// Parametri `(nome, tipo, descrizione)`; un nome con `?` davanti è facoltativo.
fn schema(params: &[(&str, &str, &str)]) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for (name, ty, desc) in params {
        let (name, opt) = name.strip_prefix('?').map_or((*name, false), |n| (n, true));
        let mut p = match *ty {
            "array" => json!({"type": "array", "items": {"type": "number"}}),
            "matrix" => json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}}}),
            _ => json!({"type": ty}),
        };
        p["description"] = json!(desc);
        props.insert(name.to_string(), p);
        if !opt {
            required.push(json!(name));
        }
    }
    json!({"type": "object", "properties": props, "required": required})
}

fn tool(name: &str, module: &str, desc: &str, params: &[(&str, &str, &str)]) -> ToolSpec {
    ToolSpec::read(name, module, desc, schema(params))
}

fn write_tool(name: &str, module: &str, desc: &str, params: &[(&str, &str, &str)]) -> ToolSpec {
    tool(name, module, desc, params).with_effect(Effect::Write, EffectTrust::Verified)
}

/// Esito scelto dagli argomenti; qualunque altro argomento dà un errore che non porta a nessun numero giusto.
fn lookup(cases: Vec<(Value, Value)>) -> FakeRule {
    FakeRule {
        reply: json!({"errore": "argomenti non riconosciuti"}),
        cases: cases.into_iter().map(|(when, reply)| FakeCase { when, reply }).collect(),
        ..Default::default()
    }
}

fn backend(rules: Vec<(&str, FakeRule)>) -> BTreeMap<String, FakeRule> {
    rules.into_iter().map(|(n, r)| (n.to_string(), r)).collect()
}

fn calls(v: &[(&str, Value)]) -> Vec<SolutionCall> {
    v.iter().map(|(t, a)| SolutionCall { tool: (*t).to_string(), args: a.clone() }).collect()
}

/// Arrotonda a 4 decimali per il testo delle risposte.
fn r4(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

/// Generatore pseudocasuale deterministico (LCG di Knuth/PCG).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

#[cfg(test)]
mod tests;
