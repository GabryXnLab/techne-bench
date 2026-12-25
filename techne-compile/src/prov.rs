//! Provenienza statica (K2.4, D14): da dove viene ogni valore che il programma stampa o restituisce.
//! Un esito passato tal quale (anche attraverso `JSON.stringify`, un template, un campo) è `Tool`;
//! un'aritmetica sugli esiti o sui letterali è `Computed`, cioè lo script l'ha calcolata e non è
//! verificata dal motore. Sostituisce l'euristica testuale di `find_unverified` dove l'IR c'è.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;
use techne_core::{Unverified, collect_numbers, find_unverified};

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
    /// Come bit (`f64::to_bits`), senza doppioni.
    pub(crate) lits: BTreeSet<u64>,
}

pub fn outputs(program: &Program) -> Vec<Output> {
    analyze(program).into_iter().map(|p| p.output).collect()
}

/// Numeri di `output` che lo script ha calcolato: non vengono dagli esiti che raggiungono lo
/// stampato né dai letterali che vi arrivano. Gli interi piccoli restano esenti e l'elenco ha il tetto di
/// [`find_unverified`]. Gli esiti di chiamate che non arrivano all'output non danno copertura: un
/// valore calcolato che coincide per caso con essi è comunque non verificato.
pub fn unverified_exact(program: &Program, output: &str, tool_results: &[(u32, Value)]) -> Vec<Unverified> {
    let mut results: HashMap<u32, Vec<&Value>> = HashMap::new();
    for (id, v) in tool_results {
        results.entry(*id).or_default().push(v);
    }
    let printed = analyze(program);
    let mut pool = Vec::new();
    // Lo stesso percorso stampato cento volte, o percorsi diversi che arrivano allo stesso sotto-valore,
    // si contano una volta: il lavoro cresce con gli esiti e con l'output, non con il loro prodotto.
    let (mut paths, mut nodes) = (HashSet::new(), HashSet::new());
    for p in &printed {
        pool.extend(p.lits.iter().map(|b| f64::from_bits(*b)));
        for o in &p.output.origins {
            let Origin::Tool { call, path } = o else { continue };
            if !paths.insert((*call, path)) {
                continue;
            }
            for v in results.get(call).into_iter().flatten().copied() {
                for r in resolve(v, path) {
                    if nodes.insert(std::ptr::from_ref(r)) {
                        collect_numbers(r, &mut pool);
                    }
                }
            }
        }
    }
    // Senza programma: i letterali che contano sono solo quelli arrivati allo stampato, già in `pool`.
    find_unverified(output, "", &pool)
}

/// I sotto-valori di `v` lungo `path`; dove il percorso non esiste resta il valore raggiunto fin lì
/// (non so dove stia, quindi non lo escludo). A ogni passo un valore compare una volta: più `*` su
/// oggetti annidati altrimenti lo ripetono in modo combinatorio.
pub(crate) fn resolve<'v>(v: &'v Value, path: &[String]) -> Vec<&'v Value> {
    let (mut frontier, mut out) = (vec![v], Vec::new());
    for seg in path {
        let mut seen = HashSet::new();
        let mut next = Vec::new();
        for v in frontier {
            let found = step(v, seg);
            if found.is_empty() {
                out.push(v);
            }
            next.extend(found.into_iter().filter(|n| seen.insert(std::ptr::from_ref(*n))));
        }
        frontier = next;
    }
    out.extend(frontier);
    out
}

fn step<'v>(v: &'v Value, seg: &str) -> Vec<&'v Value> {
    // `*` su un oggetto: l'oggetto stesso (un elenco di esiti ha l'esito per elemento) o i suoi valori.
    match v {
        Value::Object(m) if seg == "*" => std::iter::once(v).chain(m.values()).collect(),
        _ if seg == "*" && !v.is_array() => vec![v],
        Value::Object(m) => m.get(seg).into_iter().collect(),
        Value::Array(a) if seg == "*" => a.iter().collect(),
        Value::Array(a) => seg.parse::<usize>().ok().and_then(|i| a.get(i)).into_iter().collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn analyze(program: &Program) -> Vec<Printed> {
    let mut cx = Cx::default();
    collect_funcs(&program.body, &mut cx.funcs);
    cx.scopes.push(HashMap::new());
    cx.block(&program.body);
    cx.printed
}
