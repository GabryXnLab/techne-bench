use std::sync::Mutex;

use serde_json::json;
use techne_core::Lang;

use super::*;
use crate::runner::{system_prompt, with_output_schemas};

fn modes() -> Vec<Mode> {
    ["native", "code:rhai", "code:typescript", "code:python", "hybrid", "hybrid:python", "search:rhai", "search:python", "stub:typescript", "stub+esito:typescript", "stub+esito:python", "repl:typescript", "hybrid+stub:typescript", "scala:typescript", "check:python"].iter().map(|m| m.parse().unwrap()).collect()
}

fn lang(m: Mode) -> Lang {
    match m {
        Mode::Native => Lang::Rhai,
        Mode::Code(l) | Mode::Search(l) | Mode::Hybrid(l) | Mode::Stub(l, _) | Mode::Repl(l) | Mode::HybridStub(l) | Mode::Escalate(l) | Mode::Check(l) => l,
    }
}

#[test]
fn reference_solution_passes_in_every_mode_on_every_family() {
    for f in FAMILIES {
        let tasks = family(f).unwrap();
        for m in modes() {
            let p = FakeProvider::new(&tasks, lang(m)).unwrap();
            // Un compito ogni tre: il giro completo lo fa il binario; qui bastano tutti gli schemi di compito.
            for t in tasks.iter().step_by(3) {
                let trace = run_task(t, m, &p, "fake", 8).unwrap();
                let v = grade(t, &trace);
                assert!(v.passed, "{} {m:?}: {:?} {:?}", t.id, v.notes, trace.program_errors);
                let want = if t.solution.is_empty() { 1 } else if matches!(m, Mode::Search(_)) { 3 } else { 2 };
                assert_eq!(trace.turns, want);
                assert_eq!(trace.invented_tools, 0);
                assert_eq!(trace.calls.len(), t.solution.len(), "{} {m:?}", t.id);
            }
        }
    }
}

#[test]
fn a_shortened_solution_fails_the_oracle() {
    let mut t = family("B").unwrap().remove(0);
    t.solution.pop();
    let p = FakeProvider::new(std::slice::from_ref(&t), Lang::Rhai).unwrap();
    for m in modes() {
        let trace = run_task(&t, m, &p, "fake", 8).unwrap();
        assert!(!grade(&t, &trace).passed, "{m:?}");
    }
}

/// Risposte registrate: una per giro.
struct Replay(Mutex<Vec<ChatResponse>>);

impl LlmProvider for Replay {
    fn chat(&self, _: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let mut q = self.0.lock().unwrap();
        if q.is_empty() { Err(ProviderError::Exhausted) } else { Ok(q.remove(0)) }
    }
}

fn reply(content: &str, calls: Vec<(&str, serde_json::Value)>) -> ChatResponse {
    ChatResponse {
        content: content.into(),
        tool_calls: calls.into_iter().enumerate().map(|(i, (name, args))| ToolCallRequest { id: format!("c{i}"), name: name.into(), args }).collect(),
        usage: Usage { prompt_tokens: 100, completion_tokens: 10, cache_hit_tokens: 0 },
        latency_ms: 5,
    }
}

#[test]
fn backend_state_persists_across_programs_and_usage_is_summed() {
    let tasks = family("B").unwrap();
    let t = tasks.iter().find(|t| t.id == "B-sala-1").unwrap();
    let day = "2026-11-09";
    let p1 = "let s = cerca_sala(#{capienza: 8}); print(s.dati.sala_id);";
    let p2 = format!("prenota(#{{sala_id: \"sala-10\", giorno: \"{day}\"}});");
    let replay = Replay(Mutex::new(vec![
        reply("", vec![("firme", json!({"nomi": ["prenota"]}))]),
        reply("", vec![("esegui", json!({"programma": p1}))]),
        reply("", vec![("esegui", json!({"programma": p2})), ("inventato", json!({}))]),
        reply("fatto", vec![]),
    ]));
    let trace = run_task(t, Mode::Code(Lang::Rhai), &replay, "m", 8).unwrap();
    assert_eq!(trace.state["prenotazione"], json!({"sala_id": "sala-10", "giorno": day}));
    assert_eq!(trace.calls.iter().map(|c| c.tool.as_str()).collect::<Vec<_>>(), ["cerca_sala", "prenota"]);
    assert_eq!((trace.turns, trace.llm_calls, trace.usage.prompt_tokens, trace.latency_ms), (4, 4, 400, 20));
    assert_eq!(trace.invented_tools, 1);
    assert_eq!(trace.text, "fatto");
}

