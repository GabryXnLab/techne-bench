//! Engine Rhai della sandbox: solo il pacchetto standard, niente moduli né `eval`, tutti i limiti
//! impostati (Rhai è illimitato di default) e lo stop interrogato ogni [`STOP_EVERY`] operazioni.

use std::sync::atomic::{AtomicU64, Ordering};

use rhai::module_resolvers::DummyModuleResolver;
use rhai::packages::{Package, StandardPackage};
use rhai::{Dynamic, Engine};
use techne_core::StopFn;

/// Ogni quante operazioni si interroga lo stop.
const STOP_EVERY: u64 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineLimits {
    pub max_operations: u64,
    pub max_call_depth: usize,
    pub max_expr_depth: usize,
    pub max_string_size: usize,
    pub max_array_size: usize,
    pub max_map_size: usize,
}

pub fn sandbox_engine(l: &EngineLimits, should_stop: StopFn) -> Engine {
    let mut engine = Engine::new_raw();
    engine.register_global_module(StandardPackage::new().as_shared_module());
    engine.set_module_resolver(DummyModuleResolver::new());
    engine.disable_symbol("eval");
    engine.on_print(|_| {});
    engine.on_debug(|_, _, _| {});
    engine.set_max_operations(l.max_operations);
    engine.set_max_call_levels(l.max_call_depth);
    engine.set_max_expr_depths(l.max_expr_depth, l.max_expr_depth);
    engine.set_max_string_size(l.max_string_size);
    engine.set_max_array_size(l.max_array_size);
    engine.set_max_map_size(l.max_map_size);

    let last_check = AtomicU64::new(0);
    engine.on_progress(move |ops| {
        if ops.saturating_sub(last_check.load(Ordering::Relaxed)) >= STOP_EVERY {
            last_check.store(ops, Ordering::Relaxed);
            if should_stop() {
                return Some(Dynamic::UNIT);
            }
        }
        None
    });
    engine
}
