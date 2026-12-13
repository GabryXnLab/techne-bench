//! Stato fra programmi della stessa sessione (K2.7, stile REPL/CodeAct): le variabili di primo livello
//! di un programma tornano dichiarate in testa al successivo. Generico: nessuna conoscenza del catalogo.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::Value;
use techne_core::{Executor, Gate, Limits, RunOutcome, STATE_FN};

use crate::ir::{Pattern, StmtKind};
use crate::{CheckedExecutor, ErrorKind, Program, compile_ts, emit_js};

/// Tetto di JSON per variabile: oltre, la variabile non si conserva.
pub const MAX_VAR_JSON: usize = 256 * 1024;

/// Le variabili conservate di una sessione, per nome, come JSON.
#[derive(Debug, Default)]
pub struct ReplState(Mutex<BTreeMap<String, Value>>);

impl ReplState {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Value>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn names(&self) -> Vec<String> {
        self.lock().keys().cloned().collect()
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        self.lock().get(name).cloned()
    }
}

fn pattern_names(p: &Pattern, out: &mut BTreeSet<String>) {
    match p {
        Pattern::Ident(n) => {
            out.insert(n.clone());
        }
        Pattern::Object { props, rest } => {
            props.iter().for_each(|pp| pattern_names(&pp.value, out));
            out.extend(rest.iter().cloned());
        }
        Pattern::Array { items, rest } => {
            items.iter().flatten().for_each(|i| pattern_names(i, out));
            if let Some(r) = rest {
                pattern_names(r, out);
            }
        }
        Pattern::Default { pat, .. } => pattern_names(pat, out),
    }
}

/// Nomi dichiarati con `let`/`const`/`var` direttamente nel corpo; le funzioni dichiarate non contano.
fn top_level_names(ir: &Program) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for s in &ir.body {
        if let StmtKind::Let { pat, .. } = &s.kind {
            pattern_names(pat, &mut out);
        }
    }
    out
}

/// `let a = <json>, b = <json>; ` sulla stessa riga del programma: i numeri di riga non cambiano.
fn prelude(vars: &BTreeMap<String, Value>, names: &BTreeSet<String>) -> String {
    let decls: Vec<String> = names.iter().filter_map(|n| vars.get(n).map(|v| format!("{n} = {v}"))).collect();
    if decls.is_empty() { String::new() } else { format!("let {}; ", decls.join(", ")) }
}

/// `var` e non `let`: l'ultima espressione del programma resta il valore dello script. Ogni variabile ha
/// il suo `try`, così una funzione o un valore ciclico perde solo se stessa.
fn tail(names: &BTreeSet<String>) -> String {
    let body: String = names.iter().map(|n| format!("try {{ o[\"{n}\"] = JSON.parse(JSON.stringify({n})); }} catch (e) {{}} ")).collect();
    format!("\nvar __techne_t = (function() {{ var o = {{}}; {body}try {{ return {STATE_FN}(o); }} catch (e) {{ return null; }} }})();")
}

impl<E: Executor> CheckedExecutor<E> {
    /// Come `execute`, ma le variabili di primo livello di `state` sono già dichiarate e quelle di questo
    /// programma, se non fallisce, sostituiscono lo stato. Un `return` di primo livello salta la coda:
    /// lo stato resta quello di prima.
    pub fn execute_with_state(&self, program: &str, gate: &Arc<Gate>, limits: &Limits, state: &ReplState) -> RunOutcome {
        let old = state.lock().clone();
        // Un programma che usa una variabile conservata senza dichiararla non compila da solo: si ricompila
        // con quei nomi dichiarati in testa.
        let unbound: BTreeSet<String> = match compile_ts(program) {
            Ok(_) => BTreeSet::new(),
            Err(errors) => errors
                .iter()
                .filter(|e| e.kind == ErrorKind::Unbound)
                .filter_map(|e| e.message.split('«').nth(1)?.split('»').next())
                .filter(|n| old.contains_key(*n))
                .map(str::to_string)
                .collect(),
        };
        let (mut ir, fixes) = match self.analyse(&format!("{}{program}", prelude(&old, &unbound))) {
            Ok(x) => x,
            Err(o) => return *o,
        };
        ir.body.retain(|s| !matches!(&s.kind, StmtKind::Let { pat: Pattern::Ident(n), .. } if unbound.contains(n)));
        let declared = top_level_names(&ir);
        let carried: BTreeSet<String> = old.keys().filter(|n| !declared.contains(*n)).cloned().collect();
        let all: BTreeSet<String> = carried.union(&declared).filter(|n| *n != "__techne_t").cloned().collect();
        let base = if fixes.is_empty() { program.to_string() } else { emit_js(&ir) };
        let source = format!("{}{base}{}", prelude(&old, &carried), tail(&all));
        gate.enable_state();
        let mut out = self.inner().execute(&source, gate, limits);
        out.fixes = fixes.iter().map(crate::fix_text).collect();
        if out.error.is_none()
            && let Some(Value::Object(snap)) = gate.take_state()
        {
            let mut vars = state.lock();
            for n in &all {
                vars.remove(n);
            }
            for (n, v) in snap {
                if all.contains(&n) && v.to_string().len() <= MAX_VAR_JSON {
                    vars.insert(n, v);
                }
            }
        }
        let kept = state.names();
        if !kept.is_empty() {
            if !out.stdout.is_empty() && !out.stdout.ends_with('\n') {
                out.stdout.push('\n');
            }
            out.stdout.push_str(&format!("[variabili conservate per il prossimo programma: {}]\n", kept.join(", ")));
        }
        out
    }
}