#[test]
fn native_names_outside_the_catalog_are_invented_and_max_turns_stops_the_loop() {
    let t = family("D").unwrap().remove(0);
    let replay = Replay(Mutex::new(vec![reply("", vec![("cancella_tutto", json!({}))]); 5]));
    let trace = run_task(&t, Mode::Native, &replay, "m", 3).unwrap();
    assert_eq!((trace.turns, trace.invented_tools, trace.calls.len()), (3, 3, 0));
    assert!(trace.text.is_empty());
}

#[test]
fn stub_modes_put_full_signatures_and_typed_results_in_the_system() {
    let tasks = family("B-u").unwrap();
    let t = &tasks[0];
    let plain = system_prompt(t, Mode::Stub(Lang::TypeScript, false));
    assert!(plain.contains("export declare function") && plain.contains("// es.: const r = "));
    assert!(plain.contains("dati: unknown"));
    let typed = with_output_schemas(t);
    let s = system_prompt(&typed, Mode::Stub(Lang::TypeScript, true));
    assert!(s.contains("dati: { esito: {"), "{s}");
    assert_eq!(s, system_prompt(&with_output_schemas(t), Mode::Stub(Lang::TypeScript, true)));
}

#[test]
fn escalate_switches_to_code_mode_only_when_a_result_is_truncated() {
    let m: Mode = "scala:typescript".parse().unwrap();
    for (f, want) in [("C", true), ("D", false)] {
        let tasks = family(f).unwrap();
        let p = FakeProvider::new(&tasks, Lang::TypeScript).unwrap();
        let trace = run_task(&tasks[0], m, &p, "fake", 8).unwrap();
        assert_eq!(trace.escalated_at.is_some(), want, "{f}");
        assert!(grade(&tasks[0], &trace).passed, "{f}");
    }
}

/// Programmi tipici del live K2.6 (DeepSeek, check:python): con l'esito letto da `dati` girano e passano; un campo
/// sbagliato si respinge senza contare come strumento inventato.
#[test]
fn check_python_runs_typical_live_programs() {
    let run = |fam: &str, id: &str, programs: &[&str], answer: &str| {
        let tasks = family(fam).unwrap();
        let t = tasks.iter().find(|t| t.id == id).unwrap().clone();
        let mut turns: Vec<ChatResponse> = programs.iter().map(|p| reply("", vec![("esegui", json!({"programma": p}))])).collect();
        turns.push(reply(answer, vec![]));
        let trace = run_task(&t, Mode::Check(Lang::Python), &Replay(Mutex::new(turns)), "m", 8).unwrap();
        (grade(&t, &trace), trace)
    };
    let (v, tr) = run("B-u", "B-u-chain-1", &["r = trova_ordine(codice=\"ord-4100\")\nprint(r[\"dati\"][\"esito\"][\"contenuto\"][\"cliente_id\"])"], "");
    assert!(tr.program_errors.is_empty() && tr.calls.len() == 1, "{v:?} {:?}", tr.program_errors);
    let (_, tr) = run("C", "C-serie-1-1", &["r = leggi_serie(sensore=\"sensore-1\")\nv = r[\"dati\"][\"valori\"]\nprint(sum(v) / len(v))"], "");
    assert!(tr.program_errors.is_empty(), "{:?}", tr.program_errors);
    let (_, tr) = run("C", "C-serie-1-1", &["r = leggi_serie(sensore=\"X\")\nprint(r[\"valori\"])"], "");
    assert_eq!((tr.compile_rejects, tr.invented_tools, tr.calls.len()), (1, 0, 0), "{:?}", tr.program_errors);
    assert!(tr.program_errors[0].contains("r.dati.valori"), "{:?}", tr.program_errors);
    let (_, tr) = run("C", "C-serie-1-1", &["r = leggi_seriee(sensore=\"X\")\nprint(r)", "x = inventata(a=1)"], "");
    assert_eq!((tr.compile_rejects, tr.invented_tools), (2, 2), "{:?}", tr.program_errors);
}

#[test]
fn output_schemas_come_from_the_cases_not_the_lookup_fallback() {
    let tasks = family("C").unwrap();
    let t = tasks.iter().find(|t| t.id.starts_with("C-serie")).unwrap();
    let typed = with_output_schemas(t);
    let s = typed.catalog.iter().find(|m| m.name == "leggi_serie").and_then(|m| m.output_schema.clone()).unwrap();
    assert!(s["properties"].get("valori").is_some() && s["properties"].get("errore").is_none(), "{s}");
}
