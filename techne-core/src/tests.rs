use serde_json::json;

use crate::testkit::{FakeBackend, LINE_PROGRAMS, LineRuntime, conformance, policy, run, run_with, stop_after};
use crate::{Effect, EffectTrust, ErrorKind, Executor, Gate, HostApi, Limits, Policy, ToolSpec, Vfs, run_program};

#[test]
fn line_runtime_passes_the_kit() {
    conformance(&LineRuntime, &LINE_PROGRAMS);
}

#[test]
fn executor_is_run_program() {
    let limits = Limits::default();
    let gate = |stop| Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop);
    let program = LINE_PROGRAMS.unverified;
    let a = Executor::execute(&LineRuntime, program, &gate(stop_after(u32::MAX)), &limits);
    let b = run_program(&LineRuntime, program, &gate(stop_after(u32::MAX)), &limits);
    assert_eq!(a, b);
    assert_eq!(policy().names().collect::<Vec<_>>(), vec!["deriva", "integra", "proponi_nota"]);
}

#[test]
fn policy_from_specs_downgrades_declared_writes() {
    let specs = [
        ToolSpec::read("leggi", "fs", "Legge.", json!({})),
        ToolSpec::read("scrivi", "fs", "Scrive.", json!({})).with_effect(Effect::Write, EffectTrust::Declared),
        ToolSpec::read("salva", "fs", "Salva.", json!({})).with_effect(Effect::Write, EffectTrust::Verified),
    ];
    let p = Policy::from_specs(&specs);
    assert_eq!(p.effect("leggi"), Some(Effect::Read));
    assert_eq!(p.effect("scrivi"), Some(Effect::Propose));
    assert_eq!(p.effect("salva"), Some(Effect::Write));
    assert_eq!(p.effect("altro"), None);
}

#[test]
fn verified_write_runs_and_is_not_a_proposal() {
    let p = Policy::new([("deriva".to_string(), Effect::Write)]);
    let gate = Gate::new(Box::new(FakeBackend), p, Vfs::default(), Limits::default(), stop_after(u32::MAX));
    let o = run_program(&LineRuntime, "call deriva {}", &gate, &Limits::default());
    assert!(o.ok() && o.proposals.is_empty());
    assert_eq!(o.stdout, "f' = 2*x\n");
}

#[test]
fn not_allowed_suggests_nearest_and_is_traced() {
    let o = run(&LineRuntime, "call integrale {}");
    let e = o.error.expect("errore");
    assert_eq!(e.kind, ErrorKind::ToolNotAllowed);
    assert_eq!(e.line, Some(1));
    assert_eq!(e.hint.as_deref(), Some("forse intendevi «integra»? Usa solo le funzioni dell'indice"));
    assert_eq!(o.calls.len(), 1);
    assert!(!o.calls[0].ok);
}

#[test]
fn fatal_blocks_later_calls_even_if_caught() {
    let o = run(&LineRuntime, "try call cancella {}\ncall integra {}");
    assert_eq!(o.error.map(|e| e.kind), Some(ErrorKind::ToolNotAllowed));
    assert_eq!(o.calls.len(), 1, "la seconda chiamata non arriva al backend");
}

#[test]
fn tool_error_carries_hint_and_is_not_fatal() {
    let o = run(&LineRuntime, "try call integra {\"f\":\"errore\"}\ncall deriva {}");
    assert!(o.ok());
    assert!(o.stdout.contains("preso: espressione non valida (suggerimento: usa ^ per le potenze)"));
    assert_eq!(o.calls.len(), 2);
    assert_eq!(o.stdout.lines().last(), Some("f' = 2*x"));
}

#[test]
fn proposals_are_collected_not_applied() {
    let o = run(&LineRuntime, LINE_PROGRAMS.proposal);
    assert_eq!(o.proposals.len(), 1);
    assert_eq!(o.proposals[0].tool, "proponi_nota");
    assert_eq!(o.proposals[0].data, json!({"testo": "x"}));
    assert!(o.stdout.contains("\"proposta\":1"));
}

#[test]
fn stdout_is_truncated_and_counted() {
    let limits = Limits { max_stdout: 5, ..Limits::default() };
    let o = run_with(&LineRuntime, "print abcdefgh", &limits, stop_after(u32::MAX));
    assert_eq!((o.stdout.as_str(), o.truncated), ("abcde", 4));
}

#[test]
fn stop_before_call_is_timed_out() {
    let o = run_with(&LineRuntime, "call integra {}", &Limits::default(), stop_after(0));
    assert_eq!(o.error.map(|e| e.kind), Some(ErrorKind::TimedOut));
}

#[test]
fn gate_exposes_tools_and_work_files() {
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), Limits::default(), stop_after(u32::MAX));
    assert_eq!(gate.tools(), vec!["deriva", "integra", "proponi_nota"]);
    gate.write_file("/lavoro/x", "1").unwrap();
    assert!(gate.write_file("/moduli/x", "1").is_err());
    assert_eq!(gate.vfs().list("/lavoro/"), vec!["/lavoro/x"]);
}

#[test]
fn state_fn_is_off_by_default_and_silent_when_on() {
    use crate::STATE_FN;
    let limits = Limits { max_calls: 1, ..Limits::default() };
    let mk = || Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
    let off = mk();
    assert!(!off.tools().iter().any(|t| t == STATE_FN));
    assert!(off.call(STATE_FN, &json!({"a": 1})).is_err());
    assert_eq!(off.take_state(), None);
    let gate = mk();
    gate.enable_state();
    assert!(gate.tools().iter().any(|t| t == STATE_FN));
    for i in 0..3 {
        assert_eq!(gate.call(STATE_FN, &json!({"a": i})).unwrap(), serde_json::Value::Null);
    }
    assert_eq!(gate.take_state(), Some(json!({"a": 2})));
    assert_eq!(gate.take_state(), None);
    // Non conta nel tetto e non lascia tracce: la prima chiamata vera passa ancora.
    assert!(gate.call("deriva", &json!({"f": "x"})).is_ok());
    assert_eq!(gate.take_record().calls.len(), 1);
}

#[test]
fn cumulative_bytes_of_calls_are_capped_and_fatal() {
    // Una chiamata sta sotto i 64 byte, due no: il tetto è sulla somma.
    let limits = Limits { max_call_bytes: 64, ..Limits::default() };
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
    let o = run_program(&LineRuntime, "call integra {}\ncall integra {}\ncall integra {}", &gate, &limits);
    let e = o.error.expect("errore");
    assert_eq!(e.kind, ErrorKind::Limit);
    assert!(e.message.contains("64 byte"), "{}", e.message);
    // La seconda ha girato e lo si vede; la terza non è partita.
    assert_eq!(o.calls.len(), 2);
    assert!(o.calls[1].ok && o.calls[1].error.is_some());
}

#[test]
fn oversized_arguments_never_reach_the_tool() {
    let limits = Limits { max_call_bytes: 64, ..Limits::default() };
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), limits, stop_after(u32::MAX));
    let r = gate.call("integra", &json!({"f": "x".repeat(100)}));
    assert_eq!(r, Err(crate::HostError::TooManyBytes(64)));
    let o = run_program(&LineRuntime, "", &gate, &limits);
    assert_eq!(o.calls.len(), 1);
    assert!(!o.calls[0].ok && o.calls[0].args.is_null());
}
