//! Provenienza statica (K2.4, D14): da dove viene ogni valore che il programma stampa o restituisce.
//! Un esito passato tal quale (anche attraverso `JSON.stringify`, un template, un campo) è `Tool`;
//! un'aritmetica sugli esiti o sui letterali è `Computed`, cioè lo script l'ha calcolata e non è
//! verificata dal motore. Sostituisce l'euristica testuale di `find_unverified` dove l'IR c'è.

use std::collections::HashMap;

use serde_json::Value;
use techne_core::{Unverified, SMALL_INT, collect_numbers, token_matches, tokens};

use crate::ir::Program;
use crate::prov_stmt::Cx;
use crate::scan::collect_funcs;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Un esito della chiamata `call`, o una sua parte (`path`: campi e indici; `*` = ogni elemento).
    Tool { call: u32, path: Vec<String> },
    Literal,
    /// Calcolato dallo script a partire dagli esiti delle chiamate `from` (anche nessuna).
    Computed { from: Vec<u32> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub line: u32,
    pub origins: Vec<Origin>,
}

/// Un argomento di `console.log` con i numeri letterali che contiene (il dato del problema).
pub(crate) struct Printed {
    pub(crate) output: Output,
    pub(crate) lits: Vec<f64>,
}

pub fn outputs(program: &Program) -> Vec<Output> {
    analyze(program).into_iter().map(|p| p.output).collect()
}

/// Numeri di `output` che lo script ha calcolato: non vengono dagli esiti che raggiungono lo
/// stampato né dai letterali che vi arrivano. Gli interi piccoli restano esenti come in
/// `find_unverified`. Gli esiti di chiamate che non arrivano all'output non danno copertura: un
/// valore calcolato che coincide per caso con essi è comunque non verificato.
pub fn unverified_exact(program: &Program, output: &str, tool_results: &[(u32, Value)]) -> Vec<Unverified> {
    let mut pool = Vec::new();
    for p in analyze(program) {
        pool.extend(&p.lits);
        for o in &p.output.origins {
            let Origin::Tool { call, path } = o else { continue };
            for (_, v) in tool_results.iter().filter(|(id, _)| id == call) {
                resolve(v, path).into_iter().for_each(|r| collect_numbers(r, &mut pool));
            }
        }
    }
    let mut out: Vec<Unverified> = Vec::new();
    for t in tokens(output) {
        let small = t.value.fract() == 0.0 && t.value.abs() <= SMALL_INT;
        let covered = pool.iter().any(|&k| token_matches(&t, &[k]));
        if small || covered || out.iter().any(|u| u.text == t.text) {
            continue;
        }
        out.push(Unverified { text: t.text.to_string(), value: t.value });
    }
    out
}

/// I sotto-valori di `v` lungo `path`; dove il percorso non esiste resta il valore raggiunto fin lì
/// (non so dove stia, quindi non lo escludo).
fn resolve<'v>(v: &'v Value, path: &[String]) -> Vec<&'v Value> {
    let Some((seg, rest)) = path.split_first() else { return vec![v] };
    // `*` su un oggetto: l'oggetto stesso (un elenco di esiti ha l'esito per elemento) o i suoi valori.
    let next: Vec<&Value> = match v {
        Value::Object(m) if seg == "*" => std::iter::once(v).chain(m.values()).collect(),
        _ if seg == "*" && !v.is_array() => vec![v],
        Value::Object(m) => m.get(seg).into_iter().collect(),
        Value::Array(a) if seg == "*" => a.iter().collect(),
        Value::Array(a) => seg.parse::<usize>().ok().and_then(|i| a.get(i)).into_iter().collect(),
        _ => Vec::new(),
    };
    if next.is_empty() {
        return vec![v];
    }
    next.into_iter().flat_map(|n| resolve(n, rest)).collect()
}

pub(crate) fn analyze(program: &Program) -> Vec<Printed> {
    let mut cx = Cx::default();
    collect_funcs(&program.body, &mut cx.funcs);
    cx.scopes.push(HashMap::new());
    cx.block(&program.body);
    cx.printed
}
